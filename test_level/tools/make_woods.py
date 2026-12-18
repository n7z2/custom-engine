"""Makes the woods outside the Apartment's living room window: a strip of wet grass
by the wall, then dark spruces and alders, with a gap where the moon shines in.
Also an example of setting up ground, grass and trees for the engine.

    blender --background --python test_level/tools/make_woods.py

Writes `assets/Meshes/Outside/woods_ground.glb` and `woods_trees.glb`, and the
textures chosen for the ground's layers in `assets/Textures/Outside/`. Everything is
drawn here, nothing downloaded. They're placed in `levels/Apartment.level.ron` as
"Woods Ground" and "Woods Trees" (folder Outside), each at the level's origin, so a
metre here is a metre there. Running it again makes them anew; the level needn't
change.

Where the gap is: the moon's way is worked out from the level's Night Sky (its time,
and the noon sun it's opposite) from that time until Passing Night's `until`, through
the opening of the window (the Window Bar's height, the wall below it's width). No
tree stands in that way, but a few may reach into its edges by a little (EDGE), so
their branches cast swaying shadows on the edges of the light on the floor.

How it's set up, as an artist would. Blender's Z is the engine's Y, and Blender's -Y
the engine's +Z (out of the window).
* Ground: cut into chunks, each an object of its own, so what's out of view isn't
  drawn: half-metre squares near the house, where light and paint are seen up close,
  metre squares further out. A Color Attribute painted on it: black where its own
  texture (wet grass) shows, red the forest floor, green mud. Properties > Texture
  Layers chooses those two in the engine. Its UV map repeats the texture every 2 m.
* Grass: thousands of linked copies (Alt D) of one clump, "Grass", in the same file
  as the ground. In the engine: Properties > Copies of Grass > Leaves of their own
  (lit as the ground, both sides, full far away), Sway of their own, and thinned out
  far away.
* Trees: linked copies of two, "Spruce" and "Alder", 50 or more of each, so each is
  drawn together. Each is one object, an opaque trunk and cut-out needles or leaves,
  its origin at the foot of the trunk. In the engine: Copies of ... > Leaves of their
  own: lit as a round crown, both sides, full far away; Sway of their own; not Solid.
* Wet: the grass and the ground have a low Roughness, so lit per pixel the moon
  shines on them (needles not: they'd look like snow). Per vertex there are no highlights; the textures are dark.
* Leaves, needles and blades are cut out (Alpha Clip), not see-through (Blend).
"""
import math
import pathlib
import re

import bpy
import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[1]
MESHES = ROOT / "assets/Meshes/Outside"
TEXTURES = ROOT / "assets/Textures/Outside"
LEVEL = ROOT / "assets/levels/Apartment.level.ron"
SIZE = 256  # texels a side

# In the engine's metres: the house's outer wall, where the ground starts.
WALL = 5.1
LEFT, RIGHT, FAR = -34.0, 30.0, 50.0
FINE_UNTIL = 21.1  # half-metre squares up to here, metres beyond
GROUND = -0.3  # below the flat's floor
WOODS_FROM, WOODS_TO = 9.5, 44.0
TRIES, SPACING, CLUMPS = 6000, 2.4, 2600
# Grass only where it's seen from the window (no further to the sides).
GRASS_LEFT, GRASS_RIGHT = -22.0, 16.0
# How far a crown may reach into the moon's way, in metres.
EDGE = 0.25

bpy.ops.wm.read_factory_settings(use_empty=True)
MESHES.mkdir(parents=True, exist_ok=True)
TEXTURES.mkdir(parents=True, exist_ok=True)
random = np.random.default_rng(122)


def blender(x, y, z):
    """The engine's place (Y up, the window looking to +Z) in Blender's."""
    return (x, -z, y)


# ---------------------------------------------------------------------------
# Where the moon is: read from the level, worked out as the engine does
# (`render/time_of_day.rs`, `Sky::disc_dir`)
# ---------------------------------------------------------------------------

