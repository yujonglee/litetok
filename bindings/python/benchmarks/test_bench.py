"""CodSpeed and local benchmarks for the Python bindings.

Text shape is an axis because CPython (PEP 393) stores compact ASCII, Latin-1,
and wider Unicode strings in different internal layouts before crossing PyO3.
"""

from __future__ import annotations

import json
from pathlib import Path

import pytest

import stopdividingbyfour

SHAPES = {
    "ascii": (
        "The quick brown fox jumps over the lazy dog, 12345 times! "
        "def foo(bar: int) -> int: return bar + 1\n"
    ),
    "latin1": (
        "Le café déjà vu coûte 12345 francs, señor! "
        "def foo(bar: int) -> int: return bar + 1  # über naïve\n"
    ),
    "unicode": (
        "서울의 오늘 날씨는 어떤가요? 東京の気温を確認してください。🚲 → 🚉 08:45\n"
    ),
}

SIZES = (16, 1024, 16384)


def _repeated(sample: str, chars: int) -> str:
    repeats = (chars + len(sample) - 1) // len(sample)
    return (sample * repeats)[:chars]


_TOKENIZER = stopdividingbyfour.TextTokenizer("o200k_base")
_TEXTS = {
    (shape, size): _repeated(sample, size)
    for shape, sample in SHAPES.items()
    for size in SIZES
}
_TURNS = tuple(
    _repeated(sample, 1024)
    for _, sample in (
        list(SHAPES.items()) * 3
    )[:8]
)


@pytest.mark.parametrize("shape", list(SHAPES.keys()))
@pytest.mark.parametrize("size", SIZES)
def test_count_estimate(benchmark, shape: str, size: int) -> None:
    text = _TEXTS[(shape, size)]
    result = benchmark(_TOKENIZER.count_estimate, text)
    assert result > 0


def test_prefix_8(benchmark) -> None:
    def run() -> int:
        prefix = _TOKENIZER.prefix()
        total = 0
        for turn in _TURNS:
            prefix.append(turn)
            total = prefix.estimate()
        return total

    assert benchmark(run) > 0


def test_estimate_messages(benchmark) -> None:
    text = _TEXTS[("ascii", 1024)]
    body = {"model": "claude-sonnet-5-5", "messages": [{"role": "user", "content": text}]}
    result = benchmark(stopdividingbyfour.estimate_messages, body)
    assert result.total > 0


_REQUESTS = Path(__file__).resolve().parents[3] / "crates/stopdividingbyfour-providers/tests/requests.json"
_CHATS = [
    pytest.param(case["body"], id=case["benchmark"])
    for case in json.loads(_REQUESTS.read_text(encoding="utf-8"))
    if "benchmark" in case
]


@pytest.mark.parametrize("body", _CHATS)
def test_estimate_chat_completions(benchmark, body) -> None:
    result = benchmark(stopdividingbyfour.estimate_chat_completions, body)
    assert result.total > 0
