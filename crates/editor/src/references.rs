//! Where assets are used: Unreal's referencers (the "used by" check when
//! deleting, Replace References, the Reference Viewer).
//!
//! Files refer to each other by path in quotes. Levels and prefabs use
//! the path in `assets/` (`"Meshes/sofa.glb"`, or a folder of sounds,
//! `"Sounds/Doors/Open"`); a `.gltf` uses the path from its own folder
//! (`"plaster.png"`, `"../Shared/wood.png"`). The open level and the defaults
//! of classes, written in code, are checked too.
//!
//! Objects of the level name each other by name (TV > Camera, class fields
//! naming an object): a renamed object's names follow it ([`rename_object`]).

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use ps2_engine::{
    level::{apply_object, collect_level, object_data, CurrentLevel},
    prelude::*,
};

use crate::{
    content::{after_move, file_name, join, parent},
    history::{rebuild_object, EditorHistory},
};

/// Something that uses an asset.
#[derive(Clone, Debug, PartialEq)]
pub enum Referencer {
    /// A level, prefab or model in `assets/`, and how many times.
    File { path: String, uses: usize },
    /// The level open in the editor, where it uses it differently from its
    /// file (changes not saved yet).
    OpenLevel { name: String, uses: usize },
    /// The default value of a class's field, written in its code. Replace
    /// References can't change it.
    ClassDefault { class: String, field: String },
}

impl Referencer {
    /// Replace References changes it.
    pub fn can_replace(&self) -> bool {
        !matches!(self, Self::ClassDefault { .. })
    }
}

fn is_gltf(file: &str) -> bool {
    file.to_ascii_lowercase().ends_with(".gltf")
}

/// Whether this file can name other assets.
pub fn can_refer(file: &str) -> bool {
    let name = file.to_ascii_lowercase();
    [LEVEL_EXTENSION, PREFAB_EXTENSION]
        .iter()
        .any(|ending| name.ends_with(&format!(".{ending}")))
        || is_gltf(&name)
}

/// The files in `assets/` that can name others, as paths in it.
pub fn referencing_files(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, at: &str, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = join(at, &name);
            if name.starts_with('.') {
                continue;
            }
            if entry.path().is_dir() {
                walk(&entry.path(), &path, found);
            } else if can_refer(&name) {
                found.push(path);
            }
        }
    }
    let mut found = Vec::new();
    walk(root, "", &mut found);
    found.sort();
    found
}

/// `path` as seen from `folder`: `"../Shared/wood.png"`.
pub fn relative(folder: &str, path: &str) -> String {
    let (mut from, mut to): (Vec<&str>, Vec<&str>) = (
        folder.split('/').filter(|p| !p.is_empty()).collect(),
        path.split('/').filter(|p| !p.is_empty()).collect(),
    );
    while !from.is_empty() && !to.is_empty() && from[0] == to[0] {
        from.remove(0);
        to.remove(0);
    }
    let mut parts = vec![".."; from.len()];
    parts.extend(to);
    parts.join("/")
}

/// `path` as `file` writes it, or None when it can't name it (a `.gltf`
/// doesn't name its own folder or what's above it).
fn seen_from(file: &str, path: &str) -> Option<String> {
    if !is_gltf(file) {
        return Some(path.to_owned());
    }
    let seen = relative(parent(file), path);
    (!seen.is_empty() && !seen.split('/').all(|p| p == "..")).then_some(seen)
}

/// Each way `file` may write `from`, with how it then writes `to`. Some
/// exporters write a `.gltf`'s spaces as %20: that way stays %20.
fn ways(file: &str, from: &str, to: &str) -> Vec<(String, String)> {
    let (Some(from), Some(to)) = (seen_from(file, from), seen_from(file, to)) else {
        return Vec::new();
    };
    let mut ways = vec![(from.clone(), to.clone())];
    if is_gltf(file) && from.contains(' ') {
        ways.push((from.replace(' ', "%20"), to.replace(' ', "%20")));
    }
    ways
}

/// Times the text of `file` names `path` or something inside it.
pub fn uses_in(file: &str, text: &str, path: &str) -> usize {
    ways(file, path, path)
        .iter()
        .map(|(way, _)| text.matches(&format!("\"{way}\"")).count() + text.matches(&format!("\"{way}/")).count())
        .sum()
}

/// The text of `file` with `from` (or what's inside it) named `to` instead.
pub fn retarget(file: &str, text: &str, from: &str, to: &str) -> String {
    let mut text = text.to_owned();
    for (from, to) in ways(file, from, to) {
        text = text
            .replace(&format!("\"{from}\""), &format!("\"{to}\""))
            .replace(&format!("\"{from}/"), &format!("\"{to}/"));
    }
    text
}