level = LEVEL.read_text()
sky = re.search(r"kind: Sky\(\(time: Some\(([\d.]+)\).*?disc_direction: ([-\d.]+), disc_height: ([-\d.]+)", level)
START, DIRECTION, HEIGHT = (float(v) for v in sky.groups())
UNTIL = float(re.search(r'"until": ([\d.]+)', level).group(1))


def placed(name):
    """The translation and size of a box in the level, by its name."""
    entry = level[level.index(f'name: "{name}"') :]
    at = re.search(r"translation: \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)", entry).groups()
    size = re.search(r"size: \(([-\d.]+), ([-\d.]+), ([-\d.]+)\)", entry).groups()
    return np.array([float(v) for v in at]), np.array([float(v) for v in size])


bar, bar_size = placed("Window Bar")
_, below_size = placed("Wall: Window Below")
WINDOW = [
    np.array([bar[0] + dx * below_size[0] / 2 * 0.95, bar[1] + dy * bar_size[1] / 2 * 0.95, WALL])
    for dx in (-1, 0, 1)
    for dy in (-1, 0, 1)
]


def disc(height, direction):
    h, d = math.radians(height), math.radians(direction)
    return np.array([math.cos(h) * math.sin(d), math.sin(h), -math.cos(h) * math.cos(d)])


def to_moon(hours):
    turn = math.radians((hours - 12.0) * 15.0)
    noon, west = disc(min(max(HEIGHT, 0.0), 90.0), DIRECTION), disc(0.0, DIRECTION + 90.0)
    return -(noon * math.cos(turn) + west * math.sin(turn))


hours = (START + (UNTIL - START) * np.linspace(0, 1, 17)) % 24
WAY = np.array(
    [p + d * s for d in map(to_moon, hours) for p in WINDOW for s in np.arange(0.0, 80.0, 0.25)]
)
print(f"The moon from {START:.2f} to {UNTIL:.2f}: {to_moon(START)} to {to_moon(UNTIL)}")


# ---------------------------------------------------------------------------
# Textures
# ---------------------------------------------------------------------------


def noise(cells, size=SIZE):
    """Smooth noise that repeats, 0 to 1, with `cells` bumps a side."""
    points = random.random((cells, cells))
    v, u = np.mgrid[0:size, 0:size] / size * cells
    i, j = v.astype(int), u.astype(int)
    a, b = v - i, u - j
    a, b = a * a * (3 - 2 * a), b * b * (3 - 2 * b)
    at = lambda y, x: points[y % cells, x % cells]
    return (at(i, j) * (1 - b) + at(i, j + 1) * b) * (1 - a) + (at(i + 1, j) * (1 - b) + at(i + 1, j + 1) * b) * a


def mixed(dark, light, share):
    return np.array(dark) * (1 - share[..., None]) + np.array(light) * share[..., None]


def stroke(into, value, start, end, width, wrap=True, alpha=None):
    """A line from `start` to `end` (row, column), `width` texels wide."""
    length = max(abs(end[0] - start[0]), abs(end[1] - start[1]), 1.0)
    for t in np.linspace(0.0, 1.0, int(length * 2) + 2):
        r, c = start[0] + (end[0] - start[0]) * t, start[1] + (end[1] - start[1]) * t
        half = width(t) / 2 if callable(width) else width / 2
        for dc in np.arange(-half, half + 0.01, 0.5):
            rr, cc = int(round(r)), int(round(c + dc))
            if wrap:
                rr, cc = rr % SIZE, cc % SIZE
            elif not (0 <= rr < SIZE and 0 <= cc < SIZE):
                continue
            into[rr, cc] = value
            if alpha is not None:
                alpha[rr, cc] = 1.0


def save(name, rgb, alpha=None):
    """`rgb` is SIZE x SIZE x 3, rows from the bottom; saved as a PNG beside the
    others, cut out where `alpha` is 0."""
    img = bpy.data.images.new(name, SIZE, SIZE, alpha=alpha is not None)
    pixels = np.ones((SIZE, SIZE, 4), dtype=np.float32)
    pixels[..., :3] = np.clip(rgb, 0.0, 1.0)
    if alpha is not None:
        pixels[..., 3] = alpha
    img.pixels.foreach_set(pixels.ravel())
    img.filepath_raw = str(TEXTURES / f"{name}.png")
    img.file_format = "PNG"
    img.save()
    return img


