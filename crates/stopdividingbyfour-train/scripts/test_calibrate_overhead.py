import tomllib
import unittest
from unittest.mock import patch

from calibrate_overhead import PROBES, add_overhead, count, measure, request, uncalibrated

MANIFEST = """evidence = "documented"

[[source]]
kind = 'provider'
reference = "https://example.com"
models = ["a", "b"]

[[count_api]]
provider = "openai"
reference = "https://example.com"
models = ["a", "b"]

[[count_api]]
provider = "anthropic"
reference = "https://example.com"
models = ["c"]
"""


class CalibrateOverheadTest(unittest.TestCase):
    @patch.dict("os.environ", GEMINI_API_KEY="test-key")
    @patch("calibrate_overhead.post_json", return_value={"totalTokens": 38})
    def test_gemini_probes_use_the_servers_single_user_shape(self, post):
        self.assertEqual(count("gemini", "gemini-4-carbon", "Hello, Gemini!"), 38)
        post.assert_called_once_with(
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-4-carbon:countTokens",
            {"contents": [{"role": "user", "parts": [{"text": "Hello, Gemini!"}]}]},
            {"x-goog-api-key": "test-key"},
        )

    def test_unknown_provider_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "unknown provider"):
            request("other", "model", "text")

    def test_overhead_is_what_does_not_grow_with_the_text(self):
        self.assertEqual(measure(lambda text: 7 + len(text)), 7)

    def test_a_probe_whose_copies_merge_is_rejected(self):
        merged = PROBES[0] * 2
        with self.assertRaises(ValueError):
            measure(lambda text: 7 + len(text) - (text == merged))

    def test_results_are_saved_beside_earlier_ones(self):
        text = add_overhead(MANIFEST, "openai", {"b": 7})
        self.assertEqual(list(uncalibrated(tomllib.loads(text))), [("openai", "a"), ("anthropic", "c")])
        text = add_overhead(text, "openai", {"a": 6})
        text = add_overhead(text, "anthropic", {"c": 8})
        manifest = tomllib.loads(text)
        self.assertEqual([api["single_message_overhead"] for api in manifest["count_api"]], [{"a": 6, "b": 7}, {"c": 8}])
        self.assertEqual(list(uncalibrated(manifest)), [])

    def test_mapping_framing_is_enough(self):
        manifest = tomllib.loads(MANIFEST.replace('["a", "b"]\n', '["a", "b"]\nframing = {}\n', 1))
        self.assertEqual(list(uncalibrated(manifest)), [("anthropic", "c")])

    def test_gemini_calibration_skips_groups_with_role_framing(self):
        text = """[[count_api]]
provider = "gemini"
models = ["a"]
[count_api.gemini_framing]
first_user = 34

[[count_api]]
provider = "gemini"
models = ["b"]
"""
        self.assertEqual(list(uncalibrated(tomllib.loads(text))), [("gemini", "b")])
        groups = tomllib.loads(add_overhead(text, "gemini", {"b": 1}))["count_api"]
        self.assertNotIn("single_message_overhead", groups[0])
        self.assertEqual(groups[1]["single_message_overhead"], {"b": 1})


if __name__ == "__main__":
    unittest.main()
