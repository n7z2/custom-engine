"""Convert Mixamo FBX files into one .glb with named animation clips.

Usage (Blender 4.x, headless):

    blender --background --python tools/blender/mixamo_to_glb.py -- \
        character.fbx  idle.fbx run.fbx jump.fbx  -o assets/Characters/character.glb

* The first FBX is the character (download it from Mixamo "With Skin").
* Every following FBX is an animation (download "Without Skin" to keep files
  small). Each becomes a clip named after its file: "idle", "run", "jump".
* The engine loads them with `AnimatedModel` and lists them in the editor's
  Details panel, where they can be played or baked into the Sequencer.

Tip: tick "In Place" on Mixamo for locomotion clips; the character controller
moves the root itself.
"""

import os
import sys

import bpy


def parse_args():
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    out = None
    if "-o" in argv:
        i = argv.index("-o")
        out = argv[i + 1]
        argv = argv[:i] + argv[i + 2 :]
    if not argv or not out:
        raise SystemExit("usage: ... -- character.fbx [anim.fbx ...] -o out.glb")
    return argv[0], argv[1:], out


def import_fbx(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.fbx(filepath=path, automatic_bone_orientation=False)
    return [o for o in bpy.data.objects if o not in before]


def find_armature(objects):
    for o in objects:
        if o.type == "ARMATURE":
            return o
    return None


def main():
    character_path, anim_paths, out_path = parse_args()
    bpy.ops.wm.read_factory_settings(use_empty=True)

    character_objects = import_fbx(character_path)
    armature = find_armature(character_objects)
    if armature is None:
        raise SystemExit(f"No armature found in {character_path}")

    # The character file may carry its own (T-pose) action; keep it if it's
    # the only one, otherwise drop it.
    if armature.animation_data and armature.animation_data.action and anim_paths:
        bpy.data.actions.remove(armature.animation_data.action)

    armature.animation_data_create()
    for path in anim_paths:
        clip_name = os.path.splitext(os.path.basename(path))[0]
        new_objects = import_fbx(path)
        src = find_armature(new_objects)
        if src is None or src.animation_data is None or src.animation_data.action is None:
            print(f"!! {path}: no animation found, skipped")
        else:
            action = src.animation_data.action
            action.name = clip_name
            action.use_fake_user = True
            # Push to an NLA track so the glTF exporter picks it up by name.
            track = armature.animation_data.nla_tracks.new()
            track.name = clip_name
            track.strips.new(clip_name, int(action.frame_range[0]), action)
            print(f"-- added clip '{clip_name}'")
        for o in new_objects:
            bpy.data.objects.remove(o, do_unlink=True)

    armature.animation_data.action = None
    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=out_path,
        export_format="GLB",
        export_animations=True,
        export_animation_mode="ACTIONS",
        export_skins=True,
        export_yup=True,
        export_apply=False,
    )
    print(f"== wrote {out_path}")


main()