def wet_grass_ground():
    speckle = random.random((SIZE, SIZE))
    rgb = mixed([0.035, 0.055, 0.025], [0.13, 0.17, 0.07], 0.55 * noise(8) + 0.45 * speckle)
    # Short blades lying every way, and darker wet patches.
    for _ in range(900):
        r, c, a, n = random.uniform(0, SIZE), random.uniform(0, SIZE), random.uniform(0, math.pi), random.uniform(3, 9)
        shade = random.uniform(0.5, 1.4)
        stroke(rgb, np.array([0.09, 0.14, 0.05]) * shade, (r, c), (r + n * math.sin(a), c + n * math.cos(a)), 1)
    return rgb * (0.65 + 0.35 * noise(5))[..., None]


def forest_floor():
    rgb = mixed([0.045, 0.03, 0.02], [0.14, 0.09, 0.05], 0.6 * noise(10) + 0.4 * random.random((SIZE, SIZE)))
    # Fallen needles, and a few old leaves.
    for _ in range(1400):
        r, c, a, n = random.uniform(0, SIZE), random.uniform(0, SIZE), random.uniform(0, math.pi), random.uniform(4, 10)
        colour = np.array([0.20, 0.12, 0.06]) * random.uniform(0.4, 1.2)
        stroke(rgb, colour, (r, c), (r + n * math.sin(a), c + n * math.cos(a)), 1)
    v, u = np.mgrid[0:SIZE, 0:SIZE]
    for _ in range(40):
        cv, cu, a = random.uniform(0, SIZE), random.uniform(0, SIZE), random.uniform(0, math.pi)
        dv, du = (v - cv + SIZE / 2) % SIZE - SIZE / 2, (u - cu + SIZE / 2) % SIZE - SIZE / 2
        along, across = du * math.cos(a) + dv * math.sin(a), dv * math.cos(a) - du * math.sin(a)
        rgb[(along / 7) ** 2 + (across / 3.5) ** 2 < 1] = np.array([0.17, 0.10, 0.04]) * random.uniform(0.6, 1.1)
    return rgb


def mud():
    rgb = mixed([0.025, 0.02, 0.016], [0.085, 0.065, 0.05], 0.7 * noise(6) + 0.3 * noise(24))
    # A few small stones.
    v, u = np.mgrid[0:SIZE, 0:SIZE]
    for _ in range(25):
        cv, cu, r = random.uniform(0, SIZE), random.uniform(0, SIZE), random.uniform(2, 5)
        dv, du = (v - cv + SIZE / 2) % SIZE - SIZE / 2, (u - cu + SIZE / 2) % SIZE - SIZE / 2
        rgb[du**2 + dv**2 < r * r] = np.array([0.16, 0.15, 0.14]) * random.uniform(0.5, 1.0)
    return rgb


def grass_blades():
    """Thin blades, one to three texels wide, darker at the foot."""
    rgb, alpha = np.zeros((SIZE, SIZE, 3)), np.zeros((SIZE, SIZE))
    for _ in range(46):
        foot, lean, tall = random.uniform(16, SIZE - 16), random.uniform(-40, 40), random.uniform(110, SIZE - 6)
        colour = np.array(random.choice([[0.10, 0.17, 0.06], [0.14, 0.21, 0.08], [0.12, 0.16, 0.08], [0.17, 0.20, 0.09]]))
        for row in range(int(tall)):
            up = row / tall
            middle, half = foot + lean * up * up, 1.6 * (1 - up) + 0.3
            c0, c1 = max(0, round(middle - half)), min(SIZE, round(middle + half) + 1)
            if c1 <= c0:
                continue
            rgb[row, c0:c1] = colour * (0.45 + 0.75 * up)
            alpha[row, c0:c1] = 1
    return rgb, alpha


