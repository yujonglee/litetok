import tomllib
import unittest

from calibrate_overhead import PROBES, add_overhead, measure, request, uncalibrated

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


if __name__ == "__main__":
    unittest.main()
