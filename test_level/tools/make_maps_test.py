"""Makes the level MapsTest: two wall panels and a box with normal, roughness
and metal maps, to check how per-pixel lighting reads a model's maps. Also an
example of setting up maps in Blender for the engine.

    blender --background --python test_level/tools/make_maps_test.py

Writes `assets/maps_test/` and `assets/levels/MapsTest.level.ron` (not kept in
git; everything is drawn here, nothing downloaded). Open the level in the editor
and switch View Mode > Lighting Method to compare per vertex and per pixel.

How the maps are set up, as an artist would:
* Base colour: an image into the Principled BSDF's Base Color.
* Roughness, Metallic: greyscale images (Color Space: Non-Color) into Roughness
  and Metallic. The exporter puts them together into one glTF
  metallicRoughness image and writes the factors as 1, so the engine
  multiplies (glTF's rule).
* Normal: an image (Non-Color) into a Normal Map node (Tangent Space) into
  Normal. Tangents aren't exported: the engine makes them.
"""
import math
import pathlib

import bpy
import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT / "assets/maps_test"
LEVEL = ROOT / "assets/levels/MapsTest.level.ron"
SIZE = 64  # texels a side, as the Apartment's

bpy.ops.wm.read_factory_settings(use_empty=True)
OUT.mkdir(parents=True, exist_ok=True)


def image(name, rgb, data):
    """`rgb` is SIZE x SIZE x 3, rows from the bottom; saved as a PNG."""
    img = bpy.data.images.new(name, SIZE, SIZE, alpha=False)
    if data:
        img.colorspace_settings.name = "Non-Color"
    pixels = np.ones((SIZE, SIZE, 4), dtype=np.float32)
    pixels[..., :3] = np.clip(rgb, 0.0, 1.0)
    img.pixels.foreach_set(pixels.ravel())
    img.filepath_raw = str(OUT / f"{name}.png")
    img.file_format = "PNG"
    img.save()
    return img


def normals(height, strength):
    """A tangent-space normal map (OpenGL / glTF: green is up) from heights."""
    dv, du = np.gradient(height)
    n = np.dstack((-du * strength, -dv * strength, np.ones_like(height)))
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    return n * 0.5 + 0.5


def grey(values):
    return np.dstack([values] * 3)


def material(name, base, rough, metal, normal):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    shader = nodes["Principled BSDF"]

    def plug(img, into):
        node = nodes.new("ShaderNodeTexImage")
        node.image = img
        node.interpolation = "Closest"
        links.new(node.outputs["Color"], into)
        return node

    plug(base, shader.inputs["Base Color"])
    plug(rough, shader.inputs["Roughness"])
    if metal is not None:
        plug(metal, shader.inputs["Metallic"])
    else:
        shader.inputs["Metallic"].default_value = 0.0
    normal_map = nodes.new("ShaderNodeNormalMap")
    plug(normal, normal_map.inputs["Color"])
    links.new(normal_map.outputs["Normal"], shader.inputs["Normal"])
    return mat


v, u = np.mgrid[0:SIZE, 0:SIZE] / SIZE

# Bricks: 4 rows of 2, every other row moved half a brick; mortar 2 texels.
row = np.floor(v * 4)
along = (u * 2 + row * 0.5) % 1.0
across = (v * 4) % 1.0
mortar = (along < 2 / SIZE * 2) | (across < 2 / SIZE * 4)
height = np.where(mortar, 0.0, 1.0)
speckle = np.random.default_rng(7).random((SIZE, SIZE)) * 0.12
brick_base = np.where(mortar[..., None], [0.55, 0.53, 0.5], [0.55, 0.22, 0.15]) - speckle[..., None]
bricks = material(
    "Bricks",
    image("bricks_base", brick_base, False),
    image("bricks_roughness", grey(np.where(mortar, 1.0, 0.55)), True),
    None,
    image("bricks_normal", normals(height + speckle, 6.0), True),
)

# A metal plate: bare brushed metal with rivets, a painted stripe across.
paint = (v > 0.4) & (v < 0.6)
rivets = np.zeros((SIZE, SIZE))
for cu in (0.1, 0.9):
    for cv in (0.1, 0.9):
        rivets = np.maximum(rivets, np.clip(1 - np.hypot(u - cu, v - cv) / 0.05, 0, 1))