def spruce_branch():
    """A branch seen from above: its twig from the trunk (left) to the tip
    (right), needles on both sides, widest in the middle."""
    rgb, alpha = np.zeros((SIZE, SIZE, 3)), np.zeros((SIZE, SIZE))
    twig = np.array([0.09, 0.06, 0.04])
    mid = SIZE / 2

    def needles(start, end, spread):
        length = math.dist(start, end)
        for t in np.linspace(0, 1, int(length / 2.2)):
            r, c = start[0] + (end[0] - start[0]) * t, start[1] + (end[1] - start[1]) * t
            reach = spread * math.sin(math.pi * min(1.0, 0.15 + t)) + 3
            for side in (-1, 1):
                a = math.atan2(end[0] - start[0], end[1] - start[1]) + side * random.uniform(0.7, 1.2)
                n = reach * random.uniform(0.6, 1.0)
                shade = random.uniform(0.6, 1.3)
                stroke(rgb, np.array([0.035, 0.07, 0.045]) * shade, (r, c), (r + n * math.sin(a), c + n * math.cos(a)), 1.2, wrap=False, alpha=alpha)
        stroke(rgb, twig, start, end, 2, wrap=False, alpha=alpha)

    tip = (mid + random.uniform(-6, 6), SIZE - 8)
    # Side twigs first, so the main one is drawn over them; shorter towards the tip.
    for k in range(16):
        t = 0.08 + 0.8 * k / 15
        start = (mid + (tip[0] - mid) * t, 2 + (tip[1] - 2) * t)
        side = 1 if k % 2 else -1
        reach = (1.0 - 0.6 * t) * random.uniform(70, 100)
        a = random.uniform(0.5, 0.9)
        end = (start[0] + side * reach * math.sin(a), start[1] + reach * math.cos(a))
        needles(start, end, 13)
    needles((mid, 2), tip, 18)
    return rgb, alpha


def alder_leaves():
    rgb, alpha = np.zeros((SIZE, SIZE, 3)), np.zeros((SIZE, SIZE))
    y, x = np.mgrid[0:SIZE, 0:SIZE]
    for _ in range(150):
        cx, cy = random.uniform(16, SIZE - 16, 2)
        a, length = random.uniform(0, math.pi), random.uniform(10, 16)
        along, across = (x - cx) * math.cos(a) + (y - cy) * math.sin(a), (y - cy) * math.cos(a) - (x - cx) * math.sin(a)
        leaf = (along / length) ** 2 + (across / (length * 0.55)) ** 2 < 1
        colour = np.array(random.choice([[0.06, 0.12, 0.05], [0.09, 0.15, 0.06], [0.07, 0.10, 0.05]]))
        rgb[leaf] = colour * (1.0 + 0.3 * (across[leaf] / length))[:, None]
        alpha[leaf] = 1
    return rgb, alpha


def bark():
    v, u = np.mgrid[0:SIZE, 0:SIZE]
    ridges = 0.5 + 0.5 * np.sin(u / SIZE * 2 * math.pi * 9 + 3 * noise(4) * 2 * math.pi)
    return mixed([0.03, 0.025, 0.022], [0.12, 0.10, 0.09], 0.5 * ridges + 0.3 * noise(16) + 0.2 * random.random((SIZE, SIZE)))


IMAGES = {
    "wet_grass_ground": save("wet_grass_ground", wet_grass_ground()),
    "forest_floor": save("forest_floor", forest_floor()),
    "mud": save("mud", mud()),
    "wet_grass": save("wet_grass", *grass_blades()),
    "spruce_branch": save("spruce_branch", *spruce_branch()),
    "alder_leaves": save("alder_leaves", *alder_leaves()),
    "bark": save("bark", bark()),
}


# ---------------------------------------------------------------------------
# Materials
# ---------------------------------------------------------------------------


def picture(nodes, img):
    node = nodes.new("ShaderNodeTexImage")
    node.image, node.interpolation = img, "Closest"
    return node


