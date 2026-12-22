from stopdividingbyfour import TextTokenizer

conversation = TextTokenizer("o200k_base").prefix()
conversation.append("You are a helpful assistant.\n")
conversation.append("What is a token?\n")

draft = conversation.fork()
draft.append("A token is a piece of text.\n")

print(conversation.estimate(), draft.estimate())
