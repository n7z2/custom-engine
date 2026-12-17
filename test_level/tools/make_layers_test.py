"""Makes the level LayersTest: two pieces of ground, to check texture layers
(grass, dirt, gravel and mud blended over each other where they're painted). Also
an example of setting up such ground in Blender for the engine.

    blender --background --python test_level/tools/make_layers_test.py

Writes `assets/layers_test/` and `assets/levels/LayersTest.level.ron` (not kept
in git; everything is drawn here, nothing downloaded). Open the level in the
editor and switch View Mode > Lighting Method to compare per vertex and per pixel.

How the ground is set up, as an artist would:
* One mesh, one material, one UV map, cut into squares of about half a metre
  (baked light and painted colours are kept at its corners).
* Left, "Ground Painted": a Color Attribute (Vertex Paint), black where the
  material's own texture shows, red, green and blue where the others do. Which
  texture is which is chosen in the editor: Properties > Texture Layers. The UV
  map repeats the texture itself, every 2 m.
* The material is a preview: the Color Attribute through Separate Color into Mix
  nodes. The exporter (its own settings unchanged) writes only the first image,
  the grass, as the model's texture, and the Color Attribute.
* Right, "Ground Mask": nothing painted on the mesh. The same colours painted in an
  image instead, saved beside the textures and chosen as the Mask. Its UV map covers
  the image once, and the textures repeat by their Tiling in the editor.
"""
import math
import pathlib

import bpy
import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT / "assets/layers_test"
LEVEL = ROOT / "assets/levels/LayersTest.level.ron"
SIZE = 64  # texels a side
METRES, CUTS = 12.0, 24  # each piece of ground
MASK = 128

bpy.ops.wm.read_factory_settings(use_empty=True)
OUT.mkdir(parents=True, exist_ok=True)
random = np.random.default_rng(30)


def image(name, rgb, data=False):
    """`rgb` is n x n x 3, rows from the bottom; saved as a PNG."""
    n = len(rgb)
    img = bpy.data.images.new(name, n, n, alpha=False)
    if data:
        img.colorspace_settings.name = "Non-Color"
    pixels = np.ones((n, n, 4), dtype=np.float32)
    pixels[..., :3] = np.clip(rgb, 0.0, 1.0)
    img.pixels.foreach_set(pixels.ravel())
    img.filepath_raw = str(OUT / f"{name}.png")
    img.file_format = "PNG"
    img.save()
    return img


def noise(cells):
    """Smooth noise that repeats, 0 to 1, with `cells` bumps a side."""
    points = random.random((cells, cells))
    v, u = np.mgrid[0:SIZE, 0:SIZE] / SIZE * cells
    i, j = v.astype(int), u.astype(int)
    a, b = v - i, u - j
    at = lambda y, x: points[y % cells, x % cells]
    return (at(i, j) * (1 - b) + at(i, j + 1) * b) * (1 - a) + (at(i + 1, j) * (1 - b) + at(i + 1, j + 1) * b) * a


def mixed(dark, light, share):
    return np.array(dark) * (1 - share[..., None]) + np.array(light) * share[..., None]