def material(name, image, roughness, cut_out=False):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    node, surface = picture(nodes, IMAGES[image]), nodes["Principled BSDF"]
    links.new(node.outputs["Color"], surface.inputs["Base Color"])
    surface.inputs["Roughness"].default_value = roughness
    if cut_out:
        # What the exporter writes as a cut-out (Alpha Clip): alpha rounded.
        clip = nodes.new("ShaderNodeMath")
        clip.operation = "ROUND"
        links.new(node.outputs["Alpha"], clip.inputs[0])
        links.new(clip.outputs[0], surface.inputs["Alpha"])
    return mat


def ground_material():
    """Wet grass with the forest floor and mud mixed over it by the Color Attribute,
    so Blender shows about what the engine will. The exporter writes only the first
    image (the grass) as its texture, and the Color Attribute."""
    mat = bpy.data.materials.new("Wet Ground")
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    colors = nodes.new("ShaderNodeVertexColor")
    colors.layer_name = "Ground"
    split = nodes.new("ShaderNodeSeparateColor")
    links.new(colors.outputs["Color"], split.inputs["Color"])
    below = picture(nodes, IMAGES["wet_grass_ground"]).outputs["Color"]
    for channel, name in enumerate(("forest_floor", "mud")):
        mix = nodes.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        links.new(split.outputs[channel], mix.inputs[0])
        links.new(below, mix.inputs[6])
        links.new(picture(nodes, IMAGES[name]).outputs["Color"], mix.inputs[7])
        below = mix.outputs[2]
    links.new(below, nodes["Principled BSDF"].inputs["Base Color"])
    nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.45
    return mat


# ---------------------------------------------------------------------------
# Meshes
# ---------------------------------------------------------------------------


