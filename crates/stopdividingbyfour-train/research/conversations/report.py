"""Report held-out budget decisions. Fix the one-sided guard on separate chats."""

import argparse
import csv
import gzip
import json
from collections import Counter
from pathlib import Path

import numpy as np

BUDGETS = (2048, 4096, 8192, 16384, 32768, 65536, 131072)
HEADS = (
    "frozen_text",
    "frozen_additive",
    "chat_text",
    "chat_additive",
    "char4",
    "byte4",
)


def bounds(y, prediction, budget):
    over = y > budget
    fits = prediction <= budget
    missed = fits & over
    near = over & (y <= 1.1 * budget)
    return {
        "budget": budget,
        "over": int(over.sum()),
        "missed": int(missed.sum()),
        "admitted": int(fits.sum()),
        "near_over": int(near.sum()),
        "near_missed": int((near & missed).sum()),
        "false_reject": int((~fits & ~over).sum()),
        "exact_checks": int((~fits).sum()),
    }


def measure(test, estimated, factor):
    err = (test - estimated) / np.maximum(1, test)

    def metrics(mask):
        if not mask.any():
            return None
        return {
            "n": int(mask.sum()),
            "mape": 100 * np.abs(err[mask]).mean(),
            "under10": 100 * (err[mask] > 0.10).mean(),
            "bias": 100 * (-err[mask]).mean(),
            "under95": 100 * np.quantile(err[mask], 0.95),
        }

    upper = np.ceil(estimated * factor)
    return {
        "metrics": metrics(np.ones(len(test), dtype=bool)),
        "bands": {str(b): metrics((test >= b) & (test < 2 * b)) for b in BUDGETS},
        "factor": factor,
        "upper_coverage": 100 * (upper >= test).mean(),
        "raw": [bounds(test, estimated, b) for b in BUDGETS],
        "guarded": [bounds(test, upper, b) for b in BUDGETS],
    }


def paired_gain(rows):
    # Resample whole opening-message groups, coding issues, or document contexts.
    y = np.array([int(r["truth"]) for r in rows])
    text = np.array([int(r["chat_text"]) for r in rows])
    additive = np.array([int(r["chat_additive"]) for r in rows])
    delta = 100 * (np.abs(y - text) - np.abs(y - additive)) / np.maximum(1, y)
    _, idx = np.unique([r["group"] for r in rows], return_inverse=True)
    totals = np.bincount(idx, weights=delta)
    counts = np.bincount(idx)
    rng = np.random.default_rng(2026)
    draws = []
    for _ in range(125):
        sample = rng.integers(0, len(counts), (32, len(counts)))
        draws.extend(totals[sample].sum(axis=1) / counts[sample].sum(axis=1))
    return {
        "mape_reduction_pp": delta.mean(),
        "ci95": np.quantile(draws, [0.025, 0.975]).tolist(),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    work = parser.parse_args().directory
    results = {}
    languages = json.loads((work / "languages.json").read_text())
    for model in ("qwen3", "llama3"):
        with (work / f"{model}-scores.csv").open() as f:
            rows = list(csv.DictReader(f))
        cal = np.array([r["split"] == "cal" for r in rows])
        assert all(r["split"] in ("cal", "test") for r in rows)
        # Verify conversation IDs, opening groups, and split membership on the actual replay.
        seen = set()
        partitions = {}
        splits = Counter()
        with gzip.open(work / f"{model}.jsonl.gz", "rt") as f:
            for line in f:
                r = json.loads(line)
                assert r["id"] not in seen
                assert partitions.setdefault(r["group"], r["split"]) == r["split"]
                seen.add(r["id"])
                splits[r["split"]] += 1
        assert len(rows) == splits["test"] + splits["cal"]
        assert len({r["id"] for r in rows}) == len(rows)
        assert all(
            r["id"] in seen and partitions[r["group"]] == r["split"] for r in rows
        )
        y = np.array([int(r["truth"]) for r in rows])
        test = y[~cal]
        lengths = [int(r["bytes"]) for r in rows if r["split"] == "test"]
        result = {
            "splits": splits,
            "groups": Counter(partitions.values()),
            "n": len(test),
            "test_tokens": np.quantile(test, [0.5, 0.95, 0.99, 1]).tolist(),
            "test_bytes": np.quantile(lengths, [0.5, 0.95, 0.99, 1]).tolist(),
            "heads": {},
        }
        result["additive_gain"] = paired_gain([r for r in rows if r["split"] == "test"])
        test_lang = np.array([languages[r["id"]] for r in rows if r["split"] == "test"])
        external = {}
        for cohort in ("agent", "longbench"):
            path = work / f"{model}-{cohort}-scores.csv"
            if path.exists():
                with path.open() as f:
                    other = list(csv.DictReader(f))
                assert all(r["split"] == cohort for r in other)
                assert not seen.intersection(r["id"] for r in other)
                actual = np.array([int(r["truth"]) for r in other])
                external[cohort] = (other, actual)
                result[cohort] = {
                    "n": len(other),
                    "additive_gain": paired_gain(other),
                    "groups": len({r["group"] for r in other}),
                    "test_tokens": np.quantile(actual, [0.5, 0.95, 0.99, 1]).tolist(),
                    "heads": {},
                }
        for name in HEADS:
            p = np.array([int(r[name]) for r in rows])
            ratios = np.sort(y[cal] / p[cal])
            rank = min(len(ratios), int(np.ceil(0.99 * (len(ratios) + 1))))
            factor = max(1.0, float(ratios[rank - 1]))
            result["heads"][name] = measure(test, p[~cal], factor)
            result["heads"][name]["languages"] = {
                lang: measure(test[mask], p[~cal][mask], factor)["metrics"]
                for lang in ("English", "Chinese", "Japanese", "Korean")
                if (mask := test_lang == lang).any()
            }
            for cohort, (other, actual) in external.items():
                estimated = np.array([int(r[name]) for r in other])
                result[cohort]["heads"][name] = measure(actual, estimated, factor)
        results[model] = result
    print(json.dumps(results, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
