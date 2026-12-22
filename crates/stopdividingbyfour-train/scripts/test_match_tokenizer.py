import hashlib
import json
import unittest

from match_tokenizer import rank, split_samples, spread, stratified


class MatchTokenizerTest(unittest.TestCase):
    def test_texts_follow_the_label_order(self):
        sources = ["a", "b", "c", "d"]
        lines = [
            json.dumps({
                "source": s,
                "domain": "code",
                "split": "train" if s == "d" else "test",
                "samples": [["x", s + "1"], ["x", s + "2"]],
            })
            for s in sources
        ]
        ordered = sorted("abc", key=lambda s: hashlib.sha256(s.encode()).hexdigest())
        self.assertEqual(split_samples(lines), [("code", s + n) for s in ordered for n in "12"])

    def test_stratified_preserves_indices_and_handles_small_domains(self):
        samples = [("code", "abc"), ("prompt", "x"), ("code", "éé"), ("code", "a"), ("code", "ab")]
        self.assertEqual(stratified(samples), [3, 4, 0, 2, 1])

    def test_spread_covers_the_range_without_repeats(self):
        self.assertEqual(spread(10, 5), [0, 2, 4, 6, 8])
        self.assertEqual(spread(3, 5), [0, 1, 2])

    def test_rank_puts_the_closest_tokenizer_first(self):
        labels = {"far": [1, 1, 1], "near": [5, 9, 7], "exact": [5, 6, 7]}
        self.assertEqual(rank({0: 5, 1: 6, 2: 7}, labels), [(3, "exact"), (2, "near"), (0, "far")])


if __name__ == "__main__":
    unittest.main()
