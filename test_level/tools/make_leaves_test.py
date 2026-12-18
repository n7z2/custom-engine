"""Makes the levels LeavesTest and LeavesTestOff: wet grass, a wood with fog between
its trees and a moon, at night, with leaves and grass lit and drawn as such, and
without. Also an example of setting up trees and grass for the engine.

    blender --background --python test_level/tools/make_leaves_test.py

Writes `assets/leaves_test/` and the two levels in `assets/levels/` (not kept in git;
everything is drawn here, nothing downloaded). Open either in the editor and switch
View Mode > Lighting Method; Level Settings > Wind moves them.

How each is set up, as an artist would. Nothing is done in Blender about normals or
backs of faces: all faces are there once, with the normals they have by themselves.
* Field: the ground and 2600 linked copies (Alt D) of "Grass". In the engine,
  Properties > Copies of Grass > Leaves of their own: lit as the ground, both sides,
  full far away. Set for the whole model it'd be the same, as only cut-out parts
  follow Lit as.
* Wood: 60 linked copies of "Tree", one object with an opaque trunk and cut-out
  leaves (joined with Ctrl J), its origin at the foot of the trunk. Properties >
  Copies of Tree > Leaves of their own: lit as a round crown; the trunk keeps its light.
* Near tree: the same tree alone, so it's lit at each corner. Properties > Leaves.
* Linked tree: a trunk and 70 linked copies (Alt D) of one cluster of leaves, in one
  model. Properties > Leaves > Lit as > A round crown, for the whole object: the
  copies are parts of its crown, as they are of its sway.
* Cloth: one flat face seen from its back. Properties > Leaves > Show both sides.
* Leaves and blades are cut out (Alpha Clip), not see-through (Blend), which would be
  drawn in the file's order and cast no shadows.
"""
import math
import pathlib

import bpy
import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT / "assets/leaves_test"
LEVELS = ROOT / "assets/levels"
SIZE, HALF, CLUMPS, TREES = 64, 24.0, 2600, 60

bpy.ops.wm.read_factory_settings(use_empty=True)
OUT.mkdir(parents=True, exist_ok=True)
random = np.random.default_rng(7)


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
    """Thin ones, one or two pixels wide: what's lost first in smaller copies."""
    alpha = np.zeros((SIZE, SIZE))
    for _ in range(17):
        foot, lean, tall = random.uniform(6, SIZE - 6), random.uniform(-9, 9), random.uniform(26, SIZE - 2)
        for row in range(int(tall)):
            up = row / tall
            middle, half = foot + lean * up * up, 0.9 * (1 - up)
            alpha[row, max(0, round(middle - half)) : min(SIZE, round(middle + half) + 1)] = 1
    up = np.linspace(0.6, 1.0, SIZE)[:, None, None]
    colour = speckled([0.20, 0.30, 0.10], [0.40, 0.50, 0.18]) * up
    # Black between them, as pictures from the web often have.
    return colour * alpha[..., None], alpha


def leaves():
    alpha = np.zeros((SIZE, SIZE))
    y, x = np.mgrid[0:SIZE, 0:SIZE]
    for _ in range(34):
        cx, cy = random.uniform(6, SIZE - 6, 2)
        a = random.uniform(0, math.pi)
        along, across = (x - cx) * math.cos(a) + (y - cy) * math.sin(a), (y - cy) * math.cos(a) - (x - cx) * math.sin(a)
        alpha[(along / 7) ** 2 + (across / 3) ** 2 < 1] = 1
    return speckled([0.10, 0.22, 0.07], [0.28, 0.42, 0.14]), alpha


