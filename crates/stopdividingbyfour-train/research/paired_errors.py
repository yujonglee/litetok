"""Paired, document-clustered uncertainty for the fixed reference-corpus experiment."""
import argparse
import hashlib
import json
from collections import defaultdict
from pathlib import Path

import numpy as np

BASELINE = "text"
CLAUDE = "claude-sonnet-5-5"


def read_errors(log, split):
    result = defaultdict(dict)
    for line in log.read_text().splitlines():
        if line.startswith("row_errors "):
            _, tokenizer, name, method, values = line.split(maxsplit=4)
            if name == split:
                result[tokenizer][method] = np.array(json.loads(values))
    return result


def clusters(corpus, split, keep):
    # dataset::load preserves document and within-document row order for these splits.
    docs = [json.loads(line) for path in corpus.glob("*.jsonl")
            for line in path.read_text(encoding="utf-8").split("\n") if line.strip()]
    docs.sort(key=lambda doc: hashlib.sha256(doc["source"].encode()).hexdigest())
    groups = []
    for doc in docs:
        if doc["split"] == split:
            n = sum(keep(text) for _, text in doc["samples"])
            if n:
                groups.append((doc["domain"], n))
    return groups


def compare(errors, groups, draws):
    domains, lengths = zip(*groups)
    lengths = np.asarray(lengths)
    domains = np.asarray(domains)
    starts = np.r_[0, np.cumsum(lengths)[:-1]]
    rng = np.random.default_rng(2026)
    # Keep domain mix, all excerpts, tokenizer IDs and predictions paired in each draw.
    strata = [np.flatnonzero(domains == domain) for domain in np.unique(domains)]
    sampled = np.concatenate([
        rng.choice(indices, (draws, len(indices))) for indices in strata
    ], axis=1)
    methods = sorted(next(iter(errors.values())))
    for method in methods:
        if method == BASELINE:
            continue
        a = np.stack([m[method] for m in errors.values()])
        b = np.stack([m[BASELINE] for m in errors.values()])
        assert a.shape == b.shape == (len(errors), sum(lengths))
        for name, delta in [
            ("MAPE", np.abs(a) - np.abs(b)),
            ("undercount>10%", (a > 0.10).astype(float) - (b > 0.10)),
        ]:
            per_doc = np.add.reduceat(delta.mean(axis=0), starts)
            boot = 100 * per_doc[sampled].sum(axis=1) / lengths[sampled].sum(axis=1)
            lo, hi = np.quantile(boot, [0.025, 0.975])
            print(f"{method:9s} {name:15s} {100*delta.mean():+.3f} pp [{lo:+.3f}, {hi:+.3f}]"
                  f"  improved IDs {sum(delta.mean(axis=1) < 0)}/{len(errors)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    root = Path(__file__).resolve().parents[1]
    parser.add_argument("--corpus", type=Path, default=root / "data/corpus")
    args = parser.parse_args()
    for split in ["validation", "test"]:
        errors = read_errors(args.log, split)
        claude = errors.pop(CLAUDE, None)
        assert len(errors) == 11, "rerun the pinned experiment with STOPDIVIDINGBYFOUR_REPORT_ROW_ERRORS=1"
        groups = clusters(args.corpus, split, lambda _: True)
        print(f"Raw text, {split}, {len(groups)} documents")
        compare(errors, groups, 20000)
        if claude:
            labels = json.loads((root.parent / "stopdividingbyfour-registry/tokenizers/claude-4.7-5.x/counts.json").read_text())
            groups = clusters(args.corpus, split, lambda text: hashlib.sha256(text.encode()).hexdigest() in labels)
            print(f"Single user message, {split}, {len(groups)} documents")
            compare({CLAUDE: claude}, groups, 20000)


if __name__ == "__main__":
    main()
