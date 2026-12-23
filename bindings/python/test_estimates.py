"""Run against both maturin develop and the installed release wheel."""

import json
import pathlib
import random
import struct
import threading
from collections import UserList
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from types import MappingProxyType
from typing import get_args

import pytest

import stopdividingbyfour

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
REQUEST_CASES = json.loads(
    (REPO_ROOT / "crates/stopdividingbyfour-providers/tests/requests.json").read_text(encoding="utf-8")
)

CUSTOM_MODEL_CASES = json.loads(
    (REPO_ROOT / "crates/stopdividingbyfour-providers/tests/custom-models.json").read_text(encoding="utf-8")
)


@pytest.mark.parametrize(
    "model, estimator, fallback",
    [
        ("gpt-6-astra", "o200k_base", None),
        ("gemini-2.5-pro", "o200k_base", "no_estimator"),
        ("gemini-3.5-flash", "gemma4-json", None),
        ("grok-4.3-latest", "grok-4.20", None),
        ("grok-build-latest", "grok-4.7", None),
        ("Qwen/Qwen3-8B", "qwen3", None),
        ("meta-models/Muse-Spark-Open-816B-A42B", "muse-spark", None),
        ("qwen3.7-plus", "o200k_base", "unknown_model"),
    ],
)
def test_estimate_text(model, estimator, fallback):
    text = "Hello, 세계!"
    result = stopdividingbyfour.estimate_text(model, text)
    assert isinstance(result, stopdividingbyfour.TextEstimate)
    assert result.count == stopdividingbyfour.TextTokenizer(estimator).count_estimate(text)
    assert result.estimator == estimator
    assert result.fallback == fallback
    if fallback:
        with pytest.raises(ValueError):
            stopdividingbyfour.TextTokenizer.from_model(model)


def make_png_header(width: int, height: int) -> bytes:
    return (
        b"\x89PNG\r\n\x1a\n"
        + struct.pack(">I", 13)
        + b"IHDR"
        + struct.pack(">II", width, height)
    )


def cases():
    yield ""
    yield "Hello, world!"
    rng = random.Random(42)
    pieces = ["a", "Z", "7", " ", "\n", "\0", "!", "é", "e\u0301", "한", "東京", "🐾"]
    widths = [0, 1, 7, 15, 16, 17, 31, 32, 33, 63, 64, 65]
    for _ in range(512):
        yield "".join(
            rng.choice(pieces) * rng.choice(widths) for _ in range(rng.randint(1, 12))
        )


@pytest.mark.parametrize("name", stopdividingbyfour.tokenizers())
def test_prefixes_match_full_scans(name):
    tokenizer = stopdividingbyfour.TextTokenizer(name)
    for text in cases():
        count = tokenizer.count_estimate(text)
        assert isinstance(count, int)
        assert count > 0 if text else count == 0

        split = len(text) // 2
        prefix = tokenizer.prefix()
        prefix.append(text[:split])
        fork = prefix.fork()
        fork.append(text[split:])
        assert fork.estimate() == count, text
        assert prefix.estimate() == tokenizer.count_estimate(text[:split]), text


def test_token_counter_reprs():
    counters = (
        stopdividingbyfour.TextTokenizer("o200k_base"),
        stopdividingbyfour.ImageCounter("openai-tile-85-170"),
        stopdividingbyfour.AudioCounter("gemini-audio-32tps"),
        stopdividingbyfour.VideoCounter("gemini-video-2"),
    )
    assert [repr(counter) for counter in counters] == [
        'TextTokenizer("o200k_base")',
        'ImageCounter("openai-tile-85-170")',
        'AudioCounter("gemini-audio-32tps")',
        'VideoCounter("gemini-video-2")',
    ]