def new_object(name, quads, materials):
    """`quads`: four corners and a material's number."""
    mesh = bpy.data.meshes.new(name)
    corners = [corner for quad, _ in quads for corner in quad]
    mesh.from_pydata(corners, [], [tuple(range(i * 4, i * 4 + 4)) for i in range(len(quads))])
    layer = mesh.uv_layers.new(name="UVMap")
    for i, loop in enumerate(layer.data):
        loop.uv = [(0, 0), (1, 0), (1, 1), (0, 1)][i % 4]
    for mat in materials:
        mesh.materials.append(mat)
    mesh.polygons.foreach_set("material_index", [mat for _, mat in quads])
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def linked_copy(obj, at, scale):
    copy = obj.copy()
    bpy.context.collection.objects.link(copy)
    copy.location = at
    copy.rotation_euler = (0, 0, random.uniform(0, 2 * math.pi))
    copy.scale = (scale,) * 3
    return copy


def export(name, objects):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.ops.export_scene.gltf(filepath=str(OUT / f"{name}.glb"), export_format="GLB", use_selection=True)


# The field, in squares of a metre.
ground_mat = material("Ground", speckled([0.12, 0.18, 0.07], [0.30, 0.38, 0.14]))
squares = []
for i in range(int(2 * HALF)):
    for j in range(int(2 * HALF)):
        x, y = i - HALF, j - HALF
        squares.append(([(x, y, 0), (x + 1, y, 0), (x + 1, y + 1, 0), (x, y + 1, 0)], 0))
ground = new_object("Ground", squares, [ground_mat])
quads = []
for turn in range(3):
    a = math.pi * turn / 3
    x, y = 0.4 * math.cos(a), 0.4 * math.sin(a)
    quads.append(([(-x, -y, -0.03), (x, y, -0.03), (x, y, 0.6), (-x, -y, 0.6)], 0))
grass = new_object("Grass", quads, [material("Grass", *blades())])
# More of it near the house, as it'd be (the view is from +Z in the engine, -Y here).
places = [(random.uniform(-HALF, HALF), -HALF + 2 * HALF * random.uniform(0, 1) ** 1.6) for _ in range(CLUMPS)]
export("field", [ground] + [linked_copy(grass, (x, y, 0), random.uniform(0.7, 1.3)) for x, y in places])

# The tree: a trunk, and leaves on squares all around in its crown.
bark = material("Bark", speckled([0.16, 0.10, 0.07], [0.34, 0.25, 0.18]))
leaf_mat = material("Leaves", *leaves())
quads = []
for i in range(8):
    a, b = (2 * math.pi * k / 8 for k in (i, i + 1))
    for low, high, r0, r1 in ((-0.2, 2.6, 0.24, 0.18), (2.6, 6.0, 0.18, 0.04)):
        ring = lambda t, r, z: (r * math.cos(t), r * math.sin(t), z)
        quads.append(([ring(a, r0, low), ring(b, r0, low), ring(b, r1, high), ring(a, r1, high)], 0))
for _ in range(110):
    out = random.normal(size=3)
    out /= np.linalg.norm(out)
    middle = np.array([0, 0, 4.6]) + out * np.array([1.7, 1.7, 2.2]) * random.uniform(0.45, 1.0)
    side = np.cross(out, random.normal(size=3))
    side /= np.linalg.norm(side)
    up = np.cross(out, side)
    s = random.uniform(0.45, 0.75)
    quads.append(([tuple(middle + (u * side + v * up) * s) for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1))], 1))
tree = new_object("Tree", quads, [bark, leaf_mat])
export("tree", [tree])
# The other way: a trunk, and one cluster of leaves linked all over its crown.
trunk = new_object("Trunk", [quad for quad in quads if quad[1] == 0], [bark])
cluster = new_object("Cluster", [quad for quad in quads[16:20]], [bark, leaf_mat])
cluster.data.polygons.foreach_set("material_index", [1] * 4)
for v in cluster.data.vertices:
    v.co = (np.array(v.co) - np.array([0, 0, 4.6])) * 0.5
linked = []
for _ in range(70):
    out = random.normal(size=3)
    out /= np.linalg.norm(out)
    at = np.array([0, 0, 4.6]) + out * np.array([1.6, 1.6, 2.0]) * random.uniform(0.5, 1.0)
    linked.append(linked_copy(cluster, tuple(at), random.uniform(0.8, 1.2)))
