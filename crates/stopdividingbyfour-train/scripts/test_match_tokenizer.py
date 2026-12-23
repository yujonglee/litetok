import unittest

from corpus import DATA
from match_tokenizer import rank, read_labels, spread, stratified


class MatchTokenizerTest(unittest.TestCase):
    def test_rejects_labels_from_another_corpus(self):
        with self.assertRaisesRegex(ValueError, "o200k_base.json: corpus_sha256 mismatch"):
            read_labels(DATA / "labels/o200k_base.json", "0" * 64)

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
