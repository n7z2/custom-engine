"""Makes the level TextureTest: the apartment's living room and kitchen three
times, with textures of 5, 10 and 22 pixels per cm. Keys 1, 2 and 3 switch.

    python3 tools/blender/make_texture_test.py path/to/blender

Needs Pillow and numpy. The result is about 40 MB and not kept in git. Every
texture is drawn once at 22 px per cm and scaled down, so all three rooms show
the same picture.
"""
import math
import pathlib
import random
import re
import subprocess
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "assets/texture_test"
DENSITIES = (5, 10, 22)
SPACING = 30
N = 2200  # 1 metre at 22 px per cm
CM = N / 100


def noise(rng, cell, amount):
    """Smooth repeating noise with spots of `cell` pixels."""
    n = max(2, round(N / cell))
    small = rng.normal(0, 1, (n, n)).astype(np.float32)
    small = np.pad(small, 2, mode="wrap")
    size = round(N * (n + 4) / n)
    image = Image.fromarray(small).resize((size, size), Image.BICUBIC)
    edge = round(N * 2 / n)
    return np.asarray(image)[edge : edge + N, edge : edge + N] * amount


def surface(colour, layers, seed=1):
    rng = np.random.default_rng(seed)
    grey = sum(noise(rng, cell, amount) for cell, amount in layers)
    return Image.fromarray(np.clip(np.array(colour, np.float32) + grey[..., None], 0, 255).astype(np.uint8))


def shade(colour, amount):
    return tuple(max(0, min(255, int(c * amount))) for c in colour)


def box(draw, x0, y0, x1, y1, fill):
    draw.rectangle([x0 * CM, y0 * CM, x1 * CM - 1, y1 * CM - 1], fill=fill)


def planks(colour, rows):
    rng = random.Random(7)
    image = Image.new("RGB", (N, N), colour)
    draw = ImageDraw.Draw(image)
    height = 100 / rows
    for row in range(rows):
        top = row * height
        tone = shade(colour, rng.uniform(0.8, 1.1))
        box(draw, 0, top, 100, top + height, tone)
        for _ in range(int(260 * height / 12)):  # grain
            x, y = rng.uniform(-20, 100), top + rng.uniform(0, height)
            length, wave = rng.uniform(5, 45), rng.uniform(-0.3, 0.3)
            points = [((x + length * t / 8) * CM, (y + wave * math.sin(t * 0.8)) * CM) for t in range(9)]
            for shift in (0, N):  # wrap around
                moved = [(px + shift, py) for px, py in points]
                draw.line(moved, fill=shade(tone, rng.uniform(0.72, 1.14)), width=rng.choice((1, 2, 2, 4)))
        for _ in range(2):  # knots
            x, y = rng.uniform(6, 94), top + rng.uniform(0.3, 0.7) * height
            for r in (1.5, 1.1, 0.7, 0.35):
                draw.ellipse([(x - r * 1.6) * CM, (y - r) * CM, (x + r * 1.6) * CM, (y + r) * CM], outline=shade(tone, 0.6), width=3)
        box(draw, 0, top, 100, top + 0.35, shade(colour, 0.3))
        joint = rng.uniform(5, 95)
        box(draw, joint, top, joint + 0.35, top + height, shade(colour, 0.3))
        for nail in (joint - 1.2, joint + 1.5):
            for y in (top + 0.2 * height, top + 0.8 * height):
                draw.ellipse([(nail - 0.2) * CM, (y - 0.2) * CM, (nail + 0.2) * CM, (y + 0.2) * CM], fill=shade(colour, 0.35))
    return grain(image, 4)


def grain(image, amount, cell=2, seed=3):
    rng = np.random.default_rng(seed)
    data = np.asarray(image, np.float32) + noise(rng, cell, amount)[..., None]
    return Image.fromarray(np.clip(data, 0, 255).astype(np.uint8))


def tiles(colour, count, grout):
    rng = random.Random(5)
    image = surface(colour, [(300, 6), (40, 2)])
    draw = ImageDraw.Draw(image)
    size = 100 / count
    for row in range(count):
        for column in range(count):
            x, y = column * size, row * size
            box(draw, x + 0.5, y + 0.5, x + size - 0.3, y + 0.8, shade(colour, 1.16))
            box(draw, x + 0.5, y + 0.5, x + 0.8, y + size - 0.3, shade(colour, 1.1))
            if rng.random() < 0.3:  # crack
                px, py = x + rng.uniform(0.2, 0.8) * size, y + 0.6
                while py < y + size - 0.6:
                    nx, ny = px + rng.uniform(-0.6, 0.6), py + rng.uniform(0.3, 0.9)
                    draw.line([px * CM, py * CM, nx * CM, ny * CM], fill=shade(colour, 0.6), width=2)
                    px, py = nx, ny
            box(draw, x, y, x + size, y + 0.5, grout)
            box(draw, x, y, x + 0.5, y + size, grout)
    return grain(image, 4)


