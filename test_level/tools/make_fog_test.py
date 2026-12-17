"""Makes the level FogTest: a dark hall at night with volumetric fog, to check
how light shows in it per pixel. The moon through a window (bars cut its shaft),
a spot lamp over a box, a tube light behind a post, a lamp behind a cut-out
fence, a lamp whose shadows are off, a pane of glass, glowing dust, an open door
with the sky behind it, and a screen with a camera's picture. The Apartment has
no such fog yet.

    python test_level/tools/make_fog_test.py [--density D] [--brightness B] [--scattering S]
        [--distance M] [--distance-fog] [--sun] [--sun-glow G] [--volume]

`--density 0` leaves the fog out, `--distance-fog` turns the level's own fog on
too, `--sun` makes it day, `--volume` puts the fog in an Effect Volume over half
the hall instead of in the whole level, `--sun-glow` is how much the sun or
moon shows in it.

Writes `assets/cutout_test/` (the fence, make_cutout_test.py's) and
`assets/levels/FogTest.level.ron`, not kept in git. The level is lit per pixel
whatever the project says. Open it in the editor, or:

    cargo run -p test_level --bin apartment-editor --
        --level test_level/assets/levels/FogTest.level.ron --camera 0,1.7,3.6,0,-4 --screenshot screenshots/fog.png
"""
import argparse
import json
import math

import make_cutout_test as cutout

LEVEL = cutout.ROOT / "assets/levels/FogTest.level.ron"
PLASTER, WOOD, GRASS = (0.8, 0.78, 0.72, 1.0), (0.5, 0.38, 0.26, 1.0), (0.3, 0.36, 0.26, 1.0)
UPRIGHT = (0.0, 0.0, 0.0, 1.0)
DOWN = (-math.sqrt(0.5), 0.0, 0.0, math.sqrt(0.5))

box = cutout.shape


def thing(name, at, kind, rotation=UPRIGHT):
    return f"""        (
            name: "{name}",
            transform: (translation: {at}, rotation: {rotation}, scale: (1.0, 1.0, 1.0)),
            kind: {kind},
        ),
"""


def hall():
    """8 x 3 x 8 m around the middle: a window in its left wall, an open door in
    its back one."""
    t = 0.2
    bars = "".join(box(f"Window Bar {i}", (0.06, 1.4, 0.06), (-4.0, 1.7, -1.0 + 0.4 * i), WOOD) for i in range(1, 5))
    return (
        box("Hall Floor", (8.0, 0.1, 8.0), (0.0, -0.05, 0.0), WOOD)
        + box("Hall Roof", (8.4, t, 8.4), (0.0, 3.1, 0.0), PLASTER)
        + box("Hall Right", (t, 3.0, 8.0), (4.0, 1.5, 0.0), PLASTER)
        + box("Hall Front", (8.0, 3.0, t), (0.0, 1.5, 4.0), PLASTER)
        + box("Hall Back Left", (4.6, 3.0, t), (-1.7, 1.5, -4.0), PLASTER)
        + box("Hall Back Right", (1.8, 3.0, t), (3.1, 1.5, -4.0), PLASTER)
        + box("Hall Over Door", (1.6, 0.8, t), (1.4, 2.6, -4.0), PLASTER)
        + box("Hall Left Back", (t, 3.0, 3.0), (-4.0, 1.5, -2.5), PLASTER)
        + box("Hall Left Front", (t, 3.0, 3.0), (-4.0, 1.5, 2.5), PLASTER)
        + box("Hall Under Window", (t, 1.0, 2.0), (-4.0, 0.5, 0.0), PLASTER)
        + box("Hall Over Window", (t, 0.6, 2.0), (-4.0, 2.7, 0.0), PLASTER)
        + bars
        + box("Post", (0.25, 3.0, 0.25), (-0.6, 1.5, -2.2), PLASTER)
        + box("Box", (0.5, 0.5, 0.5), (2.4, 0.9, 0.6), PLASTER)
    )


def lights():
    point = "PointLight(color: {}, intensity: {}, range: {}, mode: Dynamic, length: {}, shadows: {})"
    return (
        thing("Spot Lamp", (2.4, 2.8, 0.6), "SpotLight(color: (1.0, 0.55, 0.25), intensity: 5.0, range: 6.0, angle: 28.0, mode: Dynamic, shadows: true)", DOWN)
        + thing("Tube", (-0.6, 2.7, -3.2), point.format("(0.6, 0.9, 1.0)", 1.2, 7.0, 1.6, "true"))
        + thing("Fence Lamp", (-2.6, 0.9, -3.4), point.format("(1.0, 0.8, 0.5)", 1.5, 5.0, 0.0, "true"))
        + thing("Lamp Without Shadows", (3.5, 1.0, -2.6), point.format("(0.9, 0.2, 0.2)", 0.8, 3.0, 0.0, "false"))
    )


