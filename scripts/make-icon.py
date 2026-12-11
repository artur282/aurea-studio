from PIL import Image, ImageDraw

size = 256
image = Image.new("RGBA", (size, size), (0, 0, 0, 0))
draw = ImageDraw.Draw(image)
draw.rounded_rectangle((0, 0, size - 1, size - 1), radius=56, fill=(17, 24, 39, 255))
draw.polygon(
    [(56, 66), (84, 60), (120, 72), (120, 190), (84, 178), (56, 186)],
    fill=(249, 250, 251, 255),
)
draw.polygon(
    [(136, 70), (172, 58), (200, 64), (200, 186), (172, 178), (136, 190)],
    fill=(229, 231, 235, 255),
)
draw.rectangle((124, 66, 132, 190), fill=(156, 163, 175, 255))
for x, top, bottom in [
    (92, 108, 148),
    (112, 96, 160),
    (152, 104, 152),
    (172, 116, 140),
]:
    draw.rounded_rectangle(
        (x - 5, top, x + 5, bottom), radius=5, fill=(245, 158, 11, 255)
    )
image.save("packaging/aurea-studio.png")
print("wrote packaging/aurea-studio.png")
