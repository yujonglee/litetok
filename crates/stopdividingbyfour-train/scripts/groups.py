"""The corpus groups. To add one, append a Group and run collect_corpus.py."""

import functools
import io
import json
import re
import tarfile
import time
import urllib.parse
import urllib.request
from collections.abc import Callable, Iterable
from dataclasses import dataclass
from typing import NamedTuple

from corpus import text_key

WIKI = "https://datasets-server.huggingface.co/rows"
DOLLY = "https://huggingface.co/datasets/databricks/databricks-dolly-15k/resolve/bdd27f4d94b9c1f951818a7da7fd7aeea5dbff1a/databricks-dolly-15k.jsonl"
NPM = "https://registry.npmjs.org/npm/-/npm-11.4.2.tgz"
PYTHON = "https://www.python.org/ftp/python/3.13.1/Python-3.13.1.tar.xz"

EXCERPT_SIZES = ((5, 25), (30, 80), (86, 180), (200, 450), (500, 950))


class Candidate(NamedTuple):
    source: str
    """Stable URL of the document. Its hash decides the split."""
    title: str
    text: str


@dataclass(frozen=True)
class Group:
    name: str
    """File name in data/corpus, without the extension."""
    domain: str
    """Name that reports show errors under."""
    candidates: Callable[[], Iterable[Candidate]]
    excerpts: tuple[tuple[int, int], ...] | None = EXCERPT_SIZES
    """Length ranges to sample from each document, or None to keep the whole text as a prompt."""


@functools.cache
def fetch(url):
    for attempt in range(4):
        try:
            with urllib.request.urlopen(url, timeout=60) as response:
                return response.read()
        except OSError:
            if attempt == 3:
                raise
            time.sleep(1 + 2 * attempt)


def wikipedia(lang):
    def candidates():
        for offset in (718, 1549, 2752, 4932, 6820):
            query = dict(
                dataset="wikimedia/wikipedia",
                config="20231101." + lang,
                split="train",
                offset=offset,
                length=28,
            )
            for entry in json.loads(fetch(WIKI + "?" + urllib.parse.urlencode(query)))["rows"]:
                row = entry["row"]
                if len(row["text"]) >= 128:
                    yield Candidate(row["url"], row["title"], row["text"])

    return candidates


def archive(url, include):
    def candidates():
        with tarfile.open(fileobj=io.BytesIO(fetch(url))) as members:
            for member in members:
                if member.isfile() and member.size >= 128 and re.fullmatch(include, member.name):
                    text = members.extractfile(member).read().decode()
                    yield Candidate(url + "#" + member.name, "", text)

    return candidates


def dolly():
    for index, line in enumerate(fetch(DOLLY).splitlines()):
        row = json.loads(line)
        if not row["context"] and row["category"] in ("brainstorming", "open_qa", "creative_writing"):
            yield Candidate(DOLLY + "#" + str(index), "", row["instruction"])


def summaries():
    """Keep the instruction and passage together, using each passage only once."""
    contexts = set()
    for index, line in enumerate(fetch(DOLLY).splitlines()):
        row = json.loads(line)
        if row["category"] != "summarization":
            continue
        key = text_key(row["context"])
        if key and key not in contexts:
            contexts.add(key)
            text = row["instruction"] + "\n\n" + row["context"]
            yield Candidate(f"{DOLLY}#{index}", "", text)


GROUPS = (
    Group("english", "wiki-en", wikipedia("en")),
    Group("korean", "wiki-ko", wikipedia("ko")),
    Group("japanese", "wiki-ja", wikipedia("ja")),
    Group("chinese", "wiki-zh", wikipedia("zh")),
    Group("arabic", "wiki-ar", wikipedia("ar")),
    Group("russian", "wiki-ru", wikipedia("ru")),
    Group("spanish", "wiki-es", wikipedia("es")),
    Group("french", "wiki-fr", wikipedia("fr")),
    Group("german", "wiki-de", wikipedia("de")),
    Group("portuguese", "wiki-pt", wikipedia("pt")),
    Group("italian", "wiki-it", wikipedia("it")),
    Group("dutch", "wiki-nl", wikipedia("nl")),
    Group("polish", "wiki-pl", wikipedia("pl")),
    Group("turkish", "wiki-tr", wikipedia("tr")),
    Group("vietnamese", "wiki-vi", wikipedia("vi")),
    Group("indonesian", "wiki-id", wikipedia("id")),
    Group("ukrainian", "wiki-uk", wikipedia("uk")),
    Group("greek", "wiki-el", wikipedia("el")),
    Group("hebrew", "wiki-he", wikipedia("he")),
    Group("persian", "wiki-fa", wikipedia("fa")),
    Group("hindi", "wiki-hi", wikipedia("hi")),
    Group("bengali", "wiki-bn", wikipedia("bn")),
    Group("tamil", "wiki-ta", wikipedia("ta")),
    Group("thai", "wiki-th", wikipedia("th")),
    Group(
        "python",
        "python",
        archive(PYTHON, r"Python-3\.13\.1/Lib/(?!test/|encodings/|.*(?:test|__init__)\.py)[^/]+\.py"),
    ),
    # Use different packages for manifests than for the npm CLI source.
    Group("javascript", "javascript", archive(NPM, r"package/lib/.+\.js")),
    Group("json", "json", archive(NPM, r"package/node_modules/(?:@[^/]+/)?[^/]+/package\.json")),
    Group("prompts", "prompt", dolly, excerpts=None),
    Group("c", "c", archive(PYTHON, r"Python-3\.13\.1/(Modules|Objects|Python|Parser)/[^/]+\.c")),
    Group("rst", "rst", archive(PYTHON, r"Python-3\.13\.1/Doc/library/[^/]+\.rst")),
    Group("summaries", "summary", summaries, excerpts=None),
    Group("marathi", "wiki-mr", wikipedia("mr")),
    Group("urdu", "wiki-ur", wikipedia("ur")),
    Group("swahili", "wiki-sw", wikipedia("sw")),
)
