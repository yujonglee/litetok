"""Find the local tokenizers whose counts agree with a provider's counting endpoint.

Sends corpus samples from the test split, subtracts the measured overhead, and compares the rest with
every file in data/labels. Reads OPENAI_API_KEY or ANTHROPIC_API_KEY. A full match is evidence that
the model uses that tokenizer, not proof.
"""

import argparse
import hashlib
import json
import time
import urllib.error
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from calibrate_overhead import count, measure

DATA = Path(__file__).resolve().parents[1] / "data"
SPLIT = "test"


def split_texts(lines, split=SPLIT):
    """The split's texts in label order: documents by the SHA-256 of their source, then samples."""
    documents = [json.loads(line) for line in lines]
    documents.sort(key=lambda document: hashlib.sha256(document["source"].encode()).hexdigest())
    return [text for document in documents if document["split"] == split for _, text in document["samples"]]


def spread(total, wanted):
    """Up to `wanted` indices spaced evenly over range(total)."""
    wanted = min(total, wanted)
    return [i * total // wanted for i in range(wanted)]


def rank(counts, labels):
    """(matches, tokenizer) for every tokenizer, best first. `counts` maps a label index to a count."""
    matches = ((sum(label[i] == n for i, n in counts.items()), name) for name, label in labels.items())
    return sorted(matches, key=lambda match: (-match[0], match[1]))


def count_with_retry(provider, model, text, attempts=6):
    for attempt in range(attempts):
        try:
            return count(provider, model, text)
        except urllib.error.HTTPError as error:
            if error.code != 429 or attempt == attempts - 1:
                raise
            time.sleep(float(error.headers.get("retry-after") or 2**attempt))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("provider", choices=["openai", "anthropic"])
    parser.add_argument("model")
    parser.add_argument("--samples", type=int, default=200, help="requests to send (default: 200)")
    args = parser.parse_args()
    if args.samples < 1:
        parser.error("--samples must be positive")

    texts = split_texts(line for path in sorted(DATA.glob("corpus/*.jsonl")) for line in path.open(encoding="utf-8"))
    labels = {path.stem: json.loads(path.read_text())["counts"][SPLIT] for path in DATA.glob("labels/*.json")}
    overhead = measure(lambda text: count_with_retry(args.provider, args.model, text))
    chosen = spread(len(texts), args.samples)
    with ThreadPoolExecutor(4) as pool:
        totals = pool.map(lambda i: count_with_retry(args.provider, args.model, texts[i]), chosen)
        counts = {i: total - overhead for i, total in zip(chosen, totals)}

    ranked = rank(counts, labels)
    print(f"{args.model}: overhead {overhead}, {len(counts)} samples")
    for matches, name in ranked[:5]:
        print(f"{matches}/{len(counts)}  {name}")
    best = ranked[0][1]
    for i in [i for i, n in counts.items() if labels[best][i] != n][:5]:
        print(f"differs from {best}: {counts[i]} vs {labels[best][i]} for {texts[i][:60]!r}")


if __name__ == "__main__":
    main()
