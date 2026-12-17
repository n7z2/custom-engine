"""Makes the level WindTest: a field of grass, a tree and a bush, swaying in the
wind. Also an example of setting up such models for the engine.

    blender --background --python test_level/tools/make_wind_test.py

Writes `assets/wind_test/` and `assets/levels/WindTest.level.ron` (not kept in git;
everything is drawn here, nothing downloaded). Level Settings > Wind has how hard
it blows and where to; Show > Wind in the viewport holds everything still.

How each is set up, as an artist would:
* Field: the ground and 2400 linked copies (Alt D) of "Grass", whose origin is at
  its foot. In the engine only the copies sway, Properties > Copies of Grass > Sway
  of their own; set for the whole model, the ground would too.
* Tree: one object, its origin at the foot of the trunk. Properties > Wind > Sways:
  higher up moves more, the foot stays put.
* Bush: hangs over the wall, so height doesn't say what's held. Its Color Attribute
  is painted in Vertex Paint: black where it grows out of the wall, white at its
  tips. Properties > Wind > As painted. Its material doesn't use the colours; the
  exporter writes them all the same with nothing changed in it.
* Leaves and blades are there twice, one looking each way, as the engine doesn't
  draw the backs of faces.
"""
import math
import pathlib

import bpy
import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT / "assets/wind_test"
LEVEL = ROOT / "assets/levels/WindTest.level.ron"
SIZE, HALF, CLUMPS = 64, 12.0, 2400

bpy.ops.wm.read_factory_settings(use_empty=True)
OUT.mkdir(parents=True, exist_ok=True)
random = np.random.default_rng(12)


def material(name, rgb, alpha=None):
    """With a picture of its own, `rgb` being SIZE x SIZE x 3 from the bottom up; cut
    out where `alpha` is 0."""
    img = bpy.data.images.new(name, SIZE, SIZE, alpha=alpha is not None)
    pixels = np.ones((SIZE, SIZE, 4), dtype=np.float32)
    pixels[..., :3] = rgb
    if alpha is not None:
        pixels[..., 3] = alpha
    img.pixels.foreach_set(pixels.ravel())
    img.pack()
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    node, surface = nodes.new("ShaderNodeTexImage"), nodes["Principled BSDF"]
    node.image, node.interpolation = img, "Closest"
    links.new(node.outputs["Color"], surface.inputs["Base Color"])
    surface.inputs["Roughness"].default_value = 1.0
    if alpha is not None:
        # What the exporter writes as a cut-out (Alpha Clip): alpha rounded.
        clip = nodes.new("ShaderNodeMath")
        clip.operation = "ROUND"
        links.new(node.outputs["Alpha"], clip.inputs[0])
        links.new(clip.outputs[0], surface.inputs["Alpha"])
    return mat


def speckled(dark, light):
    share = random.random((SIZE, SIZE, 1))
    return np.array(dark) * (1 - share) + np.array(light) * share


def blades():
    alpha = np.zeros((SIZE, SIZE))
    for _ in range(24):
        foot, lean, tall = random.uniform(8, SIZE - 8), random.uniform(-12, 12), random.uniform(28, SIZE - 2)
        for row in range(int(tall)):
            up = row / tall
            middle, half = foot + lean * up * up, 2.4 * (1 - up) + 0.4
            alpha[row, max(0, round(middle - half)) : min(SIZE, round(middle + half) + 1)] = 1
    up = np.linspace(0.45, 1.0, SIZE)[:, None, None]
    return speckled([0.20, 0.30, 0.10], [0.40, 0.50, 0.18]) * up, alpha


def leaves():
    alpha = np.zeros((SIZE, SIZE))
    y, x = np.mgrid[0:SIZE, 0:SIZE]
    for _ in range(34):
        cx, cy = random.uniform(6, SIZE - 6, 2)
        a = random.uniform(0, math.pi)
        along, across = (x - cx) * math.cos(a) + (y - cy) * math.sin(a), (y - cy) * math.cos(a) - (x - cx) * math.sin(a)
        alpha[(along / 7) ** 2 + (across / 3) ** 2 < 1] = 1
    return speckled([0.10, 0.22, 0.07], [0.28, 0.42, 0.14]), alpha


def new_object(name, quads, materials, up=False):
    """`quads`: four corners, a material's number, and how white each corner is
    painted (or None)."""
    mesh = bpy.data.meshes.new(name)
    corners = [corner for quad, _, _ in quads for corner in quad]
    mesh.from_pydata(corners, [], [tuple(range(i * 4, i * 4 + 4)) for i in range(len(quads))])
    layer = mesh.uv_layers.new(name="UVMap")
    for i, loop in enumerate(layer.data):
        loop.uv = [(0, 0), (1, 0), (1, 1), (0, 1)][i % 4]
    for mat in materials:
        mesh.materials.append(mat)
    mesh.polygons.foreach_set("material_index", [mat for _, mat, _ in quads])
    if quads[0][2] is not None:
        colors = mesh.color_attributes.new("Sway", "BYTE_COLOR", "POINT")
        for color, white in zip(colors.data, [w for _, _, whites in quads for w in whites]):
            color.color = (white, white, white, 1.0)
    if up:
        mesh.normals_split_custom_set_from_vertices([(0.0, 0.0, 1.0)] * len(corners))
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def both_ways(quad, mat, whites=None):
    (a, b, c, d) = quad
    back = [b, a, d, c]
    turned = None if whites is None else [whites[1], whites[0], whites[3], whites[2]]
    return [(quad, mat, whites), (back, mat, turned)]


def export(name, objects):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.ops.export_scene.gltf(filepath=str(OUT / f"{name}.glb"), export_format="GLB", use_selection=True)


