"""Fast token count estimates and multimodal token counting.

    >>> import stopdividingbyfour
    >>> tokenizer = stopdividingbyfour.TextTokenizer("o200k_base")
    >>> tokenizer.count_estimate("Hello, world!")
    >>> model = stopdividingbyfour.Model("gpt-4o")
    >>> model.count_image(1024, 1024, "high")
"""

from typing import TYPE_CHECKING, Literal, TypedDict

from stopdividingbyfour._stopdividingbyfour import (
    AudioCounter,
    Estimator,
    ImageCounter,
    ImageDimensions,
    Model,
    PrefixEstimate,
    Registry,
    RequestEstimate,
    TextEstimate,
    TextTokenizer,
    TokenBreakdown,
    VideoCounter,
    audio_specs,
    estimate_chat_completions,
    estimate_messages,
    estimate_responses,
    estimate_text,
    image_dimensions,
    image_specs,
    request_models,
    tokenizers,
    video_specs,
)

if TYPE_CHECKING:
    from stopdividingbyfour._requests import (
        ChatCompletions as ChatCompletions,
        Messages as Messages,
        Responses as Responses,
    )

VideoResolution = Literal["default", "low", "medium", "high"]
"""Frame resolution for static video. "default" uses the model's standard token budget per frame."""

ImageDetail = Literal["auto", "low", "high"]
"""How closely a model looks at an image. "auto" is the default of the model, which can cost more than "high"."""

ImageFormat = Literal["png", "jpeg", "webp", "gif"]
"""An image format whose header can be read."""


class ToolFraming(TypedDict, total=False):
    """Fixed tokens a model adds for tools, without the texts of the tools and calls."""

    present: int
    """Added once when the request has any tool."""
    present_serial: int
    """Added in place of `present` when `tool_choice` is `auto` without parallel calls."""
    choice_any: int
    """Added when the model must call some tool."""
    choice_tool: int
    """Added when the model must call one named tool."""
    single_call: int
    """Added for every message with exactly one tool call."""
    parallel_turn: int
    """Added for every message with several tool calls."""
    parallel_call: int
    """Added for every tool call in a message with several."""
    per_input: int
    """Added for every top-level input of a tool call."""


class Framing(TypedDict, total=False):
    """Fixed tokens a model adds around a request. A missing value is the base model's.

    Each is an integer from 0 to 65535.
    """

    per_message: int
    """Added for every message."""
    per_name: int
    """Added for every message that has a name."""
    reply: int
    """Added once, for the start of the reply."""
    system: int
    """Added when the request has a system prompt outside its messages."""
    tools: ToolFraming
    """Added around tools and tool calls."""


class _CustomModelId(TypedDict):
    id: str
    """The `model` of the request bodies."""


class CustomModel(_CustomModelId, total=False):
    """A model that is not built in, or a correction to one that is.

    `base` is the model in `request_models()` that supplies the text and image counts, and any
    framing value left out. It may be left out when `id` is itself in `request_models()`.
    """

    base: str
    """The model in `request_models()` that supplies the text and image counts."""
    framing: Framing
    """The fixed tokens that differ from the base model."""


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
    "TextEstimate",
    "TextTokenizer",
    "TokenBreakdown",
    "ToolFraming",
    "VideoCounter",
    "VideoResolution",
    "audio_specs",
    "estimate_chat_completions",
    "estimate_messages",
    "estimate_responses",
    "estimate_text",
    "image_dimensions",
    "image_specs",
    "request_models",
    "tokenizers",
    "video_specs",
]
