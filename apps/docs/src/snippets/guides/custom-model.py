from stopdividingbyfour import Estimator

estimator = Estimator.fetch(
    models=[{"id": "my-chat", "base": "claude-sonnet-5-5", "framing": {"reply": 7}}]
)
estimate = estimator.estimate_messages({
    "model": "my-chat",
    "messages": [{"role": "user", "content": "Hello, world!"}],
})
print(estimate.total)
