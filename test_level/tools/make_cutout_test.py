"""Makes the level CutoutTest: a lamp shining through a cut-out fence (a glTF
material with Alpha Clip, glTF `MASK`) onto a wall, beside the same fence with
Blocks light switched off, to check per-pixel shadows of cut-outs and of an
object that casts none. In the Apartment, the plant's leaves are cut-outs.

    python test_level/tools/make_cutout_test.py

Writes `assets/cutout_test/` and `assets/levels/CutoutTest.level.ron` (not kept
in git; everything is drawn here, no Blender needed). Open the level in the
editor, per pixel (View Mode > Lighting Method), or:

    cargo run -p test_level --bin apartment-editor -- --level test_level/assets/levels/CutoutTest.level.ron
        --lighting per-pixel --camera 0,1.4,4.2,0,-8 --screenshot screenshots/cutout.png
"""
import base64
import json
import pathlib
import struct
import zlib

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT / "assets/cutout_test"
LEVEL = ROOT / "assets/levels/CutoutTest.level.ron"
SIZE = 32  # texels a side


def png(pixels):
    """`pixels`: SIZE rows of SIZE (r, g, b, a) bytes, top row first."""
    raw = b"".join(b"\0" + bytes(c for px in row for c in px) for row in pixels)

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    header = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")


def fence_texture():
    """Wooden slats with gaps between them and round holes: alpha 0 in the gaps."""
    rows = []
    for y in range(SIZE):
        row = []
        for x in range(SIZE):
            slat = (x % 8) < 5
            rail = 6 <= y < 9 or 23 <= y < 26
            hole = (x - 24) ** 2 + (y - 15) ** 2 < 9
            solid = (slat or rail) and not hole
            shade = 150 + (x * 7 + y * 3) % 40
            row.append((shade, int(shade * 0.75), int(shade * 0.5), 255 if solid else 0))
        rows.append(row)
    return png(rows)


def fence_gltf(texture):
    """A 1.6 m square standing on the ground, facing +Z, seen from both sides."""
    half = 0.8
    positions = [(-half, 0.0, 0.0), (half, 0.0, 0.0), (half, 2 * half, 0.0), (-half, 2 * half, 0.0)]
    normals = [(0.0, 0.0, 1.0)] * 4
    uvs = [(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)]
    indices = [0, 1, 2, 0, 2, 3]
    data = (
        b"".join(struct.pack("<3f", *p) for p in positions)
        + b"".join(struct.pack("<3f", *n) for n in normals)
        + b"".join(struct.pack("<2f", *t) for t in uvs)
        + b"".join(struct.pack("<H", i) for i in indices)
    )
    views = [(0, 48), (48, 48), (96, 32), (128, 12)]
    return {
        "asset": {"version": "2.0", "generator": "make_cutout_test.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": "Fence"}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
        "materials": [{
            "name": "Fence",
            "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0.0, "roughnessFactor": 1.0},
            "alphaMode": "MASK",
            "alphaCutoff": 0.5,
            "doubleSided": True,
        }],
        "textures": [{"source": 0, "sampler": 0}],
        "samplers": [{"magFilter": 9728, "minFilter": 9984}],
        "images": [{"uri": "data:image/png;base64," + base64.b64encode(texture).decode()}],
        "buffers": [{"byteLength": len(data), "uri": "data:application/octet-stream;base64," + base64.b64encode(data).decode()}],
        "bufferViews": [{"buffer": 0, "byteOffset": o, "byteLength": n} for o, n in views],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3", "min": [-half, 0.0, 0.0], "max": [half, 2 * half, 0.0]},
            {"bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC2"},
            {"bufferView": 3, "componentType": 5123, "count": 6, "type": "SCALAR"},
        ],
    }


def shape(name, size, at, color):
    return f"""        (
            name: "{name}",
            transform: (translation: {at}, rotation: (0.0, 0.0, 0.0, 1.0), scale: (1.0, 1.0, 1.0)),
            kind: Primitive(shape: Cuboid(size: {size}), color: {color}, texture: None),
            static_geometry: true,
        ),
"""


def fence(name, x, casts):
    setting = "" if casts else "\n            casts_shadow: Some(false),"
    return f"""        (
            name: "{name}",
            transform: (translation: ({x}, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0), scale: (1.0, 1.0, 1.0)),
            kind: Model(path: "cutout_test/fence.gltf"),
            static_geometry: true,{setting}
        ),
"""


def lamp(name, at):
    return f"""        (
            name: "{name}",
            transform: (translation: {at}, rotation: (0.0, 0.0, 0.0, 1.0), scale: (1.0, 1.0, 1.0)),
            kind: PointLight(color: (1.0, 0.9, 0.75), intensity: 2.5, range: 7.0, mode: Baked, length: 0.0, shadows: true),
        ),
"""


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "fence.gltf").write_text(json.dumps(fence_gltf(fence_texture())))
    objects = (
        shape("Floor", (8.0, 0.1, 6.0), (0.0, -0.05, 0.0), (0.8, 0.8, 0.8, 1.0))
        + shape("Wall", (8.0, 3.0, 0.1), (0.0, 1.5, -1.5), (0.85, 0.85, 0.85, 1.0))
        + fence("Fence", -1.0, True)
        + fence("Fence Blocks No Light", 1.0, False)
        + lamp("Lamp Left", (-1.0, 1.0, 1.2))
        + lamp("Lamp Right", (1.0, 1.0, 1.2))
    )
    LEVEL.write_text(f"""(
    name: "CutoutTest",
    environment: (
        ambient_color: (0.6, 0.65, 0.8),
        ambient_intensity: 0.08,
        sun_direction: (0.25, -0.75, -1.0),
        sun_color: (1.0, 1.0, 1.0),
        sun_intensity: 0.0,
        fog_enabled: false,
        fog_color: (0.0, 0.0, 0.0),
        fog_start: 5.0,
        fog_end: 22.0,
        color_levels: 31.0,
        dither: true,
    ),
    objects: [
{objects}    ],
)
""")
    print(f"wrote {OUT / 'fence.gltf'} and {LEVEL}")


if __name__ == "__main__":
    main()
