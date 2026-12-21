"""Fast token count estimates selected by tokenizer name.

    >>> import stopdividingbyfour
    >>> tokenizer = stopdividingbyfour.Tokenizer("o200k_base")
    >>> tokenizer.count_estimate("Hello, world!")

Mapping a model name such as "gpt-4o" to its tokenizer is left to the caller.
"""

from stopdividingbyfour._stopdividingbyfour import PrefixEstimate, Tokenizer, estimate_single_user, request_models, tokenizers

__all__ = ["PrefixEstimate", "Tokenizer", "estimate_single_user", "request_models", "tokenizers"]