def new_object(name, quads, materials, uvs=None):
    """`quads`: four corners (Blender's) and a material's number; `uvs` four each,
    else the whole texture on each."""
    mesh = bpy.data.meshes.new(name)
    corners = [corner for quad, _ in quads for corner in quad]
    mesh.from_pydata(corners, [], [tuple(range(i * 4, i * 4 + 4)) for i in range(len(quads))])
    layer = mesh.uv_layers.new(name="UVMap")
    for i, loop in enumerate(layer.data):
        loop.uv = uvs[i // 4][i % 4] if uvs else [(0, 0), (1, 0), (1, 1), (0, 1)][i % 4]
    for mat in materials:
        mesh.materials.append(mat)
    mesh.polygons.foreach_set("material_index", [mat for _, mat in quads])
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def linked_copy(obj, at, scale):
    copy = obj.copy()
    bpy.context.collection.objects.link(copy)
    copy.location = blender(*at)
    copy.rotation_euler = (0, 0, random.uniform(0, 2 * math.pi))
    copy.scale = (scale,) * 3
    return copy


def export(name, objects):
    bpy.ops.object.select_all(action="DESELECT")
    for obj in objects:
        obj.select_set(True)
    bpy.ops.export_scene.gltf(filepath=str(MESHES / f"{name}.glb"), export_format="GLB", use_selection=True)


# Ground: a few low bumps, wetter (mud) along the wall and in puddles.
bumps = [(random.uniform(LEFT, RIGHT), random.uniform(WALL, FAR), random.uniform(2, 5), random.uniform(-0.12, 0.15)) for _ in range(70)]
puddles = [(-6.0, 7.2, 1.3), (1.5, 8.4, 0.9), (-11.0, 6.6, 1.0), (-3.4, 13.0, 1.1), (6.5, 11.0, 1.2)]


def height(x, z):
    y = GROUND + sum(h * math.exp(-((x - bx) ** 2 + (z - bz) ** 2) / (r * r)) for bx, bz, r, h in bumps)
    # Flat by the house.
    return GROUND + (y - GROUND) * min(1.0, max(0.0, (z - WALL) / 3.0))


TREE_PLACES = []  # (x, z, kind, scale), filled below
# The moon's way seen from above: between these directions from the window's middle
# (degrees from +Z towards +X).
WAY_FROM, WAY_TO = sorted(math.degrees(math.atan2(d[0], d[2])) for d in (to_moon(START), to_moon(UNTIL)))


def clearing(x, z):
    """1 in the moon's way, where grass grows on into the wood, fading to 0 by its
    sides."""
    out = math.hypot(x - bar[0], z - WALL)
    turn = math.degrees(math.atan2(x - bar[0], z - WALL))
    widen = math.degrees(math.atan2(below_size[0] / 2 + 1.0, max(out, 0.1)))
    off = max(WAY_FROM - turn, turn - WAY_TO, 0.0)
    return min(1.0, max(0.0, 1.0 - (off - widen) / 4.0))


def paint(x, z):
    """Red: the forest floor, under and among trees; green: mud."""
    edge = WOODS_FROM - 1.5 + 1.2 * math.sin(x * 0.45) + 0.8 * math.sin(x * 1.3 + 2.0)
    floor = min(1.0, max(0.0, (z - edge) / 2.5))
    near = min((math.hypot(x - tx, z - tz) for tx, tz, _, _ in TREE_PLACES), default=99.0)
    floor = max(floor * (1.0 - clearing(x, z)), min(1.0, max(0.0, 1.6 - near / 1.8)))
    wet = max([min(1.0, max(0.0, 1.5 - math.hypot(x - px, z - pz) / r)) for px, pz, r in puddles])
    wet = max(wet, min(1.0, max(0.0, 1.0 - (z - WALL) / 0.6)) * 0.8)
    return (floor * (1 - wet), wet, 0.0, 1.0)


def ground_chunk(name, x0, x1, z0, z1, step, coarse_after=None):
    """Squares of `step` metres. With `coarse_after`, the last row's corners
    between those of metre squares are on the line between them, so the edge
    meets the next chunk's without a crack."""
    nx, nz = round((x1 - x0) / step), round((z1 - z0) / step)
    xs, zs = x0 + np.arange(nx + 1) * step, z0 + np.arange(nz + 1) * step
    heights = np.array([[height(x, z) for x in xs] for z in zs])
    if coarse_after is not None:
        for i in range(1, nx, 2):
            heights[-1, i] = (heights[-1, i - 1] + heights[-1, i + 1]) / 2
    mesh = bpy.data.meshes.new(name)
    verts = [blender(x, heights[j, i], z) for j, z in enumerate(zs) for i, x in enumerate(xs)]
    faces = [(j * (nx + 1) + i, j * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i) for j in range(nz) for i in range(nx)]
    # Blender's faces look up when they go round anticlockwise seen from above.
    faces = [tuple(reversed(f)) for f in faces]
    mesh.from_pydata(verts, [], faces)
    uv = mesh.uv_layers.new(name="UVMap")
    for loop in mesh.loops:
        co = mesh.vertices[loop.vertex_index].co
        uv.data[loop.index].uv = (co.x / 2.0, co.y / 2.0)
    colors = mesh.color_attributes.new("Ground", "BYTE_COLOR", "POINT")
    for color, vertex in zip(colors.data, mesh.vertices):
        color.color = paint(vertex.co.x, -vertex.co.y)
    mesh.materials.append(GROUND_MAT)
    for polygon in mesh.polygons:
        polygon.use_smooth = True
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


# ---------------------------------------------------------------------------
# Trees, placed first so the ground is painted under them
# ---------------------------------------------------------------------------

SPRUCE_HEIGHT, SPRUCE_WIDTH, CROWN_FROM = 10.0, 2.4, 1.1
ALDER_TOP, ALDER_MIDDLE, ALDER_RADII = 8.0, 5.3, (2.3, 2.6)


def crown_reaches(kind, scale, x, z, points):
    """How far each point is inside the tree (crown or trunk), in metres; less than
    0 outside."""
    dx, dz, y = points[:, 0] - x, points[:, 2] - z, points[:, 1] - height(x, z)
    out = np.hypot(dx, dz)
    trunk = np.where((y > 0) & (y < (SPRUCE_HEIGHT if kind == "Spruce" else ALDER_MIDDLE) * scale), 0.3 - out, -99.0)
    if kind == "Spruce":
        low, top = CROWN_FROM * scale, SPRUCE_HEIGHT * scale
        # As far as its branches reach (`spruce`), with their width and a little more.
        radius = scale * (1.1 * SPRUCE_WIDTH * np.clip((top - y) / (top - low), 0, 1) ** 0.9 + 0.45)
        inside = np.where((y > low) & (y < top), radius - out, -99.0)
    else:
        # Leaves are cards up to 0.75 m from their middle (`alder`).
        rx, ry = (ALDER_RADII[0] + 0.8) * scale, (ALDER_RADII[1] + 0.8) * scale
        middle = ALDER_MIDDLE * scale
        # Roughly how far inside the ellipsoid, in metres.
        inside = (1.0 - np.sqrt((out / rx) ** 2 + ((y - middle) / ry) ** 2)) * rx
    return np.maximum(trunk, inside)


gap = 0
# Darts thrown until the wood is about as full as it gets with trees SPACING apart.
for _ in range(TRIES):
    x, z = random.uniform(LEFT + 1, RIGHT - 1), random.uniform(WOODS_FROM, WOODS_TO)
    if any((x - tx) ** 2 + (z - tz) ** 2 < SPACING**2 for tx, tz, _, _ in TREE_PLACES):
        continue
    kind = "Alder" if random.random() < 0.38 else "Spruce"
    scale = random.uniform(0.8, 1.3)
    near = WAY[np.abs(WAY[:, 0] - x) + np.abs(WAY[:, 2] - z) < 9.0]
    if len(near) and crown_reaches(kind, scale, x, z, near).max() > EDGE:
        gap += 1
        continue
    TREE_PLACES.append((x, z, kind, scale))
kinds = [kind for _, _, kind, _ in TREE_PLACES]
print(f"{kinds.count('Spruce')} spruces and {kinds.count('Alder')} alders; {gap} left out of the moon's way")
assert min(kinds.count("Spruce"), kinds.count("Alder")) >= 50, "50 or more of each, to be drawn together"

bark_mat = material("Bark", "bark", 0.6)


def trunk_quads(top, foot_radius, top_radius, sides=8):
    quads, uvs = [], []
    for i in range(sides):
        a, b = (2 * math.pi * k / sides for k in (i, i + 1))
        ring = lambda t, r, z: (r * math.cos(t), r * math.sin(t), z)
        quads.append(([ring(a, foot_radius, -0.3), ring(b, foot_radius, -0.3), ring(b, top_radius, top), ring(a, top_radius, top)], 0))
        u0, u1 = 2 * i / sides, 2 * (i + 1) / sides
        uvs.append([(u0, 0), (u1, 0), (u1, top / 2), (u0, top / 2)])
    return quads, uvs


def spruce():
    # The trunk ends inside the topmost branches, which make its point.
    quads, uvs = trunk_quads(SPRUCE_HEIGHT - 0.6, 0.24, 0.04)
    z = CROWN_FROM
    while z < SPRUCE_HEIGHT - 0.4:
        reach = SPRUCE_WIDTH * ((SPRUCE_HEIGHT - z) / (SPRUCE_HEIGHT - CROWN_FROM)) ** 0.9 + 0.3
        turn = random.uniform(0, 2 * math.pi)
        for k in range(7):
            a = turn + 2 * math.pi * k / 7 + random.uniform(-0.2, 0.2)
            out, side = np.array([math.cos(a), math.sin(a), 0.0]), np.array([-math.sin(a), math.cos(a), 0.0])
            length = reach * random.uniform(0.85, 1.1)
            start = np.array([0.0, 0.0, z]) + out * 0.05
            # Drooping, and turned a little about itself.
            tip = start + out * length + np.array([0, 0, -0.3 * length])
            width = min(1.2, max(0.4, 0.6 * length))
            side = side * math.cos(0.3) + np.array([0, 0, 1.0]) * math.sin(0.3) * random.choice([-1, 1])
            corners = [start - side * width * 0.2, tip - side * width / 2, tip + side * width / 2, start + side * width * 0.2]
            quads.append(([tuple(c) for c in corners], 1))
            uvs.append([(0, 0.4), (1, 0), (1, 1), (0, 0.6)])
        z += random.uniform(0.38, 0.5)
    return new_object("Spruce", quads, [bark_mat, material("Needles", "spruce_branch", 0.8, cut_out=True)], uvs)


def alder():
    quads, uvs = trunk_quads(ALDER_MIDDLE + 0.5, 0.2, 0.08)
    # A few boughs, then leaves in the crown.
    for _ in range(150):
        out = random.normal(size=3)
        out /= np.linalg.norm(out)
        middle = np.array([0, 0, ALDER_MIDDLE]) + out * np.array([ALDER_RADII[0], ALDER_RADII[0], ALDER_RADII[1]]) * random.uniform(0.4, 1.0)
        side = np.cross(out, random.normal(size=3))
        side /= np.linalg.norm(side)
        up = np.cross(out, side)
        s = random.uniform(0.45, 0.75)
        quads.append(([tuple(middle + (u * side + v * up) * s) for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1))], 1))
        uvs.append([(0, 0), (1, 0), (1, 1), (0, 1)])
    return new_object("Alder", quads, [bark_mat, material("Alder Leaves", "alder_leaves", 0.55, cut_out=True)], uvs)