speckle = random.random((SIZE, SIZE))
grass = mixed([0.10, 0.17, 0.06], [0.33, 0.42, 0.14], 0.5 * noise(8) + 0.5 * speckle)
dirt = mixed([0.26, 0.17, 0.10], [0.50, 0.36, 0.22], 0.7 * noise(6) + 0.3 * speckle)
stones = np.zeros((SIZE, SIZE))
v, u = np.mgrid[0:SIZE, 0:SIZE]
for _ in range(150):
    cv, cu, r = random.integers(SIZE), random.integers(SIZE), random.uniform(2.0, 4.5)
    dv, du = (v - cv + SIZE // 2) % SIZE - SIZE // 2, (u - cu + SIZE // 2) % SIZE - SIZE // 2
    round_ = 1 - (du**2 + dv**2) / r**2
    stones = np.where(round_ > 0, random.uniform(0.4, 1.0) * (0.55 + 0.45 * round_ - 0.05 * dv / r), stones)
gravel = mixed([0.14, 0.13, 0.12], [0.66, 0.64, 0.62], stones)
mud = mixed([0.10, 0.08, 0.07], [0.22, 0.18, 0.15], noise(4))
textures = {
    "grass": image("grass", grass),
    "dirt": image("dirt", dirt),
    "gravel": image("gravel", gravel),
    "mud": image("mud", mud),
}


def painted(x, y):
    """What's painted at a place of the ground, in metres from its middle: a path
    of dirt winding across, a round place of gravel, a puddle of mud."""
    path = np.clip(1.6 - np.abs(y - 1.2 * np.sin(x * 0.7)) / 0.9, 0, 1)
    place = np.clip(2.2 - np.hypot(x - 2.5, y - 3.0) / 1.1, 0, 1)
    puddle = np.clip(2.0 - np.hypot((x + 3.0) / 1.5, y + 3.2), 0, 1)
    return np.stack([path * (1 - place), place, puddle], axis=-1)


def ground(name, uv_repeats):
    """A grid with a few low hills, smooth."""
    bpy.ops.mesh.primitive_grid_add(x_subdivisions=CUTS, y_subdivisions=CUTS, size=METRES)
    obj = bpy.context.object
    obj.name = obj.data.name = name
    for vertex in obj.data.vertices:
        x, y, _ = vertex.co
        vertex.co.z = 0.35 * math.sin(x * 0.6) * math.cos(y * 0.5)
    for loop in obj.data.uv_layers.active.data:
        loop.uv = (loop.uv[0] * uv_repeats, loop.uv[1] * uv_repeats)
    bpy.ops.object.shade_smooth()
    return obj


def picture(nodes, img):
    node = nodes.new("ShaderNodeTexImage")
    node.image = img
    node.interpolation = "Closest"
    return node


def preview_material():
    """Grass with the others mixed over it by the Color Attribute, so Blender
    shows about what the engine will."""
    mat = bpy.data.materials.new("Ground")
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    colors = nodes.new("ShaderNodeVertexColor")
    colors.layer_name = "Ground"
    split = nodes.new("ShaderNodeSeparateColor")
    links.new(colors.outputs["Color"], split.inputs["Color"])
    below = picture(nodes, textures["grass"]).outputs["Color"]
    for channel, name in enumerate(("dirt", "gravel", "mud")):
        mix = nodes.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        links.new(split.outputs[channel], mix.inputs[0])
        links.new(below, mix.inputs[6])
        links.new(picture(nodes, textures[name]).outputs["Color"], mix.inputs[7])
        below = mix.outputs[2]
    links.new(below, nodes["Principled BSDF"].inputs["Base Color"])
    nodes["Principled BSDF"].inputs["Roughness"].default_value = 1.0
    return mat


def plain_material():
    mat = bpy.data.materials.new("Ground Mask")
    mat.use_nodes = True
    shader = mat.node_tree.nodes["Principled BSDF"]
    mat.node_tree.links.new(picture(mat.node_tree.nodes, textures["grass"]).outputs["Color"], shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = 1.0
    return mat


def export(obj, name, mat):
    obj.data.materials.append(mat)
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.ops.export_scene.gltf(filepath=str(OUT / f"{name}.glb"), export_format="GLB", use_selection=True, export_apply=True)


obj = ground("Ground Painted", METRES / 2)
colors = obj.data.color_attributes.new("Ground", "BYTE_COLOR", "POINT")
for color, vertex in zip(colors.data, obj.data.vertices):
    color.color = (*painted(vertex.co.x, vertex.co.y), 1.0)
export(obj, "ground_painted", preview_material())

export(ground("Ground Mask", 1.0), "ground_mask", plain_material())
y, x = (np.mgrid[0:MASK, 0:MASK] + 0.5) / MASK * METRES - METRES / 2
image("ground_mask_paint", painted(x, y), data=True)


def place(name, kind, at, look="", static=True):
    return f"""        (
            name: "{name}",
            transform: (translation: ({at[0]}, {at[1]}, {at[2]}), rotation: (0.0, 0.0, 0.0, 1.0), scale: (1.0, 1.0, 1.0)),
            kind: {kind},
            static_geometry: {str(static).lower()},{look}
        ),
"""


def layers(repeats, mask=""):
    rows = (("red", "dirt", 1.0), ("green", "gravel", 1.5), ("blue", "mud", 0.5))
    rows = ", ".join(
        f'{color}: (texture: Some("layers_test/{name}.png"), tiling: ({repeats * times}, {repeats * times}))'
        for color, name, times in rows
    )
    return f"""
            look: (tiling: ({repeats}, {repeats}), layers: ({rows}{mask})),"""


def box(size):
    size = ", ".join(str(s) for s in size)
    return f"Primitive(shape: Cuboid(size: ({size})), color: (0.8, 0.78, 0.74, 1.0))"


half = METRES / 2 + 0.25
lamp = "PointLight(color: (1.0, 0.75, 0.45), intensity: 2.0, range: 6.0, mode: Both)"
objects = [
    place("Ground Painted", 'Model(path: "layers_test/ground_painted.glb")', (-half, 0.0, 0.0), layers(1.0)),
    place(
        "Ground Mask",
        'Model(path: "layers_test/ground_mask.glb")',
        (half, 0.0, 0.0),
        layers(METRES / 2, ', mask: Some("layers_test/ground_mask_paint.png")'),
    ),
    place("Post Left", box((0.4, 2.5, 0.4)), (-half + 0.5, 1.0, -0.5)),
    place("Post Right", box((0.4, 2.5, 0.4)), (half + 0.5, 1.0, -0.5)),
    place("Lamp Left", lamp, (-half - 3.0, 1.6, 2.5), static=False),
    place("Lamp Right", lamp, (half - 3.0, 1.6, 2.5), static=False),
]
LEVEL.write_text(
    f"""(
    name: "LayersTest",
    environment: (
        ambient_color: (0.6, 0.7, 0.9),
        ambient_intensity: 0.3,
        sun_direction: (0.8, -0.7, -0.5),
        sun_color: (1.0, 0.95, 0.85),
        sun_intensity: 0.9,
        fog_enabled: false,
        fog_color: (0.70, 0.80, 0.88),
        fog_start: 10.0,
        fog_end: 40.0,
        color_levels: 31.0,
        dither: true,
    ),
    objects: [
{"".join(objects)}    ],
)
"""
)
print(f"Made {OUT} and {LEVEL}")
