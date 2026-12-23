"""Replay JSON lines from the Rust property runner through the installed package."""

import json
import sys
import traceback
from pathlib import Path

import stopdividingbyfour as sdk

estimator = sdk.Estimator()
snapshot = Path(__file__).resolve().parents[2] / "apps/registry/public/v1/latest.json"
registry = sdk.Registry.from_json(snapshot.read_text(encoding="utf-8"))
custom = sdk.Estimator(registry=registry, models=[{"id": "local", "base": "claude-sonnet-5-5"}])


def replay(case):
    api = case["api"]
    if api == "image":
        model = sdk.Model(case["model"])
        png = bytes(case["png"])
        width, height, detail = case["width"], case["height"], case["detail"]
        dims = sdk.image_dimensions(png)
        assert (dims.width, dims.height, dims.format) == (width, height, "png")
        assert model.count_image(width, height, detail) == case["count"]
        assert sdk.ImageCounter.from_model(model.id).count_bytes(png, detail) == case["count"]
        return
    if api == "media":
        model = sdk.Model(case["model"])
        duration = case["duration"]
        assert sdk.AudioCounter.from_model(model.id).count(duration) == case["audio"]
        assert model.count_video(duration) == case["video"]
        assert sdk.VideoCounter.from_model(model.id).count(duration, include_audio=False) == case["silent"]
        return
    if api == "prefix":
        tokenizer = sdk.TextTokenizer(case["name"])
        prefix = tokenizer.prefix()
        prefix.append(case["first"])
        fork = prefix.fork()
        fork.append(case["suffix"])
        assert prefix.estimate() == case["before"]
        assert fork.estimate() == case["count"]
        assert tokenizer.count_estimate(case["first"] + case["suffix"]) == case["count"]
        return
    if api == "text":
        result = sdk.estimate_text(case["model"], case["text"])
        check_fields(result, case["estimate"])
        if case["model"] == "gpt-4o":
            assert custom.count_estimate(case["model"], case["text"]) == result.count
        return
    for target in (sdk, estimator, custom):
        try:
            result = getattr(target, "estimate_" + api)(case["body"])
        except ValueError as error:
            if case.get("malformed"):
                assert str(error).startswith("invalid request body: "), str(error)
            else:
                assert str(error) == case.get("error"), str(error)
        else:
            check_fields(result, case["estimate"])
    if "estimate" in case and api == "messages" and case["body"]["model"] == "claude-sonnet-5-5":
        result = custom.estimate_messages({**case["body"], "model": "local"})
        check_fields(result, {**case["estimate"], "calibrated": False})


def check_fields(result, expected):
    actual = {key: getattr(result, key) for key in expected}
    for key, value in expected.items():
        assert type(actual[key]) is type(value), (key, type(actual[key]), type(value))
    assert actual == expected, actual


for line in sys.stdin:
    try:
        replay(json.loads(line))
    except Exception:
        print(json.dumps({"registry": registry.version, "error": traceback.format_exc()}), flush=True)
    else:
        print("ok", flush=True)
