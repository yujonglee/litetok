"""Collect corpus groups into data/corpus, splitting by document before sampling.

Without arguments, collects every group in groups.py that has no file yet. Groups already on disk
are never changed unless named with --replace.
"""

import argparse
import hashlib
import json
import random
import sys
from pathlib import Path

from groups import GROUPS

PATH = Path(__file__).resolve().parents[1] / "data" / "corpus"
FIELDS = ("source", "domain", "split", "samples")
SPLIT_SIZES = {"train": 60, "validation": 12, "calibration": 12, "test": 12}


def stable(value):
    return hashlib.sha256(value.encode()).hexdigest()


def text_key(text):
    """Match stopdividingbyfour_dataset::key: samples with the same key are duplicates."""
    return " ".join(text.split()).lower()


def document_line(document):
    """The snapshot digest covers the exact bytes of each JSONL record."""
    ordered = {field: document[field] for field in FIELDS}
    return (json.dumps(ordered, ensure_ascii=False) + "\n").encode("utf-8")


def sample(group, candidate):
    if group.excerpts is None:
        return [("prompt", candidate.text)]
    rng = random.Random(stable(candidate.source))
    rows = [("title", candidate.title)] if candidate.title else []
    text = candidate.text
    for size in [rng.randint(low, high) for low, high in group.excerpts]:
        if size <= len(text):
            start = rng.randrange(len(text) - size + 1)
            rows.append(("excerpt", text[start : start + size]))
    return rows


def build(group, seen_sources, seen_samples):
    """Samples one group, skipping sources and texts that other groups already hold."""
    splits = [split for split, size in SPLIT_SIZES.items() for _ in range(size)]
    seen_sources, seen_samples, seen_texts = set(seen_sources), set(seen_samples), set()
    documents = []
    for candidate in sorted(group.candidates(), key=lambda c: stable(c.source)):
        if len(documents) == len(splits):
            break
        fingerprint = text_key(candidate.text)
        if candidate.source in seen_sources or fingerprint in seen_texts:
            continue
        samples = []
        for kind, text in sample(group, candidate):
            key = text_key(text)
            if key and key not in seen_samples:
                seen_samples.add(key)
                samples.append([kind, text])
        if samples:
            seen_sources.add(candidate.source)
            seen_texts.add(fingerprint)
            split = splits[len(documents)]
            documents.append(
                dict(source=candidate.source, domain=group.domain, split=split, samples=samples)
            )
    if len(documents) < len(splits):
        raise ValueError(f"{group.name}: {len(documents)} usable documents, need {len(splits)}")
    return documents


def collect(directory, groups, names=(), *, replace=False):
    by_name = {group.name: group for group in groups}
    if len(by_name) != len(groups) or len({group.domain for group in groups}) != len(groups):
        raise ValueError("group names and domains must be unique")
    if unknown := set(names) - by_name.keys():
        raise ValueError(f"unknown groups: {', '.join(sorted(unknown))}")
    existing = {path.stem for path in directory.glob("*.jsonl")}
    if names and not replace and (kept := existing & set(names)):
        raise ValueError(f"already collected, pass --replace: {', '.join(sorted(kept))}")
    selected = [g for g in groups if (g.name in names if names else g.name not in existing)]

    sources, samples = set(), set()

    def remember(documents):
        for document in documents:
            sources.add(document["source"])
            samples.update(text_key(text) for _, text in document["samples"])

    for path in directory.glob("*.jsonl"):
        if path.stem not in {group.name for group in selected}:
            with path.open(encoding="utf-8") as lines:
                remember(map(json.loads, lines))

    built = {}
    for group in selected:
        built[group.name] = build(group, sources, samples)
        remember(built[group.name])
    directory.mkdir(parents=True, exist_ok=True)
    for name, documents in built.items():
        (directory / f"{name}.jsonl").write_bytes(b"".join(map(document_line, documents)))
        print(f"{name}: {len(documents)} documents")
    return list(built)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("groups", nargs="*", metavar="GROUP")
    parser.add_argument("--replace", action="store_true", help="recollect the named groups")
    args = parser.parse_args()
    if args.replace and not args.groups:
        parser.error("--replace needs group names")
    try:
        if not collect(PATH, GROUPS, args.groups, replace=args.replace):
            print("every group is already collected")
    except (OSError, ValueError) as error:
        sys.exit(str(error))
