"""Type-check literals against the installed SDK and the same fixtures as Node."""

import json
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

import stopdividingbyfour as sdk


def calls(api, body, *, invalid=False):
    # Strict mypy rejects unused ignores, so widening the stub also fails this check.
    expect = "  # type: ignore" if invalid else ""
    for receiver in ("sdk", "estimator"):
        yield f"{receiver}.estimate_{api}({body!r}){expect}"


def examples():
    yield "import stopdividingbyfour as sdk"
    yield "estimator = sdk.Estimator()"
    for api, name in (("messages", "Messages"), ("chat_completions", "ChatCompletions"), ("responses", "Responses")):
        yield f"def count_{api}(body: sdk.{name}) -> sdk.RequestEstimate:"
        yield f"    return sdk.estimate_{api}(body)"
    root = Path(__file__).resolve().parents[2]
    fixtures = root / "crates/stopdividingbyfour-providers/tests/requests.json"
    for case in json.loads(fixtures.read_text(encoding="utf-8")):
        if "estimate" not in case:
            continue
        api, body = case["api"], case["body"]
        yield from calls(api, body)
        for key in body:
            partial = body.copy()
            del partial[key]
            try:
                getattr(sdk, f"estimate_{api}")(partial)
            except ValueError as error:
                if not str(error).startswith("invalid request body: missing field "):
                    raise
                yield from calls(api, partial, invalid=True)
            else:
                yield from calls(api, partial)

    yield from calls("messages", {"model": "m", "messages": [{"role": "user"}]}, invalid=True)
    yield from calls("chat_completions", {"model": "m", "messages": [], "parallel_tool_calls": "false"}, invalid=True)
    yield from calls("responses", {"model": "m", "input": [{"type": "function_call", "name": "look"}]}, invalid=True)
    yield from calls("responses", {"model": "m", "prompt": {"id": "stored"}}, invalid=True)
    yield from calls("responses", {"model": "m", "input": [{"type": None, "role": "user"}]})


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        path = Path(directory) / "provider_fixtures.py"
        path.write_text("\n".join(examples()), encoding="utf-8")
        subprocess.run(
            [sys.executable, "-I", "-m", "mypy", "--strict", "--python-version", "3.10", str(path)],
            cwd=directory,
            check=True,
        )