def wallpaper(colour, stripe):
    image = surface(colour, [(400, 5), (60, 2)])
    draw = ImageDraw.Draw(image, "RGBA")
    for i in range(4):
        x = i * 25
        box(draw, x, 0, x + 9, 100, (*stripe, 90))
        for line in (0.5, 8.2):
            box(draw, x + line, 0, x + line + 0.25, 100, (*stripe, 200))
        for j in range(4):
            cx, cy = x + 17, j * 25 + 12.5
            for turn in range(8):  # flower
                a = turn * math.pi / 4
                px, py, r = cx + 2 * math.cos(a), cy + 2 * math.sin(a), 1.15
                draw.ellipse([(px - r) * CM, (py - r) * CM, (px + r) * CM, (py + r) * CM], fill=(*stripe, 120), outline=(*stripe, 255), width=3)
            draw.ellipse([(cx - 0.7) * CM, (cy - 0.7) * CM, (cx + 0.7) * CM, (cy + 0.7) * CM], fill=(*shade(stripe, 0.7), 255))
            box(draw, cx - 0.1, cy + 3.2, cx + 0.1, cy + 7, (*stripe, 220))
    return grain(image, 4)


def fabric(colour, quilt):
    data = np.asarray(surface(colour, [(300, 6), (3, 5)]), np.float32)
    y, x = np.mgrid[0:N, 0:N]
    thread = N / 400  # 2.5 mm
    over = ((x // (N / 400)).astype(int) + (y // thread).astype(int)) % 2
    round_ = np.where(over == 0, np.sin(np.pi * (x % thread) / thread), np.sin(np.pi * (y % thread) / thread))
    data *= (0.72 + 0.36 * round_)[..., None]
    if quilt:
        period = N / 10
        seam = np.minimum(np.abs((x + y) % period - period / 2), np.abs((x - y) % period - period / 2))
        data *= (1 - 0.4 * np.exp(-((seam / (0.35 * CM)) ** 2)))[..., None]
    return Image.fromarray(np.clip(data, 0, 255).astype(np.uint8))


def metal(colour):
    rng = np.random.default_rng(9)
    brushed = np.repeat(rng.normal(0, 7, (N, 1)), N, axis=1)
    data = np.asarray(surface(colour, [(400, 4), (2, 3)]), np.float32) + brushed[..., None]
    return Image.fromarray(np.clip(data, 0, 255).astype(np.uint8))


def vhs_tape(density):
    """The front of a cassette (18.8 x 10.3 cm) above a 2.5 cm strip for its
    sides, at `density` pixels per cm. Drawn large and scaled down, so every
    density shows the same tape."""
    big = 60
    image = Image.new("RGB", (int(18.8 * big), int(12.8 * big)), (22, 22, 25))
    draw = ImageDraw.Draw(image)
    cm = lambda *v: [int(x * big) for x in v]
    text = lambda x, y, s, size, ink: draw.text(cm(x, y), s, ink, ImageFont.load_default(size * big))
    for i in range(48):
        y = 0.4 + i * 0.2
        draw.line(cm(0.3, y, 18.5, y), fill=(30, 30, 34), width=4)
    draw.rounded_rectangle(cm(0.15, 0.15, 18.65, 10.15), big // 4, outline=(52, 52, 58), width=8)
    for x in (3.0, 15.8):  # windows with the reels
        draw.rounded_rectangle(cm(x - 2.2, 2.6, x + 2.2, 7.6), big // 3, fill=(48, 40, 36), outline=(70, 70, 76), width=8)
        draw.ellipse(cm(x - 1.9, 3.2, x + 1.9, 7.0), fill=(30, 22, 20))
        draw.ellipse(cm(x - 1.2, 3.9, x + 1.2, 6.3), fill=(206, 204, 196))
        draw.ellipse(cm(x - 0.75, 4.35, x + 0.75, 5.85), fill=(26, 26, 28))
        for i in range(6):
            a = math.radians(i * 60 + 15)
            draw.line(cm(x + 0.75 * math.cos(a), 5.1 + 0.75 * math.sin(a), x + 0.4 * math.cos(a), 5.1 + 0.4 * math.sin(a)), fill=(206, 204, 196), width=14)
    draw.rectangle(cm(5.6, 1.2, 13.2, 8.8), fill=(214, 205, 180))
    draw.rectangle(cm(5.6, 1.2, 13.2, 2.4), fill=(168, 44, 40))
    text(5.8, 1.35, "VHS  E-180", 0.8, (240, 232, 214))
    for y in (4.2, 5.5, 6.8):
        draw.line(cm(5.9, y, 12.9, y), fill=(150, 160, 178), width=4)
    ink = (28, 34, 84)
    text(6.0, 3.0, "CAM 03", 1.2, ink)
    text(6.0, 4.55, "14 NOV 98  02:47", 0.8, ink)
    text(6.0, 5.8, "DO NOT WATCH", 0.85, (150, 26, 26))
    text(6.0, 7.1, "Property of Alder St. Security", 0.42, (70, 66, 58))
    text(6.0, 7.8, f"texture: {density} px per cm", 0.55, (70, 66, 58))
    size = (round(18.8 * density), round(12.8 * density))
    return image.resize(size, Image.LANCZOS)


TEXTURES = {
    "floor_wood": lambda: planks((122, 84, 52), 8),
    "wood_dark": lambda: planks((86, 56, 36), 4),
    "tile_kitchen": lambda: tiles((176, 172, 156), 4, (92, 88, 80)),
    "tile_wall": lambda: tiles((196, 200, 192), 8, (120, 122, 116)),
    "wallpaper_green": lambda: wallpaper((140, 146, 118), (96, 108, 84)),
    "wallpaper_red": lambda: wallpaper((146, 108, 100), (106, 66, 66)),
    "concrete": lambda: surface((118, 116, 112), [(500, 8), (80, 5), (12, 5), (3, 6)]),
    "plaster": lambda: surface((186, 180, 166), [(500, 5), (30, 4), (6, 5)]),
    "fabric_sofa": lambda: fabric((104, 74, 62), False),
    "fabric_bed": lambda: fabric((122, 128, 150), True),
    "metal": lambda: metal((150, 152, 154)),
}


def make_level():
    """Copies the objects left of the apartment's middle wall."""
    text = (ROOT / "assets/levels/Apartment.level.ron").read_text()
    head, rest = text.split("    objects: [\n")
    objects = re.findall(r"^        \(\n.*?^        \),\n", rest, re.S | re.M)
    position = re.compile(r"translation: \((\S+), (\S+), (\S+)\)")
    copies, player = [], None
    tape = objects[0]  # any object, as a template
    tape = re.sub(r"kind: .*?^            \),\n", 'kind: Model(\n                path: "models/vhs_tape.glb",\n            ),\n', tape, flags=re.S | re.M)
    tape = re.sub(r'name: ".*?"', 'name: "Tape"', tape)
    tape = position.sub("translation: (-2.5, 1.06, -1.42)", tape)
    tape = re.sub(r"rotation: .*", "rotation: (-0.34202014, 0.0, 0.0, 0.9396926),", tape)
    tape = tape.replace("static_geometry: true", "static_geometry: false")
    lamp = re.sub(r"kind: .*?^            \),\n", "kind: PointLight(\n                color: (1.0, 0.9, 0.75),\n                intensity: 2.2,\n                range: 2.6,\n                mode: Baked,\n            ),\n", tape, flags=re.S | re.M)
    lamp = position.sub("translation: (-2.5, 2.1, -0.7)", lamp).replace('"Tape"', '"Bar Light"')
    for i, density in enumerate(DENSITIES):
        for source in objects + [tape, lamp]:
            x, y, z = map(float, position.search(source).groups())
            if x > 1.05 or (i > 0 and 'kind: Player' in source):
                continue
            copy = position.sub(f"translation: ({x + i * SPACING}, {y}, {z})", source)
            copy = re.sub(r'name: "(.*?)"', rf'name: "{density} px: \1"', copy, count=1)
            copy = re.sub(r'"textures/(\w+)\.png"', rf'"texture_test/{density}/\1.png"', copy)
            copy = re.sub(r'"models/(\w+)\.glb"', rf'"texture_test/{density}/\1.gltf"', copy)
            if 'class: "Door"' in copy:
                copy = copy.replace("fields: {", 'fields: {\n                    "locked": true,')
            copies.append(copy)
    fields = f'class: "RoomSwitch",\n                fields: {{"spacing": {SPACING}.0}},\n            )),'
    switch = re.sub(r"kind: .*?^            \),\n", "kind: Empty,\n", tape, flags=re.S | re.M)
    switch = switch.replace('"Tape"', '"Keys 1 2 3"').replace("actor: None,", f"actor: Some((\n                {fields}")
    text = head.replace('"Apartment"', '"TextureTest"') + "    objects: [\n" + "".join(copies + [switch]) + "    ],\n)"
    (ROOT / "assets/levels/TextureTest.level.ron").write_text(text)


def main():
    for density in DENSITIES:
        (OUT / str(density)).mkdir(parents=True, exist_ok=True)
        vhs_tape(density).save(OUT / str(density) / "vhs_tape.png")
    for name, draw in TEXTURES.items():
        master = draw()
        for density in DENSITIES:
            size = density * 100
            image = master if size == N else master.resize((size, size), Image.LANCZOS)
            image.quantize(256).save(OUT / str(density) / f"{name}.png")
        print(name)
    blender = sys.argv[1]
    script = pathlib.Path(__file__).with_name("make_furniture.py")

    def native(path):  # Windows Blender started from WSL
        if blender.endswith(".exe") and sys.platform == "linux":
            return subprocess.check_output(["wslpath", "-w", path], text=True).strip()
        return str(path)

    for density in DENSITIES:
        subprocess.run(
            [blender, "--background", "--python", native(script), "--", native(OUT / str(density))],
            check=True,
            stdout=subprocess.DEVNULL,
        )
    make_level()


if __name__ == "__main__":
    main()
