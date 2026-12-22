from stopdividingbyfour import TextTokenizer

by_name = TextTokenizer("o200k_base")
by_model = TextTokenizer.from_model("gpt-4o")

print(by_name.count_estimate("Hello, world!"))
print(by_model.name)
