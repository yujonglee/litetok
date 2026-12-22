from stopdividingbyfour import AudioCounter, ImageCounter

image = ImageCounter.from_model("gpt-4o")
print(image.count(1024, 768))
print(image.count(1024, 768, detail="low"))

audio = AudioCounter("openai-audio-10tps")
print(audio.count(30_000))
