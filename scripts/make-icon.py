#!/usr/bin/env python3
"""Generate the Aurea Studio desktop icon set from the Aurea logo."""

from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "packaging" / "icon-source.png"
SIZE = 1024
BACKGROUND = (29, 25, 21, 255)
BORDER = (138, 106, 0, 255)

source = Image.open(SOURCE).convert("RGBA")
# The source includes a faint decorative ring; keep only the solid artwork.
alpha = source.getchannel("A").point(lambda value: 255 if value >= 160 else 0)
bbox = alpha.getbbox()
if bbox is None:
    raise SystemExit("icon-source.png has no visible artwork")
art = source.crop(bbox)

canvas = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
draw = ImageDraw.Draw(canvas)
radius = round(SIZE * 0.22)
draw.rounded_rectangle((0, 0, SIZE - 1, SIZE - 1), radius=radius, fill=BACKGROUND)
draw.rounded_rectangle(
    (0, 0, SIZE - 1, SIZE - 1), radius=radius, outline=BORDER, width=6
)

art_width = round(SIZE * 0.78)
art_height = round(art.height * art_width / art.width)
art = art.resize((art_width, art_height), Image.LANCZOS)
canvas.alpha_composite(art, ((SIZE - art_width) // 2, (SIZE - art_height) // 2))

packaging = ROOT / "packaging"
canvas.save(packaging / "aurea-studio.png")
for size in (512, 256):
    canvas.resize((size, size), Image.LANCZOS).save(
        packaging / f"aurea-studio-{size}.png"
    )
canvas.save(
    packaging / "aurea-studio.ico",
    sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
)
icon_rgba = ROOT / "crates" / "aurea-ui" / "assets" / "icon-256.rgba"
icon_rgba.parent.mkdir(parents=True, exist_ok=True)
canvas.resize((256, 256), Image.LANCZOS).tobytes()
icon_rgba.write_bytes(canvas.resize((256, 256), Image.LANCZOS).tobytes())
print("wrote packaging/aurea-studio.png, .ico, 512/256 png and icon-256.rgba")
