"""Fast token count estimates and multimodal token counting.

    >>> import stopdividingbyfour
    >>> tokenizer = stopdividingbyfour.TextTokenizer("o200k_base")
    >>> tokenizer.count_estimate("Hello, world!")
    >>> model = stopdividingbyfour.Model("gpt-4o")
    >>> model.count_image(1024, 1024, "high")
"""

from typing import Literal, TypedDict

from stopdividingbyfour._stopdividingbyfour import (
    AudioCounter,
    Estimator,
    ImageCounter,
    ImageDimensions,
    Model,
    PrefixEstimate,
    Registry,
    RequestEstimate,
    TextTokenizer,
    TokenBreakdown,
    audio_specs,
    estimate_chat_completions,
    estimate_messages,
    estimate_responses,
    estimate_single_user,
    image_dimensions,
    image_specs,
    request_models,
    tokenizers,
)

ImageDetail = Literal["auto", "low", "high"]
ImageFormat = Literal["png", "jpeg", "webp", "gif"]


class ToolFraming(TypedDict, total=False):
    """Fixed tokens a model adds for tools, without the texts of the tools and calls."""

    present: int
    present_serial: int
    choice_any: int
    choice_tool: int
    single_call: int
    parallel_turn: int
    parallel_call: int
    per_input: int


class Framing(TypedDict, total=False):
    """Fixed tokens a model adds around a request. A missing value is the base model's."""

    per_message: int
    per_name: int
    reply: int
    system: int
    tools: ToolFraming


class _CustomModelId(TypedDict):
    id: str


class CustomModel(_CustomModelId, total=False):
    """A model that is not built in, or a correction to one that is.

    `base` is the model in `request_models()` that supplies the text and image counts, and any
    framing value left out. It may be left out when `id` is itself in `request_models()`.
    """

    base: str
    framing: Framing


__all__ = [
    "AudioCounter",
    "CustomModel",
    "Estimator",
    "Framing",
    "ImageCounter",
    "ImageDetail",
    "ImageDimensions",
    "ImageFormat",
    "Model",
    "PrefixEstimate",
    "Registry",
    "RequestEstimate",
    "TextTokenizer",
    "TokenBreakdown",
    "ToolFraming",
    "audio_specs",
    "estimate_chat_completions",
    "estimate_messages",
    "estimate_responses",
    "estimate_single_user",
    "image_dimensions",
    "image_specs",
    "request_models",
    "tokenizers",
]