def test_multimodal_models_and_media():
    assert "llama3" in stopdividingbyfour.tokenizers()
    assert "openai-tile-85-170" in stopdividingbyfour.image_specs()
    assert "gemini-audio-32tps" in stopdividingbyfour.audio_specs()

    gpt4o = stopdividingbyfour.Model("gpt-4o")
    gpt51 = stopdividingbyfour.Model("gpt-5.1")
    gpt54 = stopdividingbyfour.Model("gpt-5.4")
    assert gpt4o.text.name == "o200k_base"
    assert gpt51.text.name == "o200k_base"
    assert gpt54.text.name == "o200k_base"
    assert gpt4o.image.name == "openai-tile-85-170"
    assert gpt51.image.name == "openai-tile-70-140"
    assert gpt54.image.name == "openai-patch-gpt-5.4"
    assert gpt4o.count_image(1024, 1024, "high") == 765
    assert gpt4o.count_image(1024, 1024, "low") == 85
    assert gpt51.count_image(1024, 1024, "high") == 630
    for detail in get_args(stopdividingbyfour.ImageDetail):
        assert gpt4o.count_image(1024, 1024, detail) > 0

    png = make_png_header(1024, 1024)
    dims = stopdividingbyfour.image_dimensions(png)
    assert (dims.width, dims.height, dims.format) == (1024, 1024, "png")
    assert dims.format in get_args(stopdividingbyfour.ImageFormat)
    assert gpt4o.count_image_bytes(png, "high") == 765
    assert stopdividingbyfour.ImageCounter.from_model("gpt-4o").count_bytes(png, "low") == 85

    gemini = stopdividingbyfour.Model("gemini-2.5-flash")
    assert gemini.audio.name == "gemini-audio-32tps"
    assert gemini.count_audio(1000) == 32
    assert stopdividingbyfour.AudioCounter.from_model("gemini-2.5-flash").count(1500) == 48


def test_custom_model_fields_match_shared_cases():
    # Include every new framing field in a successful shared case.
    models = [model for case in CUSTOM_MODEL_CASES if "estimate" in case for model in case["models"]]
    frames = [model["framing"] for model in models if "framing" in model]
    tools = [frame["tools"] for frame in frames if "tools" in frame]
    assert {key for model in models for key in model} == stopdividingbyfour.CustomModel.__annotations__.keys()
    assert {key for frame in frames for key in frame} == stopdividingbyfour.Framing.__annotations__.keys()
    assert {key for tool in tools for key in tool} == stopdividingbyfour.ToolFraming.__annotations__.keys()


def user_message(model, content="Hi"):
    return {"model": model, "messages": [{"role": "user", "content": content}]}


@pytest.mark.parametrize("model", stopdividingbyfour.request_models())
def test_single_user_messages(model):
    for text in cases():
        estimate = stopdividingbyfour.estimate_messages(user_message(model, text))
        assert estimate.total == estimate.text + estimate.overhead
        assert estimate.total > 0
        if not text:
            assert estimate.text == 0
            assert not estimate.calibrated


def test_error_paths():
    with pytest.raises(ValueError):
        stopdividingbyfour.TextTokenizer("not-a-real-tokenizer")
    with pytest.raises(ValueError):
        stopdividingbyfour.TextTokenizer.from_name("not-a-real-tokenizer")
    with pytest.raises(ValueError):
        stopdividingbyfour.Model("not-a-real-model")
    with pytest.raises(ValueError):
        stopdividingbyfour.Model("gpt-4o").count_image(0, 100)
    with pytest.raises(ValueError):
        stopdividingbyfour.image_dimensions(b"nope")
    with pytest.raises(ValueError):
        stopdividingbyfour.estimate_messages(user_message("not-a-real-model"))
    with pytest.raises(TypeError):
        stopdividingbyfour.PrefixEstimate()


@pytest.mark.parametrize("name", stopdividingbyfour.tokenizers())
def test_tokenizer_surface(name):
    tokenizer = stopdividingbyfour.TextTokenizer.from_name(name)
    assert tokenizer.name == name
    if name in {"grok-4.20", "grok-4.7"}:
        assert tokenizer.family == "unknown"
    else:
        assert tokenizer.family in {"bpe", "wordpiece", "unigram", "wordlevel"}


