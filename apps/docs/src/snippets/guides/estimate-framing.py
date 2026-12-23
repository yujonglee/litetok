from stopdividingbyfour import estimate_responses

text = "Hello, world 7"
estimate = estimate_responses({
    "model": "gpt-6.3-astra",
    "input": [
        {"role": "user", "content": text},
        {"role": "assistant", "content": text},
        {"role": "user", "content": text},
    ],
})
print(estimate.text, estimate.overhead, estimate.total)
