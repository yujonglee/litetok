"""Collect Grok raw-text labels from the frozen corpus with GROK_API_KEY."""

import argparse
import hashlib
import json
import os
import tempfile
import time
import tomllib
import urllib.error
import urllib.request
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from calibrate_overhead import FAMILIES
from match_tokenizer import DATA


def count(model, text):
    request = urllib.request.Request(
        "https://api.x.ai/v1/tokenize-text",
        json.dumps({"model": model, "text": text}).encode(),
        {"Authorization": f"Bearer {os.environ['GROK_API_KEY']}", "Content-Type": "application/json"},
    )
    for attempt in range(8):
        try:
            # Four workers at up to seven requests per second each fit a 1,800 RPM tier.
            time.sleep(1 / 7)
            with urllib.request.urlopen(request, timeout=30) as response:
                tokens = json.load(response)["token_ids"]
            break
        except urllib.error.HTTPError as error:
            if error.code not in (429, 500, 502, 503, 504) or attempt == 7:
                raise
            time.sleep(float(error.headers.get("retry-after") or 2**attempt))
    pieces = [bytes(token["token_bytes"]) for token in tokens]
    if not all(pieces) or b"".join(pieces) != text.encode():
        raise ValueError(f"{model}: token pieces must reproduce the input UTF-8")
    return len(pieces)


def collect(tokenizer, model):
    # Match the trainer's document order and duplicate removal for supplemental fixtures.
    documents = [line for path in DATA.glob("corpus/*.jsonl") for line in path.read_bytes().splitlines()]
    documents.sort(key=lambda line: hashlib.sha256(json.loads(line)["source"].encode()).digest())
    fixtures = (DATA / "fixtures.jsonl").read_bytes()
    splits = defaultdict(list)
    seen = set()

    def add(split, text):
        key = " ".join(text.split()).lower()
        if key not in seen:
            seen.add(key)
            splits[split].append(text)

    for line in documents:
        doc = json.loads(line)
        for _, text in doc["samples"]:
            add(doc["split"], text)
    for line in fixtures.splitlines():
        fixture = json.loads(line)
        add(fixture["split"], fixture["text"])

    with ThreadPoolExecutor(4) as pool:
        counts = {
            split: list(pool.map(lambda text: count(model, text), splits[split], buffersize=8))
            for split in sorted(splits)
        }
    return {
        "tokenizer_id": tokenizer,
        "source": {"type": "raw_text_counts", "model": model},
        "corpus_sha256": hashlib.sha256(b"\n".join(documents) + b"\n").hexdigest(),
        "fixtures_sha256": hashlib.sha256(fixtures).hexdigest(),
        "counts": counts,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tokenizer", choices=["grok-4.20", "grok-4.7"])
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    family = FAMILIES / "unknown" / f"{args.tokenizer}.toml"
    model = tomllib.loads(family.read_text())["estimator"]["train_on"]
    labels = collect(args.tokenizer, model)
    data = json.dumps(labels, separators=(",", ":")).encode() + b"\n"
    args.out.mkdir(exist_ok=True, parents=True)
    with tempfile.NamedTemporaryFile(dir=args.out, delete=False) as output:
        output.write(data)
    path = args.out / f"{args.tokenizer}.json"
    Path(output.name).replace(path)
    print(hashlib.sha256(data).hexdigest(), path)


if __name__ == "__main__":
    main()
