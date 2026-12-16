"""Makes the level SunTest: daylight outdoors, to check the sun's shadows. A
room with a door and a window the sun shines in through, a cut-out fence, a
row of posts going off to 110 m (how far the shadows reach), a spot lamp in a
closed shed (its shadow map is kept beside the sun's). The Apartment has no sun
yet.

    python test_level/tools/make_sun_test.py [--time HOURS] [--fog] [--clouds]

`--time 18.5` gives the sky that time of day (the sun, moon, colours, light and
fog follow it; at 12 the sun is where it is without), `--fog` turns the fog on,
`--clouds` adds clouds.

Writes `assets/cutout_test/` (the fence, make_cutout_test.py's) and
`assets/levels/SunTest.level.ron`, not kept in git. Open the level in the
editor, per pixel (View Mode > Lighting Method), or:

    cargo run -p test_level --bin apartment-editor -- --lighting per-pixel
        --level test_level/assets/levels/SunTest.level.ron --camera 0,2.2,9,0,-8 --screenshot screenshots/sun.png
"""
import argparse
import json
import math

import make_cutout_test as cutout

LEVEL = cutout.ROOT / "assets/levels/SunTest.level.ron"
SUN = (0.8, -0.7, -0.5)  # the way its light goes
PLASTER, WOOD, GRASS = (0.85, 0.82, 0.75, 1.0), (0.6, 0.45, 0.3, 1.0), (0.45, 0.55, 0.35, 1.0)

box = cutout.shape


def room():
    """4 x 3 x 2.5 m at x = 3, open door towards +Z, a window towards -X (the
    sun's side)."""
    x, t = 3.0, 0.15
    return (
        box("Room Floor", (4.0, 0.1, 3.0), (x, 0.0, 0.0), WOOD)
        + box("Room Roof", (4.4, t, 3.4), (x, 2.55, 0.0), WOOD)
        + box("Room Back", (4.0, 2.5, t), (x, 1.25, -1.5), PLASTER)
        + box("Room Right", (t, 2.5, 3.0), (x + 2.0, 1.25, 0.0), PLASTER)
        + box("Room Front Left", (1.0, 2.5, t), (x - 1.5, 1.25, 1.5), PLASTER)
        + box("Room Front Right", (1.8, 2.5, t), (x + 1.1, 1.25, 1.5), PLASTER)
        + box("Room Under Window", (t, 0.9, 3.0), (x - 2.0, 0.45, 0.0), PLASTER)
        + box("Room Over Window", (t, 0.5, 3.0), (x - 2.0, 2.25, 0.0), PLASTER)
        + box("Room Window Back", (t, 1.1, 0.9), (x - 2.0, 1.45, -1.05), PLASTER)
        + box("Room Window Front", (t, 1.1, 0.9), (x - 2.0, 1.45, 1.05), PLASTER)
    )


def shed():
    """Closed but for the side towards +Z, with a spot lamp over a box."""
    x = -4.0
    turn = math.sqrt(0.5)
    return (
        box("Shed Roof", (2.6, 0.15, 2.6), (x, 2.5, 0.0), WOOD)
        + box("Shed Back", (2.6, 2.5, 0.15), (x, 1.25, -1.3), PLASTER)
        + box("Shed Left", (0.15, 2.5, 2.6), (x - 1.3, 1.25, 0.0), PLASTER)
        + box("Shed Right", (0.15, 2.5, 2.6), (x + 1.3, 1.25, 0.0), PLASTER)
        + box("Shed Box", (0.5, 0.5, 0.5), (x, 0.9, -0.3), PLASTER)
        + f"""        (
            name: "Shed Lamp",
            transform: (translation: ({x}, 2.3, -0.3), rotation: ({-turn}, 0.0, 0.0, {turn}), scale: (1.0, 1.0, 1.0)),
            kind: SpotLight(color: (1.0, 0.5, 0.2), intensity: 3.0, range: 5.0, angle: 40.0, mode: Baked, shadows: true),
        ),
"""
    )


def sky(time):
    to_sun = [-c / math.dist(SUN, (0, 0, 0)) for c in SUN]
    height = math.degrees(math.asin(to_sun[1]))
    around = math.degrees(math.atan2(to_sun[0], -to_sun[2]))
    hours = "" if time is None else f"time: Some({time}), "
    return f"""        (
            name: "Sky",
            transform: (translation: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0), scale: (1.0, 1.0, 1.0)),
            kind: Sky(({hours}top: (0.20, 0.42, 0.75), horizon: (0.70, 0.80, 0.88), ground: (0.30, 0.30, 0.28), stars: 0.0,
                disc_color: (1.0, 0.96, 0.82), disc_height: {height:.2f}, disc_direction: {around:.2f})),
        ),
"""


def clouds():
    return """        (
            name: "Clouds",
            transform: (translation: (0.0, 0.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0), scale: (1.0, 1.0, 1.0)),
            kind: Clouds((color: (1.0, 0.99, 0.96), dark_color: (0.50, 0.56, 0.66))),
        ),
"""


def main():
    arguments = argparse.ArgumentParser()
    arguments.add_argument("--time", type=float)
    arguments.add_argument("--fog", action="store_true")
    arguments.add_argument("--clouds", action="store_true")
    options = arguments.parse_args()
    cutout.OUT.mkdir(parents=True, exist_ok=True)
    (cutout.OUT / "fence.gltf").write_text(json.dumps(cutout.fence_gltf(cutout.fence_texture())))
    posts = "".join(
        box(f"Post {i}", (0.4, 2.0, 0.4), (-1.5 if i % 2 else 0.5, 1.0, -5.0 * i), PLASTER) for i in range(1, 23)
    )
    objects = box("Ground", (240.0, 0.1, 240.0), (0.0, -0.05, -60.0), GRASS) + room() + shed() + posts
    objects += cutout.fence("Fence", -1.0, True) + sky(options.time)
    if options.clouds:
        objects += clouds()
    LEVEL.write_text(f"""(
    name: "SunTest",
    environment: (
        ambient_color: (0.6, 0.7, 0.9),
        ambient_intensity: 0.3,
        sun_direction: {SUN},
        sun_color: (1.0, 0.95, 0.85),
        sun_intensity: 0.9,
        fog_enabled: {str(options.fog).lower()},
        fog_color: (0.70, 0.80, 0.88),
        fog_start: 10.0,
        fog_end: 60.0,
        color_levels: 31.0,
        dither: true,
    ),
    objects: [
{objects}    ],
)
""")
    print(f"wrote {LEVEL}")


if __name__ == "__main__":
    main()
