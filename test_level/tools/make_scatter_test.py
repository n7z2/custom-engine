"""Makes the level ScatterTest: a meadow with thousands of clumps of grass and a
wood of pines, to check copies of a mesh scattered in Blender. Also an example of
setting up such a model for the engine.

    blender --background --python test_level/tools/make_scatter_test.py [-- CLUMPS]

Writes `assets/scatter_test/` and `assets/levels/ScatterTest.level.ron` (not kept
in git; everything is drawn here, nothing downloaded). CLUMPS is about how many
clumps of grass there are, 6000 if not given. Open the level in the editor and
switch View Mode > Lighting Method to compare per vertex and per pixel.

How the meadow is set up, as an artist would:
* The ground is cut into 16 chunks of 12 m, each an object (and mesh) of its own:
  what's behind the camera isn't drawn. Its corners are about half a metre apart
  and have painted colours for texture layers, as in LayersTest.
* Grass: Geometry Nodes on the ground (a modifier they share): Distribute Points on
  Faces, less where the dirt path is painted, and Instance on Points. One mesh,
  "Grass Clump", thousands of copies.
* Pines: one mesh with two materials, its copies linked duplicates (Alt D) moved by
  hand, as it were.
* Exported with one setting changed: Data > Scene Graph > Geometry Nodes Instances,
  on. Without it Blender leaves the grass out and says nothing.
* The clump's faces are there twice, one looking each way, as the engine doesn't draw
  the backs of faces; its normals point up, so it's lit as the ground it stands on is.
"""
import math
import pathlib
import sys

import bpy
import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT / "assets/scatter_test"
LEVEL = ROOT / "assets/levels/ScatterTest.level.ron"
SIZE = 64  # texels a side
CHUNK, CHUNKS, CUTS = 12.0, 4, 24
HALF = CHUNK * CHUNKS / 2
PINES = 70
given = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
CLUMPS = int(given[0]) if given else 6000

bpy.ops.wm.read_factory_settings(use_empty=True)
OUT.mkdir(parents=True, exist_ok=True)
random = np.random.default_rng(31)


def image(name, rgb, alpha=None):
    """`rgb` is n x n x 3, rows from the bottom; saved as a PNG."""
    n = len(rgb)
    img = bpy.data.images.new(name, n, n, alpha=alpha is not None)
    pixels = np.ones((n, n, 4), dtype=np.float32)
    pixels[..., :3] = np.clip(rgb, 0.0, 1.0)
    if alpha is not None:
        pixels[..., 3] = alpha
    img.pixels.foreach_set(pixels.ravel())
    img.filepath_raw = str(OUT / f"{name}.png")
    img.file_format = "PNG"
    img.save()
    return img


def mixed(dark, light, share):
    return np.array(dark) * (1 - share[..., None]) + np.array(light) * share[..., None]


