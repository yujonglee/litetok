from base64 import b64decode

from stopdividingbyfour import Model, image_dimensions

png = b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="
)

dimensions = image_dimensions(png)
print(dimensions.width, dimensions.height, dimensions.format)
print(Model("gpt-4o").count_image_bytes(png))
