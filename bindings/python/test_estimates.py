"""Run against both maturin develop and the installed release wheel."""

import random
import unittest

import stopdividingbyfour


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
            tokenizer = stopdividingbyfour.Tokenizer(name)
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
            stopdividingbyfour.Tokenizer("not-a-real-tokenizer")
        with self.assertRaises(ValueError):
            stopdividingbyfour.Tokenizer.from_name("not-a-real-tokenizer")
        with self.assertRaises(ValueError):
            stopdividingbyfour.estimate_single_user("not-a-real-model", "hello")
        with self.assertRaises(TypeError):
            stopdividingbyfour.PrefixEstimate()

        for name in stopdividingbyfour.tokenizers():
            tokenizer = stopdividingbyfour.Tokenizer.from_name(name)
            self.assertEqual(tokenizer.name, name)
            self.assertIn(tokenizer.family, {"bpe", "wordpiece", "unigram", "wordlevel"})

    def test_golden_parity(self):
        import pathlib
        import tomllib

        repo_root = pathlib.Path(__file__).resolve().parents[2]
        texts_path = repo_root / "crates" / "stopdividingbyfour-runtime" / "tests" / "golden.toml"
        if not texts_path.is_file():
            self.skipTest("golden.toml not present in wheel-only environment")

        texts = tomllib.loads(texts_path.read_text(encoding="utf-8"))["texts"]
        for name in stopdividingbyfour.tokenizers():
            golden_path = repo_root / "crates" / "stopdividingbyfour-registry" / "tokenizers" / name / "generated" / "golden.toml"
            if not golden_path.is_file():
                continue
            expected = tomllib.loads(golden_path.read_text(encoding="utf-8"))["estimates"]
            tokenizer = stopdividingbyfour.Tokenizer(name)
            actual = [tokenizer.count_estimate(text) for text in texts]
            with self.subTest(tokenizer=name):
                self.assertEqual(actual, expected)


if __name__ == "__main__":
    unittest.main()