def test_provider_bodies():
    claude = "claude-sonnet-5-5"
    content = [{"type": "text", "text": "Hello, Claude"}]
    messages = {"model": claude, "max_tokens": 1024, "messages": [{"role": "user", "content": content}]}
    estimate = stopdividingbyfour.estimate_messages(messages)
    assert estimate.total == stopdividingbyfour.estimate_messages(user_message(claude, "Hello, Claude")).total
    assert estimate.calibrated
    assert repr(estimate).endswith(f", total={estimate.total}, calibrated=True)")

    assert "claude-opus-5-5" in stopdividingbyfour.request_models()
    for model in stopdividingbyfour.request_models():
        sibling = stopdividingbyfour.estimate_messages({**messages, "model": model})
        assert sibling.text == estimate.text
        assert sibling.total == stopdividingbyfour.estimate_messages(user_message(model, "Hello, Claude")).total
        assert sibling.calibrated == (model == claude)

    chat = {"model": "gpt-4o", "messages": [{"role": "user", "content": "안녕 🐾"}]}
    responses = {"model": "gpt-4o", "input": "안녕 🐾"}
    estimate = stopdividingbyfour.estimate_chat_completions(chat)
    assert estimate == stopdividingbyfour.estimate_responses(responses)
    tokenizer = stopdividingbyfour.TextTokenizer("o200k_base")
    assert estimate.text == tokenizer.count_estimate("user") + tokenizer.count_estimate("안녕 🐾")
    assert estimate.overhead == 6
    assert not estimate.calibrated

    proxy = MappingProxyType({**chat, "messages": [MappingProxyType(chat["messages"][0])]})
    assert stopdividingbyfour.estimate_chat_completions(proxy) == estimate


@pytest.mark.parametrize("case", REQUEST_CASES, ids=lambda case: f"{case['api']}: {case['name']}")
def test_shared_request_cases(case):
    estimate = getattr(stopdividingbyfour, "estimate_" + case["api"])
    if "estimate" in case:
        actual = estimate(case["body"])
        expected = case["estimate"]
        assert {key: getattr(actual, key) for key in expected} == expected
        assert actual.total == actual.text + actual.image + actual.audio + actual.overhead
        return
    with pytest.raises(ValueError) as raised:
        estimate(case["body"])
    if "error" in case:
        assert str(raised.value) == case["error"]
    else:
        assert str(raised.value).startswith("invalid request body: ")


@pytest.mark.parametrize("case", CUSTOM_MODEL_CASES, ids=lambda case: case["name"])
def test_shared_custom_model_cases(case):
    def run():
        estimator = stopdividingbyfour.Estimator(models=case["models"])
        return getattr(estimator, "estimate_" + case["api"])(case["body"])

    if "estimate" in case:
        actual = run()
        assert {key: getattr(actual, key) for key in case["estimate"]} == case["estimate"]
        return
    with pytest.raises(ValueError) as raised:
        run()
    assert str(raised.value) == case["error"]


def test_custom_models():
    claude = "claude-sonnet-5-5"
    model: stopdividingbyfour.CustomModel = {"id": "claude-next", "base": claude, "framing": {"reply": 106}}
    estimator = stopdividingbyfour.Estimator(models=(MappingProxyType(model),))
    expected = stopdividingbyfour.estimate_messages(user_message(claude)).total
    assert estimator.estimate_messages(user_message("claude-next")).total == expected + 100
    from_user_list = stopdividingbyfour.Estimator(models=UserList([model]))
    assert from_user_list.estimate_messages(user_message("claude-next")).total == expected + 100
    assert estimator.estimate_messages(user_message(claude)).total == expected
    assert stopdividingbyfour.Estimator().estimate_messages(user_message(claude)).total == expected
    assert not estimator.estimate_messages(user_message("claude-next", "")).calibrated
    with pytest.raises(ValueError):
        stopdividingbyfour.estimate_messages(user_message("claude-next"))
    with pytest.raises(ValueError):
        stopdividingbyfour.Estimator(models=[{**model, "framing": {"reply": float("nan")}}])
    with pytest.raises(TypeError):
        stopdividingbyfour.Estimator([model])


@pytest.fixture
def registry_url():
    file = REPO_ROOT / "crates/stopdividingbyfour-providers/tests/registry.json"

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            found = self.path == "/v1/latest.json"
            self.send_response(200 if found or self.path.startswith("/html/") else 500)
            self.end_headers()
            self.wfile.write(file.read_bytes() if found else b"<html>")

        def log_message(self, format, *args):
            pass

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        yield f"http://127.0.0.1:{server.server_port}"
        server.shutdown()


