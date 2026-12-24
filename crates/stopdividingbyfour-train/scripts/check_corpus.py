"""Check the committed training corpus, optionally fixing JSONL formatting."""

import argparse
import json
import sys
from collections import Counter
from pathlib import Path
from tempfile import TemporaryDirectory

from collect_corpus import FIELDS, PATH, SPLIT_SIZES, document_line, text_key

SPLITS = tuple(SPLIT_SIZES)
# With fewer, a sampling accident in one domain can hide a real loss there.
MIN_TRAIN_DOCUMENTS = 20
FIXTURES_PATH = PATH.parent / "fixtures.jsonl"
FIXTURE_FIELDS = ("split", "tag", "text")
FIXTURE_SPLITS = SPLITS + ("legacy_short", "legacy_long")


def unique_fields(pairs):
    # json.loads would silently discard earlier values when formatting.
    obj = {}
    for key, value in pairs:
        if key in obj:
            raise ValueError(f"duplicate field {key!r}")
        obj[key] = value
    return obj


def require_string(value, field):
    if not isinstance(value, str) or not value.strip():
        raise ValueError(f"{field} must be a non-blank string")


def parse_document(raw):
    if not raw.strip():
        raise ValueError("blank line")
    doc = json.loads(raw.decode("utf-8"), object_pairs_hook=unique_fields)
    if not isinstance(doc, dict):
        raise ValueError("expected a document object")
    for field in FIELDS:
        if field not in doc:
            raise ValueError(f"missing field {field!r}")
    for field in doc:
        if field not in FIELDS:
            raise ValueError(f"unexpected field {field!r}")
    require_string(doc["source"], "source")
    require_string(doc["domain"], "domain")
    if doc["split"] not in SPLITS:
        raise ValueError(f"split must be one of {', '.join(SPLITS)}")
    if not isinstance(doc["samples"], list) or not doc["samples"]:
        raise ValueError("samples must be a non-empty array")
    for i, sample in enumerate(doc["samples"]):
        if not isinstance(sample, list) or len(sample) != 2:
            raise ValueError(f"samples[{i}] must be a [kind, text] pair")
        require_string(sample[0], f"samples[{i}][0] (kind)")
        require_string(sample[1], f"samples[{i}][1] (text)")
    return doc


def remember(seen, key, field, location):
    if key in seen:
        raise ValueError(f"{location}: duplicate {field}, first seen at {seen[key]}")
    seen[key] = location


def documents(path):
    with path.open("rb") as lines:
        for number, raw in enumerate(lines, 1):
            location = f"{path}:{number}"
            try:
                doc = parse_document(raw)
                line = document_line(doc)
            except ValueError as error:
                raise ValueError(f"{location}: {error}") from error
            yield location, doc, line, line != raw


def check(directory: Path, *, write=False, min_train=1):
    files = sorted(directory.glob("*.jsonl"))
    if not files:
        raise ValueError(f"{directory}: no .jsonl files")
    sources, samples = {}, {}
    groups = {}
    changes = {}
    for path in files:
        formatted = bytearray()
        changed = False
        for location, doc, line, needs_format in documents(path):
            remember(sources, doc["source"], "source", location)
            groups.setdefault(doc["domain"], Counter())[doc["split"]] += 1
            for i, (_, text) in enumerate(doc["samples"]):
                remember(samples, text_key(text), "sample", f"{location} samples[{i}]")
            if needs_format and not write:
                raise ValueError(
                    f"{location}: noncanonical JSONL. Run mise exec -- pnpm nx run stopdividingbyfour-train:fmt-corpus"
                )
            changed |= needs_format
            formatted.extend(line)
        if not formatted:
            raise ValueError(f"{path}: empty file")
        if changed:
            changes[path] = formatted

    for group, splits in sorted(groups.items()):
        if missing := set(SPLITS) - splits.keys():
            raise ValueError(f"{directory}: {group}: missing splits: {', '.join(sorted(missing))}")
        if splits["train"] < min_train:
            raise ValueError(
                f"{directory}: {group}: {splits['train']} train documents, need {min_train}"
            )

    # Validate the entire corpus before replacing any file.
    if changes:
        with TemporaryDirectory(dir=directory) as temp:
            for path, content in changes.items():
                (Path(temp) / path.name).write_bytes(content)
            for path in changes:
                (Path(temp) / path.name).replace(path)
                print(f"Formatted {path}")
    print(f"Checked {len(sources)} documents and {len(samples)} samples in {len(files)} files")


def check_fixtures(path: Path):
    count = 0
    with path.open("rb") as lines:
        for number, raw in enumerate(lines, 1):
            location = f"{path}:{number}"
            if not raw.strip():
                raise ValueError(f"{location}: blank line")
            try:
                row = json.loads(raw.decode("utf-8"), object_pairs_hook=unique_fields)
            except (UnicodeDecodeError, ValueError) as error:
                raise ValueError(f"{location}: {error}") from error
            if not isinstance(row, dict):
                raise ValueError(f"{location}: expected a fixture object")
            for field in FIXTURE_FIELDS:
                if field not in row:
                    raise ValueError(f"{location}: missing field {field!r}")
            for field in row:
                if field not in FIXTURE_FIELDS:
                    raise ValueError(f"{location}: unexpected field {field!r}")
            if row["split"] not in FIXTURE_SPLITS:
                raise ValueError(
                    f"{location}: split must be one of {', '.join(FIXTURE_SPLITS)}"
                )
            require_string(row["tag"], f"{location}: tag")
            if not isinstance(row["text"], str):
                raise ValueError(f"{location}: text must be a string")
            count += 1
    if count == 0:
        raise ValueError(f"{path}: empty file")
    print(f"Checked {count} fixtures in {path.name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="fix formatting in place")
    args = parser.parse_args()
    try:
        check(PATH, write=args.write, min_train=MIN_TRAIN_DOCUMENTS)
        check_fixtures(FIXTURES_PATH)
    except (OSError, ValueError) as error:
        sys.exit(str(error))


if __name__ == "__main__":
    main()
