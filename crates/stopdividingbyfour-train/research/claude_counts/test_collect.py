import csv
import json
import unittest
from collections import Counter
from unittest.mock import patch

import collect


class ClaudeSamplesTest(unittest.TestCase):
    def test_original_samples_match_cached_study(self):
        rows = collect.samples()
        with collect.LABELS.open() as labels:
            hashes = [row["sha256"] for row in csv.DictReader(labels)]
        self.assertCountEqual((digest for digest, *_ in rows), hashes)
        results = json.loads((collect.HERE / "results.json").read_text())
        self.assertEqual(Counter(row[1] for row in rows), results["split_sizes"])
        self.assertEqual(collect.SNAPSHOT, results["corpus_sha256"])

    def test_snapshot_mismatch_is_rejected(self):
        with patch.object(collect, "SNAPSHOT", "0" * 64):
            with self.assertRaisesRegex(ValueError, "Expected the documented public reference corpus"):
                collect.samples()