def test_fetch(registry_url):
    fetch = stopdividingbyfour.Estimator.fetch
    claude, mythos = "claude-sonnet-5-5", "claude-mythos-5"
    expected = stopdividingbyfour.estimate_messages(user_message(claude)).total
    url = registry_url + "/v1"

    fetched = fetch(url=url)
    assert (fetched.registry_version, fetched.registry_error) == (7, None)
    assert fetched.estimate_messages(user_message(mythos)).total == expected + 100
    assert fetched.estimate_messages(user_message("claude-next")).total == expected + 200

    models: list[stopdividingbyfour.CustomModel] = [
        {"id": mythos, "base": claude, "framing": {"reply": 7}},
        {"id": "mine", "base": "claude-next", "framing": {"per_message": 3}},
    ]
    custom = fetch(url=url, models=models)
    assert custom.estimate_messages(user_message(mythos)).total == expected + 1
    assert custom.estimate_messages(user_message("mine")).total == expected + 201

    for path, reason in [("/error", "500"), ("/html", "invalid registry: ")]:
        fallback = fetch(url=registry_url + path)
        assert fallback.registry_version is None
        assert fallback.registry_error is not None and reason in fallback.registry_error
        assert fallback.estimate_messages(user_message(claude)).total == expected

    with pytest.raises(ValueError):
        fetch(url=url, models=[{"id": "mine"}])
    assert stopdividingbyfour.Estimator().registry_version is None


def test_registry_generations():
    file = json.loads((REPO_ROOT / "crates/stopdividingbyfour-providers/tests/registry.json").read_text())

    def load():
        registry = stopdividingbyfour.Registry.from_json(json.dumps(file))
        return stopdividingbyfour.Estimator(registry=registry)

    old = load()
    text = "Hello world"
    body = {"model": "claude-sonnet-5-5", "messages": [{"role": "user", "content": text}]}
    before = old.count_estimate("gpt-4o", text)
    file["models"][0]["framing"]["reply"] = 16
    file["fits"][1]["bits"][0] = 1120477417  # Increase the bias by 100.
    with pytest.raises(ValueError, match="invalid registry"):
        load()
    file["fits"][1]["coefficients_sha256"] = "197c90a2f743e0ed02b738788e23a739de3cbf8b1e09eb8f9192d5e22e4fdaa6"
    updated = load()
    assert updated.count_estimate("gpt-4o", text) == before + 100
    assert old.count_estimate("gpt-4o", text) == before
    for estimator, total, calibrated in [(old, 12, True), (updated, 22, False)]:
        estimate = estimator.estimate_messages(body)
        assert (estimate.total, estimate.calibrated) == (total, calibrated)


def test_registry_from_json():
    json = (REPO_ROOT / "crates/stopdividingbyfour-providers/tests/registry.json").read_text()
    registry = stopdividingbyfour.Registry.from_json(json)
    assert (registry.version, registry.json, repr(registry)) == (7, json, "Registry(version=7)")
    estimator = stopdividingbyfour.Estimator(registry=registry, models=[{"id": "mine", "base": "claude-next"}])
    expected = stopdividingbyfour.estimate_messages(user_message("claude-sonnet-5-5")).total
    assert estimator.registry_version == 7
    assert estimator.count_estimate("gpt-4", "Hi") == stopdividingbyfour.Estimator().count_estimate("gpt-4", "Hi")
    assert estimator.estimate_messages(user_message("mine")).total == expected + 200
    with pytest.raises(ValueError, match="^invalid registry: "):
        stopdividingbyfour.Registry.from_json("<html>")


class FakeResponse:
    def __init__(self, content: bytes, error: Exception | None = None):
        self.content = content
        self.error = error

    def raise_for_status(self):
        if self.error is not None:
            raise self.error


class FakeClient:
    def __init__(self, response):
        self.response = response
        self.urls: list[str] = []

    def get(self, url):
        self.urls.append(url)
        if isinstance(self.response, BaseException):
            raise self.response
        return self.response


def test_fetch_with_http_client():
    Registry, Estimator = stopdividingbyfour.Registry, stopdividingbyfour.Estimator
    file = REPO_ROOT / "crates/stopdividingbyfour-providers/tests/registry.json"
    client = FakeClient(FakeResponse(file.read_bytes()))
    url = "https://models.internal/v1/"
    assert Registry.fetch(url=url, http_client=client).version == 7
    assert Estimator.fetch(url=url, http_client=client).registry_version == 7
    assert client.urls == [url + "latest.json"] * 2

    for failure in [OSError("no route"), FakeResponse(b"", OSError("no route"))]:
        failing = FakeClient(failure)
        with pytest.raises(RuntimeError, match="no route") as raised:
            Registry.fetch(http_client=failing)
        assert isinstance(raised.value.__cause__, OSError)
        assert "no route" in (Estimator.fetch(http_client=failing).registry_error or "")

    # Neither a mistake nor an interrupt falls back.
    with pytest.raises(TypeError, match="from_json"):
        Estimator.fetch(http_client=FakeClient(object()))
    with pytest.raises(KeyboardInterrupt):
        Estimator.fetch(http_client=FakeClient(KeyboardInterrupt()))


