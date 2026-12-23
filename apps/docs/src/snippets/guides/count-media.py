from stopdividingbyfour import Model

print(Model("gpt-5.1").count_image(1920, 1080, "high"))  # 910

gemini = Model("gemini-3.8-flash")
print(gemini.count_audio(60_000))  # 1500
print(gemini.count_video(60_000))  # 6000
print(gemini.count_video(60_000, fps=2, include_audio=False))  # 9000
