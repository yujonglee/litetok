"""Fast token count estimates and multimodal token counting.

    >>> import stopdividingbyfour
    >>> tokenizer = stopdividingbyfour.TextTokenizer("o200k_base")
    >>> tokenizer.count_estimate("Hello, world!")
    >>> model = stopdividingbyfour.Model("gpt-4o")
    >>> model.count_image(1024, 1024, "high")
"""

from typing import Literal

from stopdividingbyfour._stopdividingbyfour import (
    AudioCounter,
    ImageCounter,
    ImageDimensions,
    Model,
    PrefixEstimate,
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

__all__ = [
    "AudioCounter",
    "ImageCounter",
    "ImageDetail",
    "ImageDimensions",
    "ImageFormat",
    "Model",
    "PrefixEstimate",
    "RequestEstimate",
    "TextTokenizer",
    "TokenBreakdown",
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