def test_fetch_variables(registry_url, monkeypatch):
    Registry, Estimator = stopdividingbyfour.Registry, stopdividingbyfour.Estimator
    monkeypatch.setenv("STOPDIVIDINGBYFOUR_REGISTRY_URL", registry_url + "/v1")
    monkeypatch.delenv("STOPDIVIDINGBYFOUR_OFFLINE", raising=False)
    assert Registry.fetch().version == 7
    for value in ("", "0"):
        monkeypatch.setenv("STOPDIVIDINGBYFOUR_OFFLINE", value)
        assert Registry.fetch().version == 7
    with pytest.raises(RuntimeError, match="500"):
        Registry.fetch(url=registry_url + "/error")

    client = FakeClient(FakeResponse(b""))
    for value in ("false", "1"):
        monkeypatch.setenv("STOPDIVIDINGBYFOUR_OFFLINE", value)
        with pytest.raises(RuntimeError, match="STOPDIVIDINGBYFOUR_OFFLINE is set"):
            Registry.fetch(http_client=client)
    assert "STOPDIVIDINGBYFOUR_OFFLINE is set" in (Estimator.fetch(http_client=client).registry_error or "")
    assert client.urls == []


@pytest.mark.parametrize("name", stopdividingbyfour.tokenizers())
def test_golden_parity(name):
    import tomllib

    texts_path = REPO_ROOT / "crates/stopdividingbyfour-runtime/tests/golden.toml"
    golden_path = REPO_ROOT / "crates/stopdividingbyfour-registry/tokenizers" / name / "generated/golden.toml"
    if not golden_path.is_file():
        pytest.skip(f"{name} has no golden estimates")
    texts = tomllib.loads(texts_path.read_text(encoding="utf-8"))["texts"]
    expected = tomllib.loads(golden_path.read_text(encoding="utf-8"))["estimates"]
    tokenizer = stopdividingbyfour.TextTokenizer(name)
    assert [tokenizer.count_estimate(text) for text in texts] == expected


def test_static_video() -> None:
    model = stopdividingbyfour.Model.from_id("gemini-3.5-flash")
    counter = stopdividingbyfour.VideoCounter.from_model(model.id)
    assert counter == model.video
    assert counter.name in stopdividingbyfour.video_specs()
    assert stopdividingbyfour.VideoCounter.from_name(counter.name).count(1000) == 100
    assert model.count_video(2000, "high", fps=0.5, include_audio=False) == 285
    assert counter.count(1500, "medium") == 188
    assert stopdividingbyfour.Model("gpt-4o").video is None
    with pytest.raises(ValueError, match="video"):
        stopdividingbyfour.Model("gpt-4o").count_video(1000)
    with pytest.raises(ValueError, match="resolution"):
        counter.count(1000, "ultra_high")
    with pytest.raises(ValueError, match="fps"):
        model.count_video(1000, fps=0)
    with pytest.raises(OverflowError):
        counter.count(-1)


def test_video_frame_metadata() -> None:
    assert stopdividingbyfour.VideoCounter.from_model("amazon.nova-pro-v1:0").count(1_200_000) == 276480
    mimo = stopdividingbyfour.Model.from_id("mimo-v2.6-pro")
    assert mimo.count_video(60_000, width=1920, height=1080) == 17240
    qwen = stopdividingbyfour.VideoCounter.from_model("qwen3-vl-plus")
    assert qwen.count(10_600, width=1280, height=720, source_frames=318) == 6536
    read = stopdividingbyfour.VideoCounter.from_model("gpt-6.3-astra")
    assert read.count(2000, width=768, height=432, sampled_frames=4) == 1656
    with pytest.raises(ValueError, match="frame count"):
        read.count(0, include_audio=False, width=768, height=432)
    with pytest.raises(ValueError, match="frames"):
        qwen.count(10_600, width=1280, height=720)
    with pytest.raises(ValueError, match="width"):
        mimo.count_video(60_000, height=720)