dent = np.clip(1 - np.abs(u - v) / 0.04, 0, 1) * 0.5
plate_base = np.where(paint[..., None], [0.8, 0.6, 0.05], [0.75, 0.75, 0.78])
plate = material(
    "Plate",
    image("plate_base", plate_base, False),
    image("plate_roughness", grey(np.where(paint, 0.8, 0.3)), True),
    image("plate_metallic", grey(np.where(paint, 0.0, 1.0)), True),
    image("plate_normal", normals(rivets - dent, 8.0), True),
)


def export(name, build, mat):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete()
    build()
    obj = bpy.context.object
    obj.name = obj.data.name = name
    obj.data.materials.append(mat)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    bpy.ops.export_scene.gltf(
        filepath=str(OUT / f"{name}.glb"),
        export_format="GLB",
        use_selection=True,
        export_yup=True,
        export_apply=True,
    )


def panel():
    """1.2 m square, standing on the floor, facing -Y (the engine's +Z)."""
    bpy.ops.mesh.primitive_plane_add(size=1.2, location=(0, 0, 0.6), rotation=(math.radians(90), 0, 0))


def box():
    bpy.ops.mesh.primitive_cube_add(size=0.6, location=(0, 0, 0.3))


export("brick_panel", panel, bricks)
export("plate_panel", panel, plate)
export("plate_box", box, plate)
# The images are inside the .glb files.
for png in OUT.glob("*.png"):
    png.unlink()


def place(name, kind, at, turn=0.0):
    w = math.cos(math.radians(turn) / 2)
    y = math.sin(math.radians(turn) / 2)
    return f"""        (
            name: "{name}",
            transform: (
                translation: ({at[0]}, {at[1]}, {at[2]}),
                rotation: (0.0, {y}, 0.0, {w}),
                scale: (1.0, 1.0, 1.0),
            ),
            kind: {kind},
            static_geometry: true,
        ),
"""


def model(path):
    return f'Model(\n                path: "maps_test/{path}.glb",\n            )'


def cuboid(size, texture):
    return (
        f"Primitive(\n                shape: Cuboid(\n                    size: ({size[0]}, {size[1]}, {size[2]}),\n"
        f'                ),\n                color: (1.0, 1.0, 1.0, 1.0),\n                texture: Some("{texture}"),\n            )'
    )


def light(colour, intensity, range_, length):
    return (
        f"PointLight(\n                color: ({colour[0]}, {colour[1]}, {colour[2]}),\n"
        f"                intensity: {intensity},\n                range: {range_},\n"
        f"                mode: Dynamic,\n                length: {length},\n            )"
    )


objects = [
    place("Floor", cuboid((6.0, 0.1, 5.0), "Textures/Shared/floor_wood.png"), (0.0, -0.05, 0.0)),
    place("Back Wall", cuboid((6.0, 3.0, 0.1), "Textures/Shared/plaster.png"), (0.0, 1.5, -1.0)),
    place("Brick Panel", model("brick_panel"), (-0.8, 0.3, -0.9)),
    place("Plate Panel", model("plate_panel"), (0.8, 0.3, -0.9)),
    place("Plate Box", model("plate_box"), (0.0, 0.0, 0.2), 30.0),
    place("Tube Light", light((1.0, 0.95, 0.85), 2.0, 3.5, 2.4), (0.0, 2.2, -0.5)),
    place("Lamp", light((1.0, 0.7, 0.45), 1.5, 3.0, 0.0), (1.6, 0.9, 0.8)),
]
LEVEL.write_text(
    f"""(
    name: "MapsTest",
    environment: (
        ambient_color: (0.45, 0.5, 0.8),
        ambient_intensity: 0.05,
        sun_direction: (0.25, -0.75, -1.0),
        sun_color: (0.5, 0.65, 1.0),
        sun_intensity: 0.0,
        fog_enabled: false,
        fog_color: (0.03, 0.035, 0.07),
        fog_start: 5.0,
        fog_end: 22.0,
        color_levels: 31.0,
        dither: true,
    ),
    objects: [
{"".join(objects)}    ],
)
"""
)
print(f"Made {OUT} and {LEVEL}")
