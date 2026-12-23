"""Find the local tokenizers whose counts agree with a provider's counting endpoint.

Sends corpus samples from the test split, subtracts the measured overhead, and compares the rest with
every file in data/labels. Reads OPENAI_API_KEY or ANTHROPIC_API_KEY. A full match is evidence that
the model uses that tokenizer, not proof.
"""

import argparse
import csv
import hashlib
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from calibrate_overhead import count, measure
from corpus import DATA, read_corpus

SPLIT = "test"


def read_labels(path, corpus_sha256):
    labels = json.loads(path.read_bytes())
    if labels.get("corpus_sha256") != corpus_sha256:
        raise ValueError(f"{path}: corpus_sha256 mismatch")
    return labels["counts"][SPLIT]


def stratified(samples):
    """Probe short through long inputs within each domain, retaining the original label indices."""
    domains = {}
    for index, (domain, text) in enumerate(samples):
        domains.setdefault(domain, []).append(index)
    chosen = []
    for indices in domains.values():
        indices.sort(key=lambda i: len(samples[i][1].encode()))
        positions = {len(indices) * percentile // 100 for percentile in (15, 45, 72, 95)}
        chosen.extend(indices[pos] for pos in sorted(positions))
    return chosen


def spread(total, wanted):
    """Up to `wanted` indices spaced evenly over range(total)."""
    wanted = min(total, wanted)
    return [i * total // wanted for i in range(wanted)]


def rank(counts, labels):
    """(matches, tokenizer) for every tokenizer, best first. `counts` maps a label index to a count."""
    matches = ((sum(label[i] == n for i, n in counts.items()), name) for name, label in labels.items())
    return sorted(matches, key=lambda match: (-match[0], match[1]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("provider", choices=["openai", "anthropic"])
    parser.add_argument("model")
    selection = parser.add_mutually_exclusive_group()
    selection.add_argument("--samples", type=int, default=200, help="requests to send (default: 200)")
    selection.add_argument("--stratified", action="store_true", help="sample four lengths per domain")
    selection.add_argument("--all", action="store_true", help="send the entire test split")
    parser.add_argument("--csv", type=Path, help="save per-input counts for comparison with other models")
    args = parser.parse_args()
    if args.samples < 1:
        parser.error("--samples must be positive")

    rows, corpus_sha256 = read_corpus()
    samples = [(domain, text) for split, domain, text in rows if split == SPLIT]
    texts = [text for _, text in samples]
    labels = {path.stem: read_labels(path, corpus_sha256) for path in DATA.glob("labels/*.json")}
    overhead = measure(lambda text: count(args.provider, args.model, text))
    if args.stratified:
        chosen = stratified(samples)
    else:
        chosen = spread(len(texts), len(texts) if args.all else args.samples)
    with ThreadPoolExecutor(4) as pool:
        totals = pool.map(lambda i: count(args.provider, args.model, texts[i]), chosen)
        counts = {i: total - overhead for i, total in zip(chosen, totals)}

    ranked = rank(counts, labels)
    print(f"{args.model}: overhead {overhead}, {len(counts)} samples")
    for matches, name in ranked[:5]:
        print(f"{matches}/{len(counts)}  {name}")
    best = ranked[0][1]
    if args.csv:
        with args.csv.open("w", encoding="utf-8", newline="") as output:
            writer = csv.writer(output)
            writer.writerow([
                "model", "domain", "index", "text_sha256", "overhead", "text_tokens", "best_local", "local_tokens"
            ])
            for i, n in counts.items():
                digest = hashlib.sha256(texts[i].encode()).hexdigest()
                writer.writerow([args.model, samples[i][0], i, digest, overhead, n, best, labels[best][i]])
    for i in [i for i, n in counts.items() if labels[best][i] != n][:5]:
        print(f"differs from {best}: {counts[i]} vs {labels[best][i]} for {texts[i][:60]!r}")


if __name__ == "__main__":
    main()