# The field.
ground_mat = material("Ground", speckled([0.12, 0.18, 0.07], [0.30, 0.38, 0.14]))
squares = []
for i in range(24):
    for j in range(24):
        x, y = i - HALF, j - HALF
        squares.append(([(x, y, 0), (x + 1, y, 0), (x + 1, y + 1, 0), (x, y + 1, 0)], 0, None))
ground = new_object("Ground", squares, [ground_mat])
quads = []
for turn in range(3):
    a = math.pi * turn / 3
    x, y = 0.35 * math.cos(a), 0.35 * math.sin(a)
    quads += both_ways([(-x, -y, -0.03), (x, y, -0.03), (x, y, 0.6), (-x, -y, 0.6)], 0)
grass = new_object("Grass", quads, [material("Grass", *blades())], up=True)
clumps = [grass]
while len(clumps) < CLUMPS:
    copy = grass.copy()
    bpy.context.collection.objects.link(copy)
    clumps.append(copy)
for clump in clumps:
    clump.location = (*random.uniform(-HALF + 0.4, HALF - 0.4, 2), 0)
    clump.rotation_euler = (0, 0, random.uniform(0, 2 * math.pi))
    clump.scale = (random.uniform(0.7, 1.3),) * 3
export("field", [ground] + clumps)

# The tree: a trunk and leaves on squares all around its crown.
bark = material("Bark", speckled([0.16, 0.10, 0.07], [0.34, 0.25, 0.18]))
leaf_mat = material("Leaves", *leaves())
quads = []
for i in range(8):
    a, b = (2 * math.pi * k / 8 for k in (i, i + 1))
    for low, high, r0, r1 in ((-0.2, 1.4, 0.22, 0.17), (1.4, 3.6, 0.17, 0.06)):
        ring = lambda t, r, z: (r * math.cos(t), r * math.sin(t), z)
        quads.append(([ring(a, r0, low), ring(b, r0, low), ring(b, r1, high), ring(a, r1, high)], 0, None))
for _ in range(60):
    out = random.normal(size=3)
    out /= np.linalg.norm(out)
    middle = np.array([0, 0, 3.4]) + out * np.array([1.2, 1.2, 1.0]) * random.uniform(0.5, 1.0)
    side = np.cross(out, random.normal(size=3))
    side /= np.linalg.norm(side)
    up = np.cross(out, side)
    s = random.uniform(0.35, 0.6)
    quads += both_ways([tuple(middle + (u * side + v * up) * s) for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1))], 1)
export("tree", [new_object("Tree", quads, [bark, leaf_mat])])

# The bush: strands of leaves growing out of a wall's top, down its front (-Y).
quads = []
for _ in range(26):
    x, out, down = random.uniform(-1.2, 1.2), random.uniform(0.15, 0.7), random.uniform(0.6, 1.5)
    skew, pieces = random.uniform(-0.3, 0.3), 4
    along = lambda t: np.array([x + skew * t, -out * math.sin(t * 1.9), 0.25 * math.sin(t * 3) - down * t * t])
    for k in range(pieces):
        s, e = k / pieces, (k + 1) / pieces
        half = np.array([0.22, 0, 0])
        low, high = along(e), along(s)
        quads += both_ways([tuple(low - half), tuple(low + half), tuple(high + half), tuple(high - half)], 0, [e, e, s, s])
export("bush", [new_object("Bush", quads, [leaf_mat])])


def place(name, kind, at, more="", static=True):
    return f"""        (
            name: "{name}",
            transform: (translation: ({at[0]}, {at[1]}, {at[2]}), rotation: (0.0, 0.0, 0.0, 1.0), scale: (1.0, 1.0, 1.0)),
            kind: {kind},
            static_geometry: {str(static).lower()},{more}
        ),
"""


def model(name):
    return f'Model(path: "wind_test/{name}.glb")'


def sway(settings):
    return f"""
            look: (sway: ({settings})),"""


wall = "Primitive(shape: Cuboid(size: (3.5, 2.2, 0.3)), color: (0.8, 0.78, 0.74, 1.0))"
lamp = "PointLight(color: (1.0, 0.7, 0.4), intensity: 2.5, range: 8.0, mode: Dynamic)"
objects = [
    place("Field", model("field"), (0.0, 0.0, 0.0), """
            copies: [(mesh: "Grass", solid: Some(false), sway: Some((distance: 0.12, speed: 0.7)))],"""),
    place("Tree", model("tree"), (-2.5, 0.0, -2.0), sway("distance: 0.3, speed: 0.25")),
    place("Wall", wall, (3.0, 1.1, -2.0)),
    place("Bush", model("bush"), (3.0, 2.2, -1.85), sway("distance: 0.12, painted: true")),
    place("Lamp", lamp, (1.0, 2.0, 1.0), static=False),
    # To walk about in it: Play.
    place("Player", "Player", (0.0, 1.0, 9.0), """
            actor: Some((class: "PlayerCharacter")),""", static=False),
]
LEVEL.write_text(
    f"""(
    name: "WindTest",
    environment: (
        ambient_color: (0.6, 0.7, 0.9),
        ambient_intensity: 0.3,
        sun_direction: (0.5, -0.7, -0.5),
        sun_color: (1.0, 0.95, 0.85),
        sun_intensity: 0.9,
        sun_shadows: true,
        fog_enabled: false,
        fog_color: (0.70, 0.80, 0.88),
        fog_start: 12.0,
        fog_end: 40.0,
        color_levels: 31.0,
        dither: true,
        wind: (strength: 1.5, direction: 70.0),
    ),
    objects: [
{"".join(objects)}    ],
)
"""
)
print(f"Made {OUT} and {LEVEL}")