bpy.data.objects.remove(cluster)
export("linked_tree", [trunk] + linked)
# Rows of them further and further, with a gap for the moon.
wood = []
while len(wood) < TREES:
    x, y = random.uniform(-HALF, HALF), random.uniform(-4, HALF)
    if abs(x - 3) > 2.5 and all((x - t.location.x) ** 2 + (y - t.location.y) ** 2 > 4 for t in wood):
        wood.append(linked_copy(tree, (x, y, 0), random.uniform(0.8, 1.25)))
export("wood", wood)


def place(name, kind, at, more="", static=True, turn=(0.0, 0.0, 0.0, 1.0)):
    return f"""        (
            name: "{name}",
            transform: (translation: ({at[0]}, {at[1]}, {at[2]}), rotation: {turn}, scale: (1.0, 1.0, 1.0)),
            kind: {kind},
            static_geometry: {str(static).lower()},{more}
        ),
"""


def model(name):
    return f'Model(path: "leaves_test/{name}.glb")'


def level(name, on):
    def leaves_as(lit_as):
        return f"leaves: (lit_as: {lit_as}, both_sides: true, full_far_away: true)" if on else ""

    def copies(mesh, lit_as, sway):
        own = leaves_as(lit_as).replace("leaves: ", "leaves: Some(") + "), " if on else ""
        return f"""
            copies: [(mesh: "{mesh}", {own}sway: Some(({sway})))],"""

    cloth = "Primitive(shape: Plane(size: (1.2, 1.6), subdivisions: 4), color: (0.75, 0.7, 0.62, 1.0))"
    lamp = "PointLight(color: (1.0, 0.7, 0.4), intensity: 2.0, range: 6.0, mode: Dynamic)"
    objects = [
        place("Field", model("field"), (0.0, 0.0, 0.0), copies("Grass", "Ground", "distance: 0.08, speed: 0.7")),
        place("Wood", model("wood"), (0.0, 0.0, 0.0), copies("Tree", "Crown", "distance: 0.25, speed: 0.2")),
        place("Near tree", model("tree"), (-4.0, 0.0, 9.0), f"""
            look: (sway: (distance: 0.25, speed: 0.2), {leaves_as("Crown")}),"""),
        place("Linked tree", model("linked_tree"), (5.0, 0.0, 7.0), f"""
            look: (sway: (distance: 0.25, speed: 0.2), {leaves_as("Crown")}),"""),
        # Facing away from the view.
        place("Cloth", cloth, (4.5, 1.2, 12.0), f"""
            look: ({"leaves: (both_sides: true)" if on else ""}),""", turn=(-0.70711, 0.0, 0.0, 0.70711)),
        place("Lamp", lamp, (1.5, 1.6, 11.0), static=False),
        # To walk about in it: Play.
        place("Player", "Player", (0.0, 1.0, 18.0), """
            actor: Some((class: "PlayerCharacter")),""", static=False),
    ]
    (LEVELS / f"{name}.level.ron").write_text(
        f"""(
    name: "{name}",
    environment: (
        ambient_color: (0.45, 0.55, 0.8),
        ambient_intensity: 0.1,
        sun_direction: (-0.35, -0.6, 0.7),
        sun_color: (0.55, 0.7, 1.0),
        sun_intensity: 0.35,
        sun_fog_glow: 3.0,
        sun_shadows: true,
        fog_enabled: true,
        fog_color: (0.07, 0.09, 0.14),
        fog_start: 6.0,
        fog_end: 45.0,
        color_levels: 31.0,
        dither: true,
        picture: (volumetric_fog: Some(0.02)),
        wind: (strength: 1.0, direction: 70.0),
    ),
    objects: [
{"".join(objects)}    ],
)
"""
    )


level("LeavesTest", True)
level("LeavesTestOff", False)
print(f"Made {OUT}, LeavesTest and LeavesTestOff")
