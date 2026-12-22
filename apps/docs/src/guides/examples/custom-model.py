from stopdividingbyfour import CustomModel, Estimator

model: CustomModel = {
    "id": "claude-next",
    "base": "claude-sonnet-5-5",
    "framing": {"reply": 7, "tools": {"present": 310}},
}

estimator = Estimator(models=[model])
estimate = estimator.estimate_messages(
    {
        "model": "claude-next",
        "messages": [{"role": "user", "content": "What is a token?"}],
    }
)
print(estimate.total)
