import hashlib
import json
import unittest
from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from collect_corpus import document_line
from collect_hosted import main, raw_counter, xai_count

MISTRAL = """evidence = "provider_counts"
label_source = "m"

[[count_api]]
provider = "mistral"
models = ["m", "uncalibrated"]

[count_api.single_message_overhead]
m = 3
"""


def corpus_line(source, split, *texts):
    samples = [["excerpt", text] for text in texts]
    return document_line(dict(source=source, domain="example", split=split, samples=samples))


class CollectHostedTest(unittest.TestCase):
    """Runs the script on a small corpus. The fake provider returns `count(text)`."""

    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        self.data = root / "data"
        self.families = root / "families"
        for directory in (self.data / "corpus", self.data / "labels", self.families / "unknown"):
            directory.mkdir(parents=True)
        self.corpus = self.data / "corpus/a.jsonl"
        self.corpus.write_bytes(corpus_line("1", "train", "one", "three") + corpus_line("2", "test", "seven"))
        self.fixtures = self.data / "fixtures.jsonl"
        self.fixtures.write_text(
            '{"split":"train","tag":"a","text":"fixture"}\n{"split":"legacy_short","tag":"b","text":" "}\n'
        )
        self.family = self.families / "unknown/example.toml"
        self.family.write_text(MISTRAL)
        self.labels = self.data / "labels/example.json"

    def run_script(self, *options, count=len):
        def post(url, body, headers):
            self.assertEqual(url, "https://api.mistral.ai/v1/responses/input_tokens")
            return {"input_tokens": count(body["input"][0]["content"]) + 3}

        output = StringIO()
        with (
            patch("sys.argv", ["collect_hosted.py", "example", *options]),
            patch("collect_hosted.DATA", self.data),
            patch("collect_hosted.FAMILIES", self.families),
            patch("calibrate_overhead.post_json", side_effect=post) as self.post,
            patch.dict("os.environ", MISTRAL_API_KEY="test-key"),
            redirect_stdout(output),
        ):
            main()
        return output.getvalue()

    def assert_refused(self, message, *options, count=len):
        before = self.labels.read_bytes() if self.labels.exists() else None
        with self.assertRaisesRegex(SystemExit, message):
            self.run_script(*options, count=count)
        self.assertEqual(self.labels.read_bytes() if self.labels.exists() else None, before)

    def test_file_has_the_counts_without_overhead_in_label_order(self):
        output = self.run_script()
        corpus_sha256 = hashlib.sha256(self.corpus.read_bytes()).hexdigest()
        fixtures_sha256 = hashlib.sha256(self.fixtures.read_bytes()).hexdigest()
        expected = (
            '{"tokenizer_id":"example","source":{"type":"raw_text_counts","model":"m"},'
            f'"corpus_sha256":"{corpus_sha256}","fixtures_sha256":"{fixtures_sha256}",'
            '"counts":{"legacy_short":[1],"test":[5],"train":[3,5,7]}}\n'
        )
        self.assertEqual(self.labels.read_text(), expected)
        self.assertEqual(output, f"saved {self.labels}; now run the train target\n")

    def test_counts_keep_the_row_order_and_can_reach_the_utf8_length(self):
        self.corpus.write_bytes(corpus_line("1", "train", "longer text", "hé"))
        self.run_script(count=lambda text: len(text.encode()))
        self.assertEqual(json.loads(self.labels.read_bytes())["counts"]["train"], [11, 3, 7])

    def test_same_corpus_needs_the_same_counts(self):
        self.run_script()
        before = self.labels.read_bytes()
        self.run_script()
        self.assertEqual(self.labels.read_bytes(), before)

        def one_corpus_text_differs(text):
            return 4 if text == "seven" else len(text)

        self.assert_refused("1 of 5 unchanged texts .* 0.800 times", count=one_corpus_text_differs)
        output = self.run_script("--replace", count=one_corpus_text_differs)
        self.assertIn("1 of 5 unchanged texts", output)
        self.assertEqual(json.loads(self.labels.read_bytes())["counts"]["test"], [4])

    def test_changed_corpus_needs_the_same_fixture_counts(self):
        self.run_script()
        self.corpus.write_bytes(self.corpus.read_bytes() + corpus_line("3", "train", "a new text"))
        self.assert_refused("1 of 2 unchanged texts", count=lambda text: 6 if text == "fixture" else len(text))
        self.run_script(count=lambda text: len(text) if text in ("fixture", " ") else 1)
        counts = json.loads(self.labels.read_bytes())["counts"]
        self.assertEqual(counts["train"], [1, 1, 1, 7])

    def test_changed_fixtures_need_the_same_corpus_counts(self):
        self.run_script()
        self.fixtures.write_text('{"split":"train","tag":"a","text":"changed fixture"}\n')
        self.assert_refused("1 of 3 unchanged texts", count=lambda text: 2 if text == "one" else len(text))
        self.run_script()
        self.assertEqual(json.loads(self.labels.read_bytes())["counts"]["train"], [3, 5, 15])

    def test_nothing_to_compare_needs_approval(self):
        self.run_script()
        self.corpus.write_bytes(corpus_line("3", "train", "new"))
        self.fixtures.write_text('{"split":"train","tag":"a","text":"changed fixture"}\n')
        self.assert_refused("no count can be compared")
        self.run_script("--replace")
        self.assertEqual(json.loads(self.labels.read_bytes())["counts"], {"train": [3, 15]})

    def test_impossible_counts_are_refused(self):
        # An endpoint that trims outer whitespace reports no tokens for the fixture " ".
        self.assert_refused("0 tokens are impossible for ' '", "--replace", count=lambda text: len(text.strip()))
        self.assert_refused("6 tokens are impossible for 'seven'", "--replace", count=lambda text: 6 if text == "seven" else len(text))

    def test_only_hosted_tokenizers_are_collected(self):
        self.family.write_text(MISTRAL.replace("provider_counts", "measured"))
        self.assert_refused("example.toml: a hosted tokenizer needs")
        self.post.assert_not_called()
        self.family.unlink()
        self.assert_refused("example: no family file")


