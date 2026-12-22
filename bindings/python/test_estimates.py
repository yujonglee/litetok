"""Run against both maturin develop and the installed release wheel."""

import ast
import json
import pathlib
import random
import struct
import unittest
from types import MappingProxyType
from typing import Literal, get_args

import stopdividingbyfour

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]


def make_png_header(width: int, height: int) -> bytes:
    return (
        b"\x89PNG\r\n\x1a\n"
        + struct.pack(">I", 13)
        + b"IHDR"
        + struct.pack(">II", width, height)
    )


def cases():
    yield ""
    yield "Hello, world!"
    rng = random.Random(42)
    pieces = ["a", "Z", "7", " ", "\n", "\0", "!", "é", "e\u0301", "한", "東京", "🐾"]
    widths = [0, 1, 7, 15, 16, 17, 31, 32, 33, 63, 64, 65]
    for _ in range(512):
        yield "".join(
            rng.choice(pieces) * rng.choice(widths) for _ in range(rng.randint(1, 12))
        )


class EstimateTests(unittest.TestCase):
    def test_prefixes_match_full_scans(self):
        self.assertIn("llama3", stopdividingbyfour.tokenizers())
        for name in stopdividingbyfour.tokenizers():
            tokenizer = stopdividingbyfour.TextTokenizer(name)
            for index, text in enumerate(cases()):
                with self.subTest(tokenizer=name, case=index):
                    count = tokenizer.count_estimate(text)
                    self.assertIsInstance(count, int)
                    if text:
                        self.assertGreater(count, 0)
                    else:
                        self.assertEqual(count, 0)

                    split = len(text) // 2
                    prefix = tokenizer.prefix()
                    prefix.append(text[:split])
                    fork = prefix.fork()
                    fork.append(text[split:])
                    self.assertEqual(fork.estimate(), count)
                    self.assertEqual(prefix.estimate(), tokenizer.count_estimate(text[:split]))

    def test_multimodal_models_and_media(self):
        self.assertIn("openai-tile-85-170", stopdividingbyfour.image_specs())
        self.assertIn("gemini-audio-32tps", stopdividingbyfour.audio_specs())

        gpt4o = stopdividingbyfour.Model("gpt-4o")
        gpt51 = stopdividingbyfour.Model("gpt-5.1")
        gpt54 = stopdividingbyfour.Model("gpt-5.4")
        self.assertEqual(gpt4o.text.name, "o200k_base")
        self.assertEqual(gpt51.text.name, "o200k_base")
        self.assertEqual(gpt54.text.name, "o200k_base")
        self.assertEqual(gpt4o.image.name, "openai-tile-85-170")
        self.assertEqual(gpt51.image.name, "openai-tile-70-140")
        self.assertEqual(gpt54.image.name, "openai-patch-gpt-5.4")
        self.assertEqual(gpt4o.count_image(1024, 1024, "high"), 765)
        self.assertEqual(gpt4o.count_image(1024, 1024, "low"), 85)
        self.assertEqual(gpt51.count_image(1024, 1024, "high"), 630)
        for detail in get_args(stopdividingbyfour.ImageDetail):
            self.assertGreater(gpt4o.count_image(1024, 1024, detail), 0)

        png = make_png_header(1024, 1024)
        dims = stopdividingbyfour.image_dimensions(png)
        self.assertEqual((dims.width, dims.height, dims.format), (1024, 1024, "png"))
        self.assertIn(dims.format, get_args(stopdividingbyfour.ImageFormat))
        self.assertEqual(gpt4o.count_image_bytes(png, "high"), 765)
        self.assertEqual(stopdividingbyfour.ImageCounter.from_model("gpt-4o").count_bytes(png, "low"), 85)

        gemini = stopdividingbyfour.Model("gemini-2.5-flash")
        self.assertEqual(gemini.audio.name, "gemini-audio-32tps")
        self.assertEqual(gemini.count_audio(1000), 32)
        self.assertEqual(stopdividingbyfour.AudioCounter.from_model("gemini-2.5-flash").count(1500), 48)

    def test_literal_aliases_match_stub(self):
        stub = pathlib.Path(stopdividingbyfour.__file__).with_suffix(".pyi")
        aliases = {
            node.targets[0].id: eval(ast.unparse(node.value), {"Literal": Literal})
            for node in ast.parse(stub.read_text(encoding="utf-8")).body
            if isinstance(node, ast.Assign) and isinstance(node.value, ast.Subscript)
        }
        self.assertEqual(aliases.keys(), {"ImageDetail", "ImageFormat"})
        for name, alias in aliases.items():
            with self.subTest(name):
                self.assertEqual(getattr(stopdividingbyfour, name), alias)

    def test_single_user_messages(self):
        self.assertTrue(stopdividingbyfour.request_models())
        for model in stopdividingbyfour.request_models():
            for index, text in enumerate(cases()):
                with self.subTest(model=model, case=index):
                    if text:
                        count = stopdividingbyfour.estimate_single_user(model, text)
                        self.assertIsInstance(count, int)
                        self.assertGreater(count, 0)
                    else:
                        with self.assertRaisesRegex(ValueError, "nonempty user message"):
                            stopdividingbyfour.estimate_single_user(model, text)

    def test_error_paths_and_surface(self):
        with self.assertRaises(ValueError):
            stopdividingbyfour.TextTokenizer("not-a-real-tokenizer")
        with self.assertRaises(ValueError):
            stopdividingbyfour.TextTokenizer.from_name("not-a-real-tokenizer")
        with self.assertRaises(ValueError):
            stopdividingbyfour.Model("not-a-real-model")
        with self.assertRaises(ValueError):
            stopdividingbyfour.Model("gpt-4o").count_image(0, 100)
        with self.assertRaises(ValueError):
            stopdividingbyfour.image_dimensions(b"nope")
        with self.assertRaises(ValueError):
            stopdividingbyfour.estimate_single_user("not-a-real-model", "hello")
        with self.assertRaises(TypeError):
            stopdividingbyfour.PrefixEstimate()

        for name in stopdividingbyfour.tokenizers():
            tokenizer = stopdividingbyfour.TextTokenizer.from_name(name)
            self.assertEqual(tokenizer.name, name)
            self.assertIn(tokenizer.family, {"bpe", "wordpiece", "unigram", "wordlevel"})

    def test_provider_bodies(self):
        claude = "claude-sonnet-5-5"
        content = [{"type": "text", "text": "Hello, Claude"}]
        messages = {"model": claude, "max_tokens": 1024, "messages": [{"role": "user", "content": content}]}
        estimate = stopdividingbyfour.estimate_messages(messages)
        self.assertEqual(estimate.total, stopdividingbyfour.estimate_single_user(claude, "Hello, Claude"))
        self.assertTrue(estimate.calibrated)
        self.assertTrue(repr(estimate).endswith(f", total={estimate.total}, calibrated=True)"))

        self.assertIn("claude-opus-5-5", stopdividingbyfour.request_models())
        for model in stopdividingbyfour.request_models():
            sibling = stopdividingbyfour.estimate_messages({**messages, "model": model})
            self.assertEqual(sibling.total, estimate.total)
            self.assertEqual(sibling.calibrated, model == claude)

        chat = {"model": "gpt-4o", "messages": [{"role": "user", "content": "안녕 🐾"}]}
        responses = {"model": "gpt-4o", "input": "안녕 🐾"}
        estimate = stopdividingbyfour.estimate_chat_completions(chat)
        self.assertEqual(estimate, stopdividingbyfour.estimate_responses(responses))
        tokenizer = stopdividingbyfour.TextTokenizer("o200k_base")
        self.assertEqual(
            estimate.text, tokenizer.count_estimate("user") + tokenizer.count_estimate("안녕 🐾")
        )
        self.assertEqual(estimate.overhead, 6)
        self.assertFalse(estimate.calibrated)

        proxy = MappingProxyType({**chat, "messages": [MappingProxyType(chat["messages"][0])]})
        self.assertEqual(stopdividingbyfour.estimate_chat_completions(proxy), estimate)

    def test_shared_request_cases(self):
        path = REPO_ROOT / "crates" / "stopdividingbyfour-providers" / "tests" / "requests.json"
        cases = json.loads(path.read_text(encoding="utf-8"))
        self.assertTrue(cases)
        for case in cases:
            estimate = getattr(stopdividingbyfour, "estimate_" + case["api"])
            with self.subTest(api=case["api"], case=case["name"]):
                if "estimate" in case:
                    actual = estimate(case["body"])
                    expected = case["estimate"]
                    self.assertEqual({key: getattr(actual, key) for key in expected}, expected)
                    self.assertEqual(
                        actual.total, actual.text + actual.image + actual.audio + actual.overhead
                    )
                    continue
                with self.assertRaises(ValueError) as raised:
                    estimate(case["body"])
                if "error" in case:
                    self.assertEqual(str(raised.exception), case["error"])
                else:
                    self.assertRegex(str(raised.exception), "^invalid request body: ")

    def test_golden_parity(self):
        import tomllib

        texts_path = REPO_ROOT / "crates" / "stopdividingbyfour-runtime" / "tests" / "golden.toml"
        if not texts_path.is_file():
            self.skipTest("golden.toml not present in wheel-only environment")

        texts = tomllib.loads(texts_path.read_text(encoding="utf-8"))["texts"]
        for name in stopdividingbyfour.tokenizers():
            golden_path = REPO_ROOT / "crates" / "stopdividingbyfour-registry" / "tokenizers" / name / "generated" / "golden.toml"
            if not golden_path.is_file():
                continue
            expected = tomllib.loads(golden_path.read_text(encoding="utf-8"))["estimates"]
            tokenizer = stopdividingbyfour.TextTokenizer(name)
            actual = [tokenizer.count_estimate(text) for text in texts]
            with self.subTest(tokenizer=name):
                self.assertEqual(actual, expected)


if __name__ == "__main__":
    unittest.main()
