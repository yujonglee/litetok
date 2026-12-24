"""Count the frozen corpus with a hosted tokenizer and save its label file.

Sends every corpus text to the provider. Grok models use xAI's tokenizer and GROK_API_KEY. Other models
use their counting endpoint, the same API key as calibrate_overhead.py and the measured overhead from the
family file. The new counts must agree with the saved ones wherever the texts are the same.
"""

import argparse
import json
import os
import sys
import time
import tomllib
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from statistics import mean

from calibrate_overhead import FAMILIES, count
from corpus import DATA, labelled_texts, read_corpus
from provider_api import post_json


def xai_count(model, text):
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


def read_family(tokenizer):
    path = next(FAMILIES.glob(f"*/{tokenizer}.toml"), None)
    if path is None:
        raise ValueError(f"{tokenizer}: no family file")
    family = tomllib.loads(path.read_text(encoding="utf-8"))
    if family["evidence"] != "provider_counts":
        raise ValueError(f'{path}: a hosted tokenizer needs evidence = "provider_counts"')
    return family


def raw_counter(family, model):
    """A function that returns the model's token count of a raw text."""
    for api in family.get("count_api", []):
        if model not in api["models"]:
            continue
        provider = api["provider"]
        if provider == "anthropic":
            raise ValueError(f"{model}: Anthropic request counts are not raw-text labels")
        if "gemini_framing" in api:
            overhead = api["gemini_framing"]["first_user"]
        else:
            overhead = api.get("single_message_overhead", {}).get(model)
        if overhead is None:
            raise ValueError(f"{model}: no measured overhead. Run calibrate_overhead.py --write first")
        return lambda text: count(provider, model, text) - overhead
    if model.startswith("grok-"):
        return lambda text: xai_count(model, text)
    raise ValueError(f"{model}: no [[count_api]] lists it, and collect_hosted.py has no other way to count it")


def collect(tokenizer, model, count_text):
    def checked(text):
        tokens = count_text(text)
        size = len(text.encode())
        if not min(size, 1) <= tokens <= size:
            raise ValueError(f"{model}: {tokens} tokens are impossible for {text[:60]!r}")
        return tokens

    splits, corpus_sha256, fixtures_sha256 = labelled_texts(DATA)
    with ThreadPoolExecutor(4) as pool:
        counts = {
            split: list(pool.map(checked, splits[split], buffersize=8)) for split in sorted(splits)
        }
    return {
        "tokenizer_id": tokenizer,
        "source": {"type": "raw_text_counts", "model": model},
        "corpus_sha256": corpus_sha256,
        "fixtures_sha256": fixtures_sha256,
        "counts": counts,
    }


def disagreement(old, new, corpus_rows):
    """Why `new` may be wrong, or None. `corpus_rows` counts each split's rows before its fixtures."""
    pairs = []
    for split, counts in new["counts"].items():
        before = old["counts"].get(split, [])
        rows = corpus_rows[split]
        if old["corpus_sha256"] == new["corpus_sha256"]:
            pairs += zip(before[:rows], counts[:rows])
        if old["fixtures_sha256"] == new["fixtures_sha256"]:
            # The corpus rows before them may differ in number, so align the fixtures at the end.
            pairs += zip(reversed(before), reversed(counts[rows:]))
    if not pairs:
        return "the corpus and the fixtures both changed, so no count can be compared"
    ratios = [after / before for before, after in pairs if after != before]
    if ratios:
        return (
            f"{len(ratios)} of {len(pairs)} unchanged texts have a different count, "
            f"on average {mean(ratios):.3f} times the saved one"
        )
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tokenizer", help="a tokenizer ID with provider_counts evidence, such as grok-4.7")
    parser.add_argument("--replace", action="store_true", help="save the counts even if they disagree")
    args = parser.parse_args()
    try:
        family = read_family(args.tokenizer)
        model = family["label_source"]
        labels = collect(args.tokenizer, model, raw_counter(family, model))
    except (OSError, ValueError) as error:
        sys.exit(str(error))
    path = DATA / f"labels/{args.tokenizer}.json"
    if path.exists():
        corpus_rows = Counter(split for split, _, _ in read_corpus(DATA / "corpus")[0])
        problem = disagreement(json.loads(path.read_bytes()), labels, corpus_rows)
        if problem and not args.replace:
            sys.exit(f"{path}: {problem}. Nothing was saved. Use --replace to accept the new counts")
        if problem:
            print(problem)
    path.write_bytes(json.dumps(labels, separators=(",", ":")).encode() + b"\n")
    print(f"saved {path}; now run the train target")


if __name__ == "__main__":
    main()