def blotches():
    coarse = np.kron(random.random((8, 8)), np.ones((SIZE // 8, SIZE // 8)))
    return 0.4 * coarse + 0.6 * random.random((SIZE, SIZE))


def blades():
    """Blades of grass from the bottom up, see-through between them."""
    rgb, alpha = np.zeros((SIZE, SIZE, 3)), np.zeros((SIZE, SIZE))
    for _ in range(26):
        foot, lean, tall = random.uniform(8, SIZE - 8), random.uniform(-12, 12), random.uniform(28, SIZE - 2)
        shade = random.uniform(0.6, 1.0)
        for row in range(int(tall)):
            up = row / tall
            middle, half = foot + lean * up * up, 2.4 * (1 - up) + 0.4
            columns = np.arange(max(0, round(middle - half)), min(SIZE, round(middle + half) + 1))
            rgb[row, columns] = mixed([0.10, 0.17, 0.06], [0.42, 0.50, 0.18], np.array([up * shade]))[0]
            alpha[row, columns] = 1.0
    return np.where(alpha[..., None] > 0, rgb, [0.2, 0.28, 0.1]), alpha


grass = image("grass", mixed([0.10, 0.17, 0.06], [0.33, 0.42, 0.14], blotches()))
dirt = image("dirt", mixed([0.26, 0.17, 0.10], [0.50, 0.36, 0.22], blotches()))
clump_picture = image("clump", *blades())
bark = image("bark", mixed([0.14, 0.09, 0.06], [0.34, 0.25, 0.18], blotches()))
needles = image("needles", mixed([0.04, 0.09, 0.05], [0.14, 0.24, 0.12], blotches()))


def material(name, img, cut_out=False):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    node = nodes.new("ShaderNodeTexImage")
    node.image = img
    node.interpolation = "Closest"
    surface = nodes["Principled BSDF"]
    links.new(node.outputs["Color"], surface.inputs["Base Color"])
    surface.inputs["Roughness"].default_value = 1.0
    if cut_out:
        # What the exporter writes as a cut-out (Alpha Clip): alpha rounded.
        clip = nodes.new("ShaderNodeMath")
        clip.operation = "ROUND"
        links.new(node.outputs["Alpha"], clip.inputs[0])
        links.new(clip.outputs[0], surface.inputs["Alpha"])
    return mat


def ground_material():
    """Grass with dirt mixed over it by the Color Attribute: a preview, and what
    makes Blender export the painted colours."""
    mat = material("Ground", grass)
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    surface = nodes["Principled BSDF"].inputs["Base Color"]
    colors, split, mix = (nodes.new(f"ShaderNode{kind}") for kind in ("VertexColor", "SeparateColor", "Mix"))
    colors.layer_name = "Ground"
    over = nodes.new("ShaderNodeTexImage")
    over.image = dirt
    over.interpolation = "Closest"
    mix.data_type = "RGBA"
    links.new(colors.outputs["Color"], split.inputs["Color"])
    links.new(split.outputs[0], mix.inputs[0])
    links.new(surface.links[0].from_socket, mix.inputs[6])
    links.new(over.outputs["Color"], mix.inputs[7])
    links.new(mix.outputs[2], surface)
    return mat


def height(x, y):
    return 0.5 * math.sin(x * 0.22) * math.cos(y * 0.19) + 0.15 * math.sin(x * 0.7 + y * 0.5)


def path(x, y):
    """How much dirt is painted: a path winding through the meadow."""
    return float(np.clip(1.6 - abs(y - 4.0 * math.sin(x * 0.16)) / 1.1, 0, 1))


def new_object(name, corners, faces, uvs, materials, of_face=None, up=False):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(corners, [], faces)
    layer = mesh.uv_layers.new(name="UVMap")
    for loop, uv in zip(layer.data, uvs):
        loop.uv = uv
    for mat in materials:
        mesh.materials.append(mat)
    if of_face:
        mesh.polygons.foreach_set("material_index", of_face)
    mesh.shade_smooth()
    if up:
        mesh.normals_split_custom_set_from_vertices([(0.0, 0.0, 1.0)] * len(corners))
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def chunk(column, row, mat):
    west, south = column * CHUNK - HALF, row * CHUNK - HALF
    step = CHUNK / CUTS
    corners = [(i * step, j * step, height(west + i * step, south + j * step)) for j in range(CUTS + 1) for i in range(CUTS + 1)]
    at = lambda i, j: j * (CUTS + 1) + i
    faces = [(at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)) for j in range(CUTS) for i in range(CUTS)]
    uvs = [(corners[c][0] / 2, corners[c][1] / 2) for face in faces for c in face]
    obj = new_object(f"Ground {column} {row}", corners, faces, uvs, [mat])
    obj.location = (west, south, 0)
    colors = obj.data.color_attributes.new("Ground", "BYTE_COLOR", "POINT")
    for color, (x, y, _) in zip(colors.data, corners):
        color.color = (path(west + x, south + y), 0.0, 0.0, 1.0)
    return obj


def clump():
    """Three crossed squares, each there twice, one looking each way."""
    corners, faces, uvs = [], [], []
    for turn in range(3):
        a = math.pi * turn / 3
        x, y, first = 0.35 * math.cos(a), 0.35 * math.sin(a), len(corners)
        square = [(-x, -y, -0.05), (x, y, -0.05), (x, y, 0.5), (-x, -y, 0.5)]
        corners += square + square
        faces += [tuple(first + i for i in (0, 1, 2, 3)), tuple(first + i for i in (7, 6, 5, 4))]
        uvs += [(0, 0), (1, 0), (1, 1), (0, 1), (0, 1), (1, 1), (1, 0), (0, 0)]
    return new_object("Grass Clump", corners, faces, uvs, [material("Grass Clump", clump_picture, True)], up=True)


def pine():
    """A trunk and three cones of needles: one mesh, two materials."""
    corners, faces, uvs, of_face = [], [], [], []
    for mat, low, high, wide, narrow in ((0, -0.3, 1.4, 0.16, 0.12), (1, 1.1, 3.1, 1.35, 0.35), (1, 2.3, 4.1, 1.0, 0.25), (1, 3.4, 5.2, 0.65, 0.02)):
        first, sides = len(corners), 7
        for i in range(sides + 1):
            a = 2 * math.pi * i / sides
            corners += [(wide * math.cos(a), wide * math.sin(a), low), (narrow * math.cos(a), narrow * math.sin(a), high)]
        for i in range(sides):
            b = first + i * 2
            faces.append((b, b + 2, b + 3, b + 1))
            uvs += [(i / 2, 0), (i / 2 + 0.5, 0), (i / 2 + 0.5, 1), (i / 2, 1)]
            of_face.append(mat)
        if mat:  # its underside
            corners.append((0, 0, low + 0.25))
            for i in range(sides):
                faces.append((first + i * 2 + 2, first + i * 2, len(corners) - 1))
                uvs += [(0, 0), (1, 0), (0.5, 1)]
                of_face.append(mat)
    return new_object("Pine", corners, faces, uvs, [material("Bark", bark), material("Needles", needles)], of_face)


def scatter_nodes(source, density):
    """Geometry Nodes: the mesh, with copies of `source` standing on it, fewer
    where red is painted."""
    tree = bpy.data.node_groups.new("Scatter Grass", "GeometryNodeTree")
    tree.interface.new_socket("Geometry", in_out="INPUT", socket_type="NodeSocketGeometry")
    tree.interface.new_socket("Seed", in_out="INPUT", socket_type="NodeSocketInt")
    tree.interface.new_socket("Geometry", in_out="OUTPUT", socket_type="NodeSocketGeometry")
    nodes, links = tree.nodes, tree.links
    given, out = nodes.new("NodeGroupInput"), nodes.new("NodeGroupOutput")
    painted = nodes.new("GeometryNodeInputNamedAttribute")
    painted.data_type = "FLOAT_COLOR"
    painted.inputs["Name"].default_value = "Ground"
    split = nodes.new("FunctionNodeSeparateColor")
    links.new(next(s for s in painted.outputs if s.enabled), split.inputs[0])
    less = nodes.new("ShaderNodeMath")
    less.operation = "MULTIPLY_ADD"
    links.new(split.outputs[0], less.inputs[0])
    less.inputs[1].default_value, less.inputs[2].default_value = -density * 1.3, density
    points = nodes.new("GeometryNodeDistributePointsOnFaces")
    links.new(given.outputs["Geometry"], points.inputs["Mesh"])
    links.new(less.outputs[0], points.inputs["Density"])
    links.new(given.outputs["Seed"], points.inputs["Seed"])
    chosen = nodes.new("GeometryNodeObjectInfo")
    chosen.inputs["Object"].default_value = source
    chosen.inputs["As Instance"].default_value = True
    turn, size = nodes.new("FunctionNodeRandomValue"), nodes.new("FunctionNodeRandomValue")
    turn.data_type, size.data_type = "FLOAT_VECTOR", "FLOAT"
    turn.inputs[1].default_value = (0.0, 0.0, 2 * math.pi)
    size.inputs[2].default_value, size.inputs[3].default_value = 0.7, 1.3
    copies = nodes.new("GeometryNodeInstanceOnPoints")
    links.new(points.outputs["Points"], copies.inputs["Points"])
    links.new(chosen.outputs["Geometry"], copies.inputs["Instance"])
    links.new(turn.outputs[0], copies.inputs["Rotation"])
    links.new(size.outputs[1], copies.inputs["Scale"])
    both = nodes.new("GeometryNodeJoinGeometry")
    links.new(given.outputs["Geometry"], both.inputs[0])
    links.new(copies.outputs[0], both.inputs[0])
    links.new(both.outputs[0], out.inputs[0])
    return tree


ground = ground_material()
chunks = [chunk(column, row, ground) for row in range(CHUNKS) for column in range(CHUNKS)]
source = clump()
nodes = scatter_nodes(source, CLUMPS / ((2 * HALF) ** 2 * 0.93))
for i, obj in enumerate(chunks):
    modifier = obj.modifiers.new("Grass", "NODES")
    modifier.node_group = nodes
    modifier["Socket_1"] = i

first = pine()
pines = [first]
while len(pines) < PINES:
    # A wood in the north, a few elsewhere; none on the path.
    x, y = random.uniform(-HALF + 1, HALF - 1), random.uniform(-HALF + 1, HALF - 1)
    if path(x, y) > 0 or (y < 7 and random.random() < 0.93) or (abs(x) < 4 and abs(y) < 8):
        continue
    if any(math.dist((x, y), other.location[:2]) < 1.8 for other in pines[1:]):
        continue
    copy = first.copy()  # linked: the mesh stays one
    bpy.context.collection.objects.link(copy)
    copy.location = (x, y, height(x, y))
    copy.rotation_euler = (0, 0, random.uniform(0, 2 * math.pi))
    copy.scale = (random.uniform(0.7, 1.25),) * 3
    pines.append(copy)
first.location = (6.0, 9.0, height(6.0, 9.0))

# The clump the nodes copy isn't selected, so it isn't in the file by itself.
bpy.ops.object.select_all(action="DESELECT")
for obj in chunks + pines:
    obj.select_set(True)
bpy.ops.export_scene.gltf(filepath=str(OUT / "meadow.glb"), export_format="GLB", use_selection=True, export_gn_mesh=True)


def place(name, kind, at, more="", static=True):
    return f"""        (
            name: "{name}",
            transform: (translation: ({at[0]}, {at[1]}, {at[2]}), rotation: (0.0, 0.0, 0.0, 1.0), scale: (1.0, 1.0, 1.0)),
            kind: {kind},
            static_geometry: {str(static).lower()},{more}
        ),
"""


def box(size):
    size = ", ".join(str(s) for s in size)
    return f"Primitive(shape: Cuboid(size: ({size})), color: (0.8, 0.78, 0.74, 1.0))"


lamp = "PointLight(color: (1.0, 0.75, 0.45), intensity: 2.5, range: 8.0, mode: Baked)"
meadow = """
            look: (layers: (red: (texture: Some("scatter_test/dirt.png"), tiling: (1.0, 1.0)))),"""
objects = [
    place("Meadow", 'Model(path: "scatter_test/meadow.glb")', (0.0, 0.0, 0.0), meadow),
    # Something big for the grass to stand in the shadow of.
    place("Wall", box((6.0, 3.0, 0.3)), (-5.0, 1.3, 5.0)),
    place("Lamp", lamp, (3.0, 1.6, 7.0), static=False),
    # To walk about in it: Play.
    place("Player", "Player", (0.0, 1.0, 14.0), """
            actor: Some((class: "PlayerCharacter")),""", static=False),
]
LEVEL.write_text(
    f"""(
    name: "ScatterTest",
    environment: (
        ambient_color: (0.6, 0.7, 0.9),
        ambient_intensity: 0.3,
        sun_direction: (0.6, -0.7, 0.5),
        sun_color: (1.0, 0.95, 0.85),
        sun_intensity: 0.9,
        fog_enabled: false,
        fog_color: (0.70, 0.80, 0.88),
        fog_start: 20.0,
        fog_end: 70.0,
        color_levels: 31.0,
        dither: true,
    ),
    objects: [
{"".join(objects)}    ],
)
"""
)
print(f"Made {OUT} and {LEVEL}")
