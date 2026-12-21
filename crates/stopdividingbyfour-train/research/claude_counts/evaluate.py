"""Replay the fixed Sonnet experiment offline. Run with Python 3 and NumPy."""
import csv
import json
import math
import subprocess

import numpy as np

from collect import HERE, LABELS, MODEL, SNAPSHOT, samples


def fit(x, y, train):
    # Give short prompts influence while retaining sensitivity to large token misses.
    # Scale each column using only train, then use ridge with an unpenalized intercept.
    scale = np.maximum(1, np.sqrt(np.mean(x[train] ** 2, axis=0)))
    a = x[train] / scale
    w = 1 / np.sqrt(y[train])
    penalty = np.eye(a.shape[1])
    penalty[0, 0] = 0
    coef = np.linalg.lstsq(np.vstack((w[:, None] * a, 0.1 * penalty)),
                           np.r_[w * y[train], np.zeros(len(scale))], rcond=None)[0] / scale
    return coef


def metrics(y, pred):
    err = pred - y
    return {
        "n": len(y),
        "mae_tokens": round(float(np.abs(err).mean()), 2),
        "median_abs_pct": round(float(np.median(np.abs(err) / y) * 100), 2),
        "p95_abs_pct": round(float(np.quantile(np.abs(err) / y, .95, method="higher") * 100), 2),
        "under_count": int((err < 0).sum()),
        "worst_under_tokens": int(max(0, -err.min())),
        "mean_bias_tokens": round(float(err.mean()), 2),
    }


def main():
    rows = samples()
    with LABELS.open() as f:
        labels = {r["sha256"]: r for r in csv.DictReader(f)}
    if set(labels) != {r[0] for r in rows}:
        raise ValueError("Incomplete label cache. Run collect.py to resume.")
    lines = "".join(json.dumps(r[3]) + "\n" for r in rows)
    command = ["cargo", "run", "--offline", "--locked", "--release", "-q",
               "-p", "stopdividingbyfour-bench", "--example", "claude_features"]
    out = subprocess.run(command,
                         cwd=HERE, input=lines, text=True,
                         stdout=subprocess.PIPE, check=True)
    vectors, proxy = zip(*(json.loads(line) for line in out.stdout.splitlines()))
    y = np.array([int(labels[r[0]]["input_tokens"]) for r in rows])
    splits = np.array([r[1] for r in rows])
    domains = np.array([r[2] for r in rows])
    train, cal, test = (splits == s for s in ("train", "calibration", "test"))
    bias = np.ones(len(rows))
    models = {
        "fitted_bytes": np.column_stack((bias, [len(r[3].encode()) for r in rows])),
        "fitted_o200k": np.column_stack((bias, proxy)),
        "features_only": np.array(vectors, dtype=float),
        "features_and_o200k": np.column_stack((vectors, proxy)),
    }
    coefs = {name: fit(x, y, train) for name, x in models.items()}
    preds = {name: np.maximum(1, x @ coefs[name]) for name, x in models.items()}
    central = preds["features_and_o200k"]
    # One-sided 95% split-calibration rank, allowing the margin to grow with request length.
    scores = np.sort((y[cal] - central[cal]) / np.sqrt(central[cal]))
    q = max(0.0, scores[math.ceil(.95 * (len(scores) + 1)) - 1])
    upper = np.ceil(central + q * np.sqrt(central))
    preds = {k: np.rint(v) for k, v in preds.items()}
    preds["calibrated_upper"] = upper
    latency = np.array([float(labels[r[0]]["elapsed_ms"]) for r in rows])
    results = {
        "model": MODEL, "corpus_sha256": SNAPSHOT,
        "split_sizes": {s: int((splits == s).sum()) for s in sorted(set(splits))},
        "test_api_ms_p50_p95": np.round(np.percentile(latency[test], [50, 95]), 2).tolist(),
        "test_request_tokens_min_median_max": [int(y[test].min()), float(np.median(y[test])), int(y[test].max())],
        "test": {name: metrics(y[test], pred[test]) for name, pred in preds.items()},
        "upper_margin_sqrt_coefficient": round(float(q), 6),
        "test_by_domain": {},
    }
    worst = np.flatnonzero(test)[np.argmax((y - preds["features_and_o200k"])[test])]
    results["largest_test_undercount"] = {
        "domain": str(domains[worst]), "sha256": rows[worst][0], "reference": int(y[worst]),
        "central": int(preds["features_and_o200k"][worst]), "upper": int(upper[worst]),
    }
    stress = splits == "stress"
    results["stress_request_tokens_range"] = [int(y[stress].min()), int(y[stress].max())]
    results["stress"] = {name: metrics(y[stress], pred[stress]) for name, pred in preds.items()}
    misses = np.flatnonzero(stress & (upper < y))
    results["stress_upper_misses"] = [
        {"domain": str(domains[i]), "reference": int(y[i]), "upper": int(upper[i])} for i in misses
    ]
    for domain in sorted(set(domains)):
        mask = test & (domains == domain)
        results["test_by_domain"][domain] = {
            name: metrics(y[mask], preds[name][mask])
            for name in ("features_and_o200k", "calibrated_upper")
        }
    texts = "".join(json.dumps(row[3]) + "\n" for row in rows if row[1] == "test")
    timing = subprocess.check_output(command + ["--", json.dumps(coefs["features_and_o200k"].tolist())],
                                     cwd=HERE, input=texts, text=True)
    timing = json.loads(timing)
    assert timing["checksum"] == int(preds["features_and_o200k"][test].sum())
    results["local_median_batch_us_per_test_message"] = round(timing["median_batch_us_per_message"], 3)
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
