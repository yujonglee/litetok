"""Read the frozen training corpus in the Rust dataset's label order."""

import hashlib
import json
from collections import defaultdict
from pathlib import Path

DATA = Path(__file__).resolve().parents[1] / "data"


def stable(value):
    return hashlib.sha256(value.encode()).hexdigest()


def text_key(text):
    """Match stopdividingbyfour_dataset::key: samples with the same key are duplicates."""
    return " ".join(text.split()).lower()


def read_corpus(directory=DATA / "corpus"):
    """Return (split, domain, text) rows and the digest of the ordered JSONL bytes."""
    documents = [
        (json.loads(line), line)
        for path in sorted(directory.glob("*.jsonl"))
        for line in path.read_bytes().splitlines()
        if line.strip()
    ]
    documents.sort(key=lambda pair: stable(pair[0]["source"]))
    digest = hashlib.sha256()
    rows = []
    for document, line in documents:
        digest.update(line + b"\n")
        for _, text in document["samples"]:
            rows.append((document["split"], document["domain"], text))
    return rows, digest.hexdigest()


def labelled_texts(data=DATA):
    """Append supplemental fixtures, keeping only the first occurrence of each text."""
    samples, corpus_sha256 = read_corpus(data / "corpus")
    fixtures = (data / "fixtures.jsonl").read_bytes()
    splits = defaultdict(list)
    seen = set()

    def add(split, text):
        key = text_key(text)
        if key not in seen:
            seen.add(key)
            splits[split].append(text)

    for split, _, text in samples:
        add(split, text)
    for line in fixtures.splitlines():
        fixture = json.loads(line)
        add(fixture["split"], fixture["text"])
    return splits, corpus_sha256, hashlib.sha256(fixtures).hexdigest()
