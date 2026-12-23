"""Collect Grok raw-text labels from the frozen corpus with GROK_API_KEY."""

import argparse
import hashlib
import json
import os
import tempfile
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from calibrate_overhead import FAMILIES
from corpus import labelled_texts
from provider_api import post_json


def count(model, text):
    # Four workers at up to seven requests per second each fit a 1,800 RPM tier.
    time.sleep(1 / 7)
    tokens = post_json(
        "https://api.x.ai/v1/tokenize-text",
        {"model": model, "text": text},
        {"Authorization": f"Bearer {os.environ['GROK_API_KEY']}"},
    )["token_ids"]
    pieces = [bytes(token["token_bytes"]) for token in tokens]
    if not all(pieces) or b"".join(pieces) != text.encode():
        raise ValueError(f"{model}: token pieces must reproduce the input UTF-8")
    return len(pieces)


def collect(tokenizer, model):
    splits, corpus_sha256, fixtures_sha256 = labelled_texts()
    with ThreadPoolExecutor(4) as pool:
        counts = {
            split: list(pool.map(lambda text: count(model, text), splits[split], buffersize=8))
            for split in sorted(splits)
        }
    return {
        "tokenizer_id": tokenizer,
        "source": {"type": "raw_text_counts", "model": model},
        "corpus_sha256": corpus_sha256,
        "fixtures_sha256": fixtures_sha256,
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
