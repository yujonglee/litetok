from stopdividingbyfour import estimate_text

result = estimate_text("gpt-4o", "Hello, world!")
print(result.count, result.estimator, result.fallback)
