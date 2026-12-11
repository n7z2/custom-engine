"""Draws the 128x128 tiling textures of the test apartment. Each covers 1 metre.

    python3 tools/blender/make_textures.py      (needs Pillow)
"""
import pathlib
import random

from PIL import Image, ImageDraw, ImageFilter

OUT = pathlib.Path(__file__).resolve().parents[2] / "assets/textures"
N = 128


def base(colour, noise, blotches=0):
    """Noisy colour with soft dirt, repeating without a seam."""
    rng = random.Random(str(colour))
    image = Image.new("RGB", (N, N), colour)
    if blotches:
        dirt = Image.new("L", (N * 3, N * 3), 0)
        draw = ImageDraw.Draw(dirt)
        for _ in range(10):
            x, y, r = rng.randrange(N), rng.randrange(N), rng.randrange(8, 26)
            for ox in range(0, 3 * N, N):
                for oy in range(0, 3 * N, N):
                    draw.ellipse([ox + x - r, oy + y - r, ox + x + r, oy + y + r], fill=blotches)
        dirt = dirt.filter(ImageFilter.GaussianBlur(9)).crop((N, N, 2 * N, 2 * N))
        image = Image.composite(Image.new("RGB", (N, N), tuple(c // 2 for c in colour)), image, dirt)
    pixels = image.load()
    for y in range(N):
        for x in range(N):
            d = rng.randint(-noise, noise)
            pixels[x, y] = tuple(max(0, min(255, c + d)) for c in pixels[x, y])
    return image, rng


def shade(colour, amount):
    return tuple(max(0, min(255, int(c * amount))) for c in colour)


def planks(colour, rows, streaks=60):
    image, rng = base(colour, 5)
    draw = ImageDraw.Draw(image)
    height = N // rows
    for row in range(rows):
        y = row * height
        tone = shade(colour, rng.uniform(0.78, 1.1))
        draw.rectangle([0, y, N, y + height - 1], fill=tone)
        for _ in range(streaks // rows):
            x, sy = rng.randrange(N), y + rng.randrange(height)
            draw.line([x, sy, x + rng.randrange(10, 50), sy], fill=shade(tone, rng.uniform(0.8, 1.12)))
        draw.line([0, y, N, y], fill=shade(colour, 0.4))
        joint = rng.randrange(N)
        draw.line([joint, y, joint, y + height], fill=shade(colour, 0.4))
    return image


def tiles(colour, count, grout):
    image, rng = base(colour, 4, 60)
    draw = ImageDraw.Draw(image)
    size = N // count
    for row in range(count):
        for column in range(count):
            x, y = column * size, row * size
            draw.line([x + 2, y + 2, x + size - 2, y + 2], fill=shade(colour, 1.15))
            draw.line([x + 2, y + 2, x + 2, y + size - 2], fill=shade(colour, 1.1))
            draw.rectangle([x, y, x + size - 1, y + 1], fill=grout)
            draw.rectangle([x, y, x + 1, y + size - 1], fill=grout)
    return image


def wallpaper(colour, stripe):
    image, _ = base(colour, 3, 70)
    draw = ImageDraw.Draw(image, "RGBA")
    for x in range(0, N, 32):
        draw.rectangle([x, 0, x + 11, N], fill=(*stripe, 90))
        for y in range(8, N, 32):
            draw.polygon([(x + 21, y), (x + 25, y + 6), (x + 21, y + 12), (x + 17, y + 6)], fill=(*stripe, 120))
    return image


def fabric(colour):
    image, _ = base(colour, 7, 40)
    pixels = image.load()
    for y in range(N):
        for x in range(N):
            if (x + y) % 4 == 0 or (x - y) % 4 == 0:
                pixels[x, y] = shade(pixels[x, y], 0.84)
    return image


OUT.mkdir(parents=True, exist_ok=True)
for name, image in {
    "floor_wood": planks((122, 84, 52), 8, 160),
    "wood_dark": planks((86, 56, 36), 4, 120),
    "tile_kitchen": tiles((176, 172, 156), 4, (92, 88, 80)),
    "tile_wall": tiles((196, 200, 192), 8, (120, 122, 116)),
    "wallpaper_green": wallpaper((140, 146, 118), (96, 108, 84)),
    "wallpaper_red": wallpaper((146, 108, 100), (106, 66, 66)),
    "concrete": base((118, 116, 112), 8, 130)[0],
    "plaster": base((186, 180, 166), 4, 60)[0],
    "carpet": base((78, 66, 88), 16, 50)[0],
    "fabric_sofa": fabric((104, 74, 62)),
    "fabric_bed": fabric((122, 128, 150)),
    "metal": base((150, 152, 154), 5, 40)[0],
}.items():
    image.quantize(64).convert("RGB").save(OUT / f"{name}.png")
