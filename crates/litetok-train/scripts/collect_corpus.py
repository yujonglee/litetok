"""Collect the reference corpus into data/corpus, splitting by document before sampling."""

import concurrent.futures
import hashlib
import io
import json
import random
import re
import tarfile
import time
import urllib.parse
import urllib.request
from collections import Counter
from pathlib import Path

PATH = Path(__file__).resolve().parents[1] / "data" / "corpus"
FIELDS = ("source", "domain", "split", "samples")
# One file per domain. The trainer reads every file and orders documents itself.
FILES = {
    "wiki-en": "english",
    "wiki-ko": "korean",
    "wiki-ja": "japanese",
    "wiki-zh": "chinese",
    "wiki-ar": "arabic",
    "wiki-ru": "russian",
    "python": "python",
    "javascript": "javascript",
    "json": "json",
    "prompt": "prompts",
}
WIKI = "https://datasets-server.huggingface.co/rows"
DOLLY = "https://huggingface.co/datasets/databricks/databricks-dolly-15k/resolve/bdd27f4d94b9c1f951818a7da7fd7aeea5dbff1a/databricks-dolly-15k.jsonl"
NPM = "https://registry.npmjs.org/npm/-/npm-11.4.2.tgz"
PYTHON = "https://www.python.org/ftp/python/3.13.1/Python-3.13.1.tar.xz"


def fetch(url):
    for attempt in range(4):
        try:
            with urllib.request.urlopen(url, timeout=60) as response:
                return response.read()
        except OSError:
            if attempt == 3:
                raise
            time.sleep(1 + 2 * attempt)


def stable(value):
    return hashlib.sha256(value.encode()).hexdigest()


def wiki_batch(task):
    lang, offset = task
    query = dict(
        dataset="wikimedia/wikipedia",
        config="20231101." + lang,
        split="train",
        offset=offset,
        length=28,
    )
    rows = json.loads(fetch(WIKI + "?" + urllib.parse.urlencode(query)))["rows"]
    return [
        ("wiki-" + lang, row["row"]["url"], row["row"]["title"], row["row"]["text"])
        for row in rows
        if len(row["row"]["text"]) >= 128
    ]


def archive_docs(url, include, domain):
    result = []
    with tarfile.open(fileobj=io.BytesIO(fetch(url))) as archive:
        for member in archive:
            if (
                member.isfile()
                and include.fullmatch(member.name)
                and member.size >= 128
            ):
                text = archive.extractfile(member).read().decode()
                result.append((domain, url + "#" + member.name, "", text))
    return result


def collect():
    tasks = [
        (lang, offset)
        for lang in ("en", "ja", "ko", "zh", "ru", "ar")
        for offset in (718, 1549, 2752, 4932, 6820)
    ]
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        docs = [doc for batch in pool.map(wiki_batch, tasks) for doc in batch]
    docs += archive_docs(
        PYTHON,
        re.compile(
            r"Python-3\.13\.1/Lib/(?!test/|encodings/|.*(?:test|__init__)\.py)[^/]+\.py"
        ),
        "python",
    )
    # Use different packages for manifests than for the npm CLI source.
    npm_archive = fetch(NPM)
    with tarfile.open(fileobj=io.BytesIO(npm_archive)) as archive:
        for member in archive:
            name = member.name
            if not member.isfile() or member.size < 128:
                continue
            if re.fullmatch(r"package/lib/.+\.js", name):
                domain = "javascript"
            elif re.fullmatch(
                r"package/node_modules/(?:@[^/]+/)?[^/]+/package\.json", name
            ):
                domain = "json"
            else:
                continue
            docs.append(
                (
                    domain,
                    NPM + "#" + name,
                    "",
                    archive.extractfile(member).read().decode(),
                )
            )
    for index, line in enumerate(fetch(DOLLY).splitlines()):
        row = json.loads(line)
        if not row["context"] and row["category"] in (
            "brainstorming",
            "open_qa",
            "creative_writing",
        ):
            docs.append(("prompt", DOLLY + "#" + str(index), "", row["instruction"]))
    return docs


def document_line(document):
    """The snapshot digest covers the exact bytes of each JSONL record."""
    ordered = {field: document[field] for field in FIELDS}
    return (json.dumps(ordered, ensure_ascii=False) + "\n").encode("utf-8")


def build():
    docs = sorted(collect(), key=lambda x: stable(x[1]))
    seen_docs, seen_rows = set(), set()
    counts = Counter()
    output = []
    for domain, source, title, text in docs:
        rank = counts[domain]
        fingerprint = " ".join(text.split()).casefold()
        if rank >= 96 or fingerprint in seen_docs:
            continue
        split = (
            "train"
            if rank < 60
            else "validation"
            if rank < 72
            else "calibration"
            if rank < 84
            else "test"
        )
        rng = random.Random(stable(source))
        rows = []
        if title:
            rows.append(("title", title))
        if domain == "prompt":
            rows.append(("prompt", text))
        else:
            sizes = [
                rng.randint(a, b)
                for a, b in ((5, 25), (30, 80), (86, 180), (200, 450), (500, 950))
            ]
            for size in sizes:
                if size <= len(text):
                    start = rng.randrange(len(text) - size + 1)
                    rows.append(("excerpt", text[start : start + size]))
        samples = []
        for kind, sample in rows:
            key = " ".join(sample.split()).casefold()
            if key and key not in seen_rows:
                seen_rows.add(key)
                samples.append([kind, sample])
        if samples:
            output.append(
                dict(source=source, domain=domain, split=split, samples=samples)
            )
            seen_docs.add(fingerprint)
            counts[domain] += 1
    if len(counts) != 10 or min(counts.values()) != 96:
        raise ValueError(f"insufficient documents: {counts}")
    PATH.mkdir(parents=True, exist_ok=True)
    for domain, name in FILES.items():
        lines = (document_line(d) for d in output if d["domain"] == domain)
        (PATH / f"{name}.jsonl").write_bytes(b"".join(lines))
    print(counts, PATH)


if __name__ == "__main__":
    build()