/// Inside `path`, or `path` itself.
pub fn is_in(item: &str, path: &str) -> bool {
    after_move(item, path, "").is_some()
}

/// Files in `assets/` that use `path` or something inside it, with how many
/// times; leaving out those inside `path`, which go with it.
pub fn referencers_on_disk(root: &Path, path: &str) -> Vec<(String, usize)> {
    referencing_files(root)
        .into_iter()
        .filter(|file| !is_in(file, path))
        .filter_map(|file| {
            let text = std::fs::read_to_string(root.join(&file)).ok()?;
            let uses = uses_in(&file, &text, path);
            (uses > 0).then_some((file, uses))
        })
        .collect()
}

/// The files to write so that what names `from` names `to`, prepared before
/// anything is touched. `.gltf` files inside `from` are left: what they name
/// beside them comes along.
pub fn retarget_on_disk(root: &Path, from: &str, to: &str) -> Result<Vec<(PathBuf, String)>, String> {
    let mut changed = Vec::new();
    for file in referencing_files(root) {
        if is_gltf(&file) && is_in(&file, from) {
            continue;
        }
        let path = root.join(&file);
        let text = std::fs::read_to_string(&path).map_err(|e| format!("Can't read {file}: {e}"))?;
        let corrected = retarget(&file, &text, from, to);
        if corrected != text {
            changed.push((path, corrected));
        }
    }
    Ok(changed)
}

/// A field's default, if it's the path of something in `path`.
fn names(value: &ron::Value, path: &str) -> bool {
    match value {
        ron::Value::String(text) => is_in(text, path),
        ron::Value::Option(Some(inner)) => names(inner, path),
        ron::Value::Seq(items) => items.iter().any(|item| names(item, path)),
        ron::Value::Map(map) => map.iter().any(|(_, item)| names(item, path)),
        _ => false,
    }
}

/// Classes whose fields name `path` (or something inside it) by default: each
/// class's name with its fields' defaults, as [`ActorRegistry`] has them.
pub fn class_defaults_using<'a>(
    classes: impl IntoIterator<Item = (&'a String, &'a [(String, ron::Value)])>,
    path: &str,
) -> Vec<Referencer> {
    let mut found = Vec::new();
    for (class, defaults) in classes {
        for (field, value) in defaults {
            if names(value, path) {
                found.push(Referencer::ClassDefault { class: class.clone(), field: field.clone() });
            }
        }
    }
    found
}

/// The open level's file, as a path in `assets/`.
pub fn open_level_file(world: &World, root: &Path) -> Option<String> {
    let path = world.get_resource::<CurrentLevel>()?.path.clone()?;
    let (path, root) = (path.canonicalize().unwrap_or(path), root.canonicalize().ok()?);
    let inside = path.strip_prefix(root).ok()?;
    Some(inside.to_string_lossy().replace('\\', "/"))
}

/// Times the open level names `path` or something inside it, as it is now.
pub fn uses_in_open_level(world: &mut World, path: &str) -> usize {
    let level = collect_level(world, "Open");
    ron::to_string(&level).map_or(0, |text| uses_in("Open.level.ron", &text, path))
}

/// Everything that uses `path` or something inside it: files, the open level
/// where it differs from its file, and class defaults.
pub fn referencers(world: &mut World, root: &Path, path: &str) -> Vec<Referencer> {
    let on_disk = referencers_on_disk(root, path);
    let open = open_level_file(world, root);
    let in_memory = uses_in_open_level(world, path);
    let saved = on_disk.iter().find(|(file, _)| Some(file) == open.as_ref()).map_or(0, |(_, uses)| *uses);
    let mut found: Vec<Referencer> =
        on_disk.into_iter().map(|(path, uses)| Referencer::File { path, uses }).collect();
    if in_memory != saved {
        let name = world.get_resource::<CurrentLevel>().map_or_else(String::new, |c| c.name.clone());
        found.insert(0, Referencer::OpenLevel { name, uses: in_memory });
    }
    if let Some(classes) = world.get_resource::<ActorRegistry>() {
        let defaults = classes.0.iter().map(|(name, class)| (name, class.defaults.as_slice()));
        found.extend(class_defaults_using(defaults, path));
    }
    found
}

