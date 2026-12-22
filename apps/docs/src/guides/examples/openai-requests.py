from stopdividingbyfour import estimate_chat_completions, estimate_responses

chat = estimate_chat_completions(
    {
        "model": "gpt-4o",
        "messages": [{"role": "user", "content": "What is a token?"}],
    }
)
response = estimate_responses({"model": "gpt-4o", "input": "What is a token?"})

print(chat.total, response.total)