trees = {"Spruce": spruce(), "Alder": alder()}
placed_trees = [linked_copy(trees[kind], (x, height(x, z), z), scale) for x, z, kind, scale in TREE_PLACES]
for tree in trees.values():
    bpy.data.objects.remove(tree)
export("woods_trees", placed_trees)
bpy.ops.object.select_all(action="SELECT")
bpy.ops.object.delete()

# ---------------------------------------------------------------------------
# Ground and grass
# ---------------------------------------------------------------------------

GROUND_MAT = ground_material()
chunks = []
for x0 in np.arange(LEFT, RIGHT, 8.0):
    chunks.append(ground_chunk(f"Ground Near {len(chunks) + 1}", x0, x0 + 8.0, WALL, FINE_UNTIL, 0.5, coarse_after=True))
for x0 in np.arange(LEFT, RIGHT, 16.0):
    for z0 in np.arange(FINE_UNTIL, FAR, 16.0):
        chunks.append(ground_chunk(f"Ground Far {len(chunks) + 1}", x0, x0 + 16.0, z0, min(z0 + 16.0, FAR + 0.1), 1.0))

quads = []
for turn in range(3):
    a = math.pi * turn / 3
    x, y = 0.35 * math.cos(a), 0.35 * math.sin(a)
    quads.append(([(-x, -y, -0.04), (x, y, -0.04), (x, y, 0.5), (-x, -y, 0.5)], 0))
grass = new_object("Grass", quads, [material("Wet Grass", "wet_grass", 0.35, cut_out=True)])


def grass_here(x, z):
    """How much grass grows here, 0 to 1: thick by the house, thin among trees,
    and along the moon's way into the wood."""
    floor, wet, _, _ = paint(x, z)
    return (1.0 - floor) * (1.0 - 0.7 * wet) * (1.0 if -16 < x < 10 else 0.5) + 0.06


places = []
while len(places) < CLUMPS:
    x, z = random.uniform(GRASS_LEFT, GRASS_RIGHT), WALL + 0.2 + (FINE_UNTIL - WALL) * random.uniform(0, 1) ** 1.4
    if random.random() < grass_here(x, z):
        places.append((x, height(x, z), z))
clumps = [linked_copy(grass, at, random.uniform(0.7, 1.3)) for at in places]
export("woods_ground", chunks + clumps)
print(f"Made {MESHES} ({len(chunks)} chunks of ground, {len(clumps)} clumps of grass) and {TEXTURES}")
