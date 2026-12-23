"""Measure the tokens a provider's counting endpoint adds to one user message.

Fills [count_api.single_message_overhead] in the registry's family files for models without one. Reads
OPENAI_API_KEY, ANTHROPIC_API_KEY, MISTRAL_API_KEY and GEMINI_API_KEY. Only the PROBES are sent.
"""

import argparse
import json
import os
import re
import sys
import tomllib
from http.client import IncompleteRead
from pathlib import Path
from tempfile import TemporaryDirectory

from provider_api import post_json

FAMILIES = Path(__file__).resolve().parents[2] / "stopdividingbyfour-registry/families"
# Each starts with a letter and ends in a digit. BPE tokenizers split between the two, so the
# copies share no token.
PROBES = [
    "Hello, world 7",
    "Counting tokens is easy, once you know how: 1, 2, 3",
    "Paris is the capital of France; its population is about 2",
    "The meeting (in room B) starts at 9",
]


def request(provider, model, text):
    message = [{"role": "user", "content": text}]
    if provider in ("openai", "mistral"):
        host = "api.openai.com" if provider == "openai" else "api.mistral.ai"
        url = f"https://{host}/v1/responses/input_tokens"
        body = {"model": model, "input": message}
        key = os.environ[f"{provider.upper()}_API_KEY"]
        headers = {"Authorization": f"Bearer {key}"}
    elif provider == "anthropic":
        url = "https://api.anthropic.com/v1/messages/count_tokens"
        body = {"model": model, "messages": message}
        headers = {"x-api-key": os.environ["ANTHROPIC_API_KEY"], "anthropic-version": "2023-06-01"}
    elif provider == "gemini":
        if not re.fullmatch(r"[a-zA-Z0-9._-]+", model):
            raise ValueError("invalid Gemini model ID")
        url = f"https://generativelanguage.googleapis.com/v1beta/models/{model}:countTokens"
        body = {"contents": [{"role": "user", "parts": [{"text": text}]}]}
        headers = {"x-goog-api-key": os.environ["GEMINI_API_KEY"]}
    else:
        raise ValueError(f"unknown provider: {provider}")
    return url, body, headers


def count(provider, model, text):
    field = "totalTokens" if provider == "gemini" else "input_tokens"
    return post_json(*request(provider, model, text))[field]


def measure(count_text):
    """count(A) = overhead + a and count(AA) = overhead + 2a, so overhead = 2 count(A) - count(AA)."""
    values = {2 * count_text(probe) - count_text(probe * 2) for probe in PROBES}
    if len(values) != 1 or min(values) < 0:
        raise ValueError(f"the probes disagree: {sorted(values)}")
    return values.pop()


def uncalibrated(manifest):
    """The (provider, model) pairs that have no overhead in the file."""
    mapped = {m for mapping in manifest.get("source", []) if "framing" in mapping for m in mapping["models"]}
    for api in manifest.get("count_api", []):
        if "gemini_framing" in api:
            continue
        for model in api["models"]:
            if model not in mapped and model not in api.get("single_message_overhead", {}):
                yield api["provider"], model


def add_overhead(text, provider, overhead):
    """Insert measurements in their models' tables and verify the complete document."""
    expected = tomllib.loads(text)
    pending = set(uncalibrated(expected))
    for model, tokens in overhead.items():
        if (provider, model) not in pending:
            raise ValueError(f"no uncalibrated {provider} entry for {model}")
        if type(tokens) is not int or not 0 <= tokens <= 65535:
            raise ValueError(f"{model}: overhead must fit the registry's u16 field")

    updates = []
    for api in expected["count_api"]:
        values = {}
        if api["provider"] == provider:
            values = {model: overhead[model] for model in api["models"] if model in overhead}
        if values:
            api.setdefault("single_message_overhead", {}).update(values)
        updates.append(values)

    result = insert_overheads(text, updates)
    if tomllib.loads(result) != expected:
        raise ValueError("generated TOML differs from the expected calibration")
    return result


def insert_overheads(text, updates):
    """Apply one set of insertions per [[count_api]], retaining comments and formatting."""
    lines = text.splitlines(keepends=True)
    newline = "\r\n" if "\r\n" in text else "\n"
    headers = [(i, line.partition("#")[0].strip()) for i, line in enumerate(lines) if line.lstrip().startswith("[")]
    headers.append((len(lines), ""))
    ends = [headers[i + 1] for i, (_, name) in enumerate(headers) if name == "[[count_api]]"]
    # TOML arrays of tables preserve document order. Edit backwards to keep line offsets stable.
    for values, (end, following) in zip(reversed(updates), reversed(ends), strict=True):
        if not values:
            continue
        entries = [f"{json.dumps(model, ensure_ascii=False)} = {tokens}" for model, tokens in sorted(values.items())]
        if following == "[count_api.single_message_overhead]":
            at = end + 1
        else:
            at = end
            while not lines[at - 1].partition("#")[0].strip():
                at -= 1
            entries = ["", "[count_api.single_message_overhead]", *entries]
        if not lines[at - 1].endswith("\n"):
            lines[at - 1] += newline
        lines.insert(at, newline.join(entries) + newline)
    return "".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="save the results in the registry")
    args = parser.parse_args()
    failed = False
    for path in sorted(FAMILIES.glob("*/*.toml")):
        text = path.read_bytes().decode("utf-8")
        measured = {}
        for provider, model in uncalibrated(tomllib.loads(text)):
            if not os.environ.get(f"{provider.upper()}_API_KEY"):
                print(f"{model}: skipped, no {provider.upper()}_API_KEY", file=sys.stderr)
                continue
            try:
                overhead = measure(lambda probe: count(provider, model, probe))
            except (OSError, IncompleteRead, ValueError) as error:
                failed = True
                print(f"{model}: {error}", file=sys.stderr)
                continue
            print(f"{model}: {overhead}")
            measured.setdefault(provider, {})[model] = overhead
        if args.write and measured:
            try:
                for provider, overhead in measured.items():
                    text = add_overhead(text, provider, overhead)
            except ValueError as error:
                failed = True
                print(f"{path}: {error}", file=sys.stderr)
                continue
            with TemporaryDirectory(dir=path.parent) as temp:
                candidate = Path(temp) / path.name
                candidate.write_bytes(text.encode("utf-8"))
                candidate.chmod(path.stat().st_mode)
                candidate.replace(path)
    return failed


if __name__ == "__main__":
    sys.exit(main())