class RawCounterTest(unittest.TestCase):
    def test_gemini_overhead_is_the_first_user_role(self):
        api = {"provider": "gemini", "models": ["g"], "gemini_framing": {"first_user": 34, "first_model": 30}}
        with patch("collect_hosted.count", return_value=38) as count:
            self.assertEqual(raw_counter({"count_api": [api]}, "g")("Hello"), 4)
        count.assert_called_once_with("gemini", "g", "Hello")

    def test_zero_overhead_is_measured(self):
        api = {"provider": "openai", "models": ["o"], "single_message_overhead": {"o": 0}}
        with patch("collect_hosted.count", return_value=2):
            self.assertEqual(raw_counter({"count_api": [api]}, "o")("Hello"), 2)

    def test_models_without_raw_counts_are_rejected(self):
        overhead = {"single_message_overhead": {"m": 7}}
        for api, message in (
            ({"provider": "anthropic", "models": ["m"], **overhead}, "Anthropic"),
            ({"provider": "openai", "models": ["m", "n"], "single_message_overhead": {"n": 7}}, "calibrate_overhead"),
            ({"provider": "openai", "models": ["n"], **overhead}, "no .* lists it"),
        ):
            with self.subTest(message=message), self.assertRaisesRegex(ValueError, message):
                raw_counter({"count_api": [api]}, "m")

    @patch.dict("os.environ", GROK_API_KEY="test-key")
    @patch("collect_hosted.time.sleep")
    @patch("collect_hosted.post_json")
    def test_grok_counts_the_pieces_of_the_text(self, post, _sleep):
        post.return_value = {"token_ids": [{"token_bytes": [104]}, {"token_bytes": [195, 169]}]}
        self.assertEqual(raw_counter({}, "grok-9")("hé"), 2)
        post.assert_called_once_with(
            "https://api.x.ai/v1/tokenize-text",
            {"model": "grok-9", "text": "hé"},
            {"Authorization": "Bearer test-key"},
        )
        for pieces in ([[104]], [[104], [], [195, 169]]):
            post.return_value = {"token_ids": [{"token_bytes": piece} for piece in pieces]}
            with self.subTest(pieces=pieces), self.assertRaisesRegex(ValueError, "reproduce the input"):
                xai_count("grok-9", "hé")


if __name__ == "__main__":
    unittest.main()