/// Makes the open level and its undo steps name `to` where they named `from`. Returns how many objects changed.
pub fn retarget_open_level(world: &mut World, from: &str, to: &str) -> usize {
    let correct = |path: &mut String| match after_move(path, from, to) {
        Some(new) => {
            *path = new;
            true
        }
        None => false,
    };
    let objects: Vec<Entity> = world
        .query_filtered::<Entity, (With<LevelObject>, Without<ChildOf>)>()
        .iter(world)
        .collect();
    let mut changed = 0;
    for entity in objects {
        let Some(mut data) = world.get_entity(entity).ok().and_then(object_data) else { continue };
        let mut any = false;
        for path in data.asset_paths_mut() {
            any |= correct(path);
        }
        if !any {
            continue;
        }
        changed += 1;
        if !apply_object(world, entity, &data) {
            rebuild_object(world, entity, &data);
        }
    }
    if let Some(mut history) = world.get_resource_mut::<EditorHistory>() {
        history.for_each_object(|data| {
            data.asset_paths_mut().into_iter().for_each(|p| {
                correct(p);
            })
        });
    }
    changed
}

/// Renames a level object, and every name of it the level keeps (see
/// [`follow_rename`]): together one undo step, as the history sees them change
/// in one frame.
pub fn rename_object(world: &mut World, entity: Entity, name: &str) {
    let Some(old) = world.get::<Name>(entity).map(|n| n.as_str().to_owned()) else { return };
    world.entity_mut(entity).insert(Name::new(name.to_owned()));
    follow_rename(world, &old, name);
}

/// After an object called `from` was renamed `to`: every name of it the level
/// keeps changes too (TV > Camera, class fields that name an object, also in
/// arrays), as Unreal's references follow an actor; ours are names (the user's
/// choice, kept in the level file). Left alone where another object is still
/// called `from`, as which one they meant can't be told, and where another
/// object is already called `to`, so they don't silently move onto it (they
/// show orange instead). Called after the rename. Gives how many objects
/// changed.
pub fn follow_rename(world: &mut World, from: &str, to: &str) -> usize {
    if from == to || from.is_empty() {
        return 0;
    }
    let mut query = world.query_filtered::<(Entity, &Name), (With<LevelObject>, Without<ChildOf>)>();
    let objects: Vec<(Entity, String)> = query.iter(world).map(|(e, n)| (e, n.as_str().to_owned())).collect();
    let called = |wanted: &str| objects.iter().filter(|(_, name)| name == wanted).count();
    // The renamed object is called `to` now.
    if called(from) > 0 || called(to) > 1 {
        return 0;
    }
    if !world.contains_resource::<ActorRegistry>() {
        world.init_resource::<ActorRegistry>();
    }
    world.resource_scope(|world, classes: Mut<ActorRegistry>| {
        let mut changed = 0;
        for (entity, _) in objects {
            let Some(mut data) = world.get_entity(entity).ok().and_then(object_data) else { continue };
            let mut any = false;
            for name in data.object_names_mut(&classes).into_iter().filter(|n| n.as_str() == from) {
                *name = to.to_owned();
                any = true;
            }
            if any {
                changed += 1;
                apply_object(world, entity, &data);
            }
        }
        changed
    })
}