def seen_through():
    dust = "rate: 60.0, life: (3.0, 5.0), area: (2.0, 1.5, 2.0), speed: (0.0, 0.1, 0.0), size: (0.02, 0.03), color: (1.0, 0.9, 0.6, 0.9), glow: true, add: true"
    return (
        thing("Glass", (0.9, 1.2, 1.4), "Primitive(shape: Cuboid(size: (0.9, 1.4, 0.03)), color: (0.5, 0.8, 0.9, 0.35), texture: None)")
        + thing("Dust", (-1.8, 1.4, 0.4), f"Particles(({dust}))")
    )


def camera():
    turn = math.radians(-35.0) / 2
    lens = thing("Hall Camera", (-3.4, 2.5, 3.4), "Camera((fov: 70.0, width: 192, far: 80.0))", (0.0, math.sin(turn), 0.0, math.cos(turn)))
    screen = thing("Screen", (3.3, 0.5, -1.4), 'Tv(video: None, camera: Some("Hall Camera"))').replace("(1.0, 1.0, 1.0)", "(0.6, 0.6, 0.6)")
    return lens + screen


def main():
    arguments = argparse.ArgumentParser()
    arguments.add_argument("--density", type=float, default=0.08)
    arguments.add_argument("--brightness", type=float)
    arguments.add_argument("--scattering", type=float)
    arguments.add_argument("--distance", type=float)
    arguments.add_argument("--distance-fog", action="store_true")
    arguments.add_argument("--sun", action="store_true")
    arguments.add_argument("--sun-glow", type=float, default=20.0)
    arguments.add_argument("--volume", action="store_true")
    options = arguments.parse_args()
    cutout.OUT.mkdir(parents=True, exist_ok=True)
    (cutout.OUT / "fence.gltf").write_text(json.dumps(cutout.fence_gltf(cutout.fence_texture())))
    names = {"volumetric_fog": options.density, "fog_brightness": options.brightness, "fog_scattering": options.scattering, "fog_distance": options.distance}
    picture = "(" + ", ".join(f"{name}: Some({value})" for name, value in names.items() if value is not None) + ")"
    objects = box("Ground", (80.0, 0.1, 80.0), (0.0, -0.15, 0.0), GRASS) + hall() + lights() + seen_through() + camera()
    objects += cutout.fence("Fence", -2.6, True).replace("(-2.6, 0.0, 0.0)", "(-2.6, 0.0, -2.7)")
    day = "top: (0.20, 0.42, 0.75), horizon: (0.70, 0.80, 0.88), ground: (0.30, 0.30, 0.28), stars: 0.0"
    night = "top: (0.01, 0.02, 0.06), horizon: (0.06, 0.08, 0.16), ground: (0.02, 0.02, 0.04), stars: 1.0"
    objects += thing("Sky", (0.0, 0.0, 0.0), f"Sky(({day if options.sun else night}))")
    if options.volume:
        objects += thing("Mist", (-2.0, 1.5, 0.0), f"PostProcessVolume((size: (4.0, 3.0, 8.0), blend_radius: 1.0, picture: {picture}))")
    LEVEL.write_text(f"""(
    name: "FogTest",
    environment: (
        ambient_color: (0.6, 0.7, 0.9),
        ambient_intensity: 0.15,
        sun_direction: (0.8, -0.55, -0.15),
        sun_color: {(1.0, 0.95, 0.85) if options.sun else (0.6, 0.75, 1.0)},
        sun_intensity: {1.2 if options.sun else 0.3},
        sun_fog_glow: {options.sun_glow},
        fog_enabled: {str(options.distance_fog).lower()},
        fog_color: (0.10, 0.12, 0.18),
        fog_start: 3.0,
        fog_end: 25.0,
        color_levels: 31.0,
        dither: true,
        lighting_method: Some(PerPixel),
        picture: {"()" if options.volume else picture},
    ),
    objects: [
{objects}    ],
)
""")
    print(f"wrote {LEVEL}")


if __name__ == "__main__":
    main()
