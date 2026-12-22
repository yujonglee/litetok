from stopdividingbyfour import TextTokenizer

tokenizer = TextTokenizer("o200k_base")


def newest_that_fit(messages: list[str], limit: int) -> list[str]:
    kept: list[str] = []
    used = 0
    for message in reversed(messages):
        used += tokenizer.count_estimate(message)
        if used > limit:
            break
        kept.insert(0, message)
    return kept


print(newest_that_fit(["A long introduction.", "Hello!", "Hi there."], 8))