/// What a referencer is called in a list.
pub fn describe(referencer: &Referencer) -> (String, String) {
    match referencer {
        Referencer::File { path, uses } => (file_name(path).to_owned(), format!("{path} · used {uses}×")),
        Referencer::OpenLevel { name, uses } => {
            (format!("{name} (open)"), format!("The level open now, not saved · used {uses}×"))
        }
        Referencer::ClassDefault { class, field } => {
            (format!("{class}.{field}"), "A class's default, in its code: change it there".to_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_seen_from_a_folder() {
        assert_eq!(relative("texture_test/10", "texture_test/10/bed.bin"), "bed.bin");
        assert_eq!(relative("Meshes/Kitchen", "Textures/Shared/wood.png"), "../../Textures/Shared/wood.png");
        assert_eq!(relative("", "a.png"), "a.png");
    }

    #[test]
    fn counts_and_retargets_each_way_of_writing() {
        let level = r#"a: "Meshes/sofa.glb", b: "Meshes/sofa.glb2", c: "Sounds/Doors/Open", d: "Sounds/Doors""#;
        let file = "levels/A.level.ron";
        assert_eq!(uses_in(file, level, "Meshes/sofa.glb"), 1);
        assert_eq!(uses_in(file, level, "Sounds/Doors"), 2, "the folder and inside it");
        assert_eq!(uses_in(file, level, "Sounds/Door"), 0);
        let replaced = retarget(file, level, "Meshes/sofa.glb", "Meshes/bed.glb");
        assert!(replaced.starts_with(r#"a: "Meshes/bed.glb", b: "Meshes/sofa.glb2""#));

        // A .gltf names the files beside it.
        let gltf = r#"{"images":[{"uri":"plaster.png"},{"uri":"old%20wood.png"}],"buffers":[{"uri":"bed.bin"}]}"#;
        let file = "texture_test/10/bed.gltf";
        assert_eq!(uses_in(file, gltf, "texture_test/10/plaster.png"), 1);
        assert_eq!(uses_in(file, gltf, "texture_test/10/old wood.png"), 1);
        assert_eq!(uses_in(file, gltf, "texture_test/plaster.png"), 0);
        assert_eq!(uses_in(file, gltf, "texture_test/10"), 0, "can't name its own folder");
        let replaced = retarget(file, gltf, "texture_test/10/plaster.png", "Textures/wood.png");
        assert!(replaced.contains(r#""uri":"../../Textures/wood.png""#), "{replaced}");
        // Written with %20, moved to a name without a space, and back.
        let replaced = retarget(file, gltf, "texture_test/10/old wood.png", "texture_test/10/oak.png");
        assert!(replaced.contains(r#""uri":"oak.png""#), "{replaced}");
        assert_eq!(uses_in(file, &replaced, "texture_test/10/old wood.png"), 0);
        let back = retarget(file, &replaced, "texture_test/10/oak.png", "texture_test/10/old oak.png");
        assert!(back.contains(r#""uri":"old oak.png""#), "{back}");
        // A .gltf can't be pointed at its own folder.
        assert_eq!(retarget(file, gltf, "texture_test/10/bed.bin", "texture_test/10"), gltf);
    }

    #[test]
    fn replace_references_in_the_open_level() {
        let mut world = World::new();
        let sound = |path: &str| {
            let source = SoundSource::ambient(path);
            (LevelObject(ObjectKind::Sound(source.clone())), source, Transform::default())
        };
        let used = world.spawn(sound("Sounds/a.wav")).id();
        let other = world.spawn(sound("Sounds/ab.wav")).id();
        let steps = world.spawn((LevelObject(ObjectKind::Empty), Transform::default(), Footsteps("Sounds/a.wav".into()))).id();

        assert_eq!(retarget_open_level(&mut world, "Sounds/a.wav", "Sounds/b.wav"), 2);
        assert_eq!(world.get::<SoundSource>(used).unwrap().sound, "Sounds/b.wav");
        assert_eq!(world.get::<SoundSource>(other).unwrap().sound, "Sounds/ab.wav");
        assert_eq!(world.get::<Footsteps>(steps).unwrap().0, "Sounds/b.wav");
    }

    #[test]
    fn a_tv_follows_its_renamed_camera() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<ps2_engine::render::Ps2Material>();
        let world = app.world_mut();
        let camera = |name: &str| LevelObjectData::new(name, Transform::default(), ObjectKind::Camera(default()));
        let tv = |camera: &str| ObjectKind::Tv { video: None, camera: Some(camera.into()) };
        let hall = spawn_object(world, &camera("Hall Camera"));
        let monitor = spawn_object(world, &LevelObjectData::new("TV", Transform::default(), tv("Hall Camera")));
        let other = spawn_object(world, &LevelObjectData::new("TV 2", Transform::default(), tv("Stairs Camera")));
        rename_object(world, hall, "Storage Camera");
        assert_eq!(world.get::<Name>(hall).unwrap().as_str(), "Storage Camera");
        assert_eq!(world.get::<LevelObject>(monitor).unwrap().0, tv("Storage Camera"));
        assert_eq!(world.get::<LevelObject>(other).unwrap().0, tv("Stairs Camera"), "another camera's TV");
        assert_eq!(follow_rename(world, "Storage Camera", "Storage Camera"), 0, "the same name");
    }

    #[test]
    fn class_defaults_are_found() {
        let class = "Pickup".to_owned();
        let defaults = vec![
            ("icon".to_owned(), ron::Value::String("Textures/pickup.png".into())),
            ("on".to_owned(), ron::Value::Bool(true)),
            ("sounds".to_owned(), ron::Value::Seq(vec![ron::Value::String("Sounds/Beep".into())])),
        ];
        let classes = || [(&class, defaults.as_slice())];
        let found = class_defaults_using(classes(), "Textures/pickup.png");
        assert_eq!(found, [Referencer::ClassDefault { class: class.clone(), field: "icon".into() }]);
        assert!(!found[0].can_replace());
        assert_eq!(class_defaults_using(classes(), "Sounds").len(), 1, "inside a list, in a folder");
        assert!(class_defaults_using(classes(), "Textures/other.png").is_empty());
    }
}
