from stopdividingbyfour import estimate_messages

body = {
    "model": "claude-sonnet-5-5",
    "max_tokens": 1024,
    "system": "Answer in one sentence.",
    "messages": [{"role": "user", "content": "What is a token?"}],
}

estimate = estimate_messages(body)
print(estimate.total, estimate.overhead, estimate.calibrated)
