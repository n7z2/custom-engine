//! Content Browser: the folders and files in `assets/`.
//!
//! Assets can live in any folder. Objects refer to them by path, so moving or
//! renaming here also corrects the saved levels, the open one and undo steps.
//! (Doing it in Windows Explorer doesn't.)

use std::path::Path;

use bevy::prelude::*;
use bevy_egui::egui;
use ps2_engine::{prelude::*, sound::is_sound_file};

use crate::{
    history::EditorHistory,
    sound_ui::listen_to_file,
    ui::{assets_root, place_object, BottomTab, EditorState},
};

/// The engine looks for these files in a fixed place.
const FIXED: [&str; 2] = ["levels", "sequences"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ContentKind {
    Level,
    Model,
    Sound,
    Video,
    Sequence,
    Image,
    Other,
}

#[derive(Clone, Debug)]
pub struct ContentEntry {
    /// Path relative to `assets/`, forward slashes.
    pub path: String,
    pub kind: ContentKind,
}

#[derive(Default)]
pub struct Content {
    files: Vec<ContentEntry>,
    /// Like the files' paths; `assets/` itself is "".
    folders: Vec<String>,
    scanned: bool,
    /// The folder on show.
    folder: String,
    search: String,
    /// The name being typed for a new folder (`None`) or an existing path.
    naming: Option<(Option<String>, String)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Action {
    Show(String),
    NewFolder(String),
    Delete(String),
    Move { from: String, to: String },
    PlaceStatic(String),
    PlaceAnimated(String),
    PlaceTv(String),
    PlaceSound(String),
    Listen(String),
    OpenLevel(String),
    OpenSequence(String),
}

// ---------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

fn is_fixed(path: &str) -> bool {
    FIXED.contains(&path.split('/').next().unwrap_or(""))
}

fn kind_of(name: &str) -> ContentKind {
    let name = name.to_ascii_lowercase();
    if name.ends_with(&format!(".{LEVEL_EXTENSION}")) {
        return ContentKind::Level;
    }
    match name.rsplit('.').next().unwrap_or("") {
        "glb" | "gltf" => ContentKind::Model,
        _ if is_sound_file(&name) => ContentKind::Sound,
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "mpg" | "mpeg" => ContentKind::Video,
        "ron" => ContentKind::Sequence,
        "png" | "jpg" | "jpeg" | "tga" | "bmp" | "ktx2" => ContentKind::Image,
        _ => ContentKind::Other,
    }
}

impl Content {
    /// Sound files, and folders with some in them, for choosing one.
    pub fn sounds(&mut self) -> Vec<String> {
        if !self.scanned {
            self.scan(&assets_root());
        }
        let files = self.files.iter().filter(|f| f.kind == ContentKind::Sound);
        let mut sounds: Vec<String> = files.map(|f| f.path.clone()).collect();
        let mut folders: Vec<String> = sounds.iter().map(|f| parent(f).to_owned()).collect();
        folders.dedup();
        sounds.extend(folders);
        sounds.sort_by_key(|path| path.to_lowercase());
        sounds
    }

    fn scan(&mut self, root: &Path) {
        fn walk(dir: &Path, at: &str, content: &mut Content) {
            let Ok(entries) = std::fs::read_dir(dir) else { return };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let path = join(at, &name);
                if name.starts_with('.') {
                    continue;
                }
                if entry.path().is_dir() {
                    content.folders.push(path.clone());
                    walk(&entry.path(), &path, content);
                } else {
                    content.files.push(ContentEntry { kind: kind_of(&name), path });
                }
            }
        }
        self.files.clear();
        self.folders.clear();
        walk(root, "", self);
        self.files.sort_by_key(|f| f.path.to_lowercase());
        self.folders.sort_by_key(|f| f.to_lowercase());
        self.scanned = true;
        // Show the nearest folder that still exists.
        while !self.folder.is_empty() && !self.folders.contains(&self.folder) {
            self.folder = parent(&self.folder).to_owned();
        }
    }
}

/// What `path` is called after `from` became `to`, if that affects it.
fn after_move(path: &str, from: &str, to: &str) -> Option<String> {
    let rest = path.strip_prefix(from)?;
    (rest.is_empty() || rest.starts_with('/')).then(|| format!("{to}{rest}"))
}

fn check_name(name: &str) -> Result<(), String> {
    let allowed = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.' | '(' | ')');
    if name.is_empty() || name.trim() != name || name.starts_with('.') || name.ends_with('.') {
        return Err(format!("\"{name}\" can't be used as a name"));
    }
    match name.chars().find(|c| !allowed(*c)) {
        Some(c) => Err(format!("A name can't contain {c}")),
        None => Ok(()),
    }
}

fn create_folder(root: &Path, path: &str) -> Result<(), String> {
    check_name(file_name(path))?;
    if is_fixed(path) {
        return Err("Levels and sequences don't have folders".into());
    }
    std::fs::create_dir(root.join(path)).map_err(|e| format!("Can't create {path}: {e}"))?;
    // Git doesn't keep empty folders.
    let _ = std::fs::write(root.join(path).join(".gitkeep"), "");
    Ok(())
}

/// Only empty ones, so nothing in use can disappear.
fn delete_folder(root: &Path, path: &str) -> Result<(), String> {
    if is_fixed(path) {
        return Err(format!("The engine needs {path}"));
    }
    let dir = root.join(path);
    let mut entries = std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten();
    if entries.any(|entry| entry.file_name() != ".gitkeep") {
        return Err(format!("{path} isn't empty"));
    }
    let _ = std::fs::remove_file(dir.join(".gitkeep"));
    std::fs::remove_dir(&dir).map_err(|e| format!("Can't delete {path}: {e}"))
}

/// Moves or renames a file or folder and corrects all saved levels. Returns how
/// many levels that were.
fn move_asset(root: &Path, from: &str, to: &str) -> Result<usize, String> {
    check_name(file_name(to))?;
    if is_fixed(from) || is_fixed(to) {
        return Err("Levels and sequences have to stay in their own folders".into());
    }
    if after_move(to, from, "").is_some() {
        return Err(format!("{from} can't go inside itself"));
    }
    let (source, target) = (root.join(from), root.join(to));
    if target.exists() {
        return Err(format!("{to} already exists"));
    }
    // A .gltf finds its textures next to it. (A .glb contains them.)
    let is_gltf = |path: &Path| path.extension().is_some_and(|e| e.eq_ignore_ascii_case("gltf"));
    if source.is_file() {
        let folder = source.parent().unwrap_or(root);
        let neighbours = std::fs::read_dir(folder).map_err(|e| e.to_string())?;
        if neighbours.flatten().any(|entry| is_gltf(&entry.path())) {
            return Err("Files next to a .gltf belong together: move the whole folder".into());
        }
    }

    // Prepare everything that can fail before touching a file.
    let mut levels = Vec::new();
    for entry in std::fs::read_dir(root.join("levels")).into_iter().flatten().flatten() {
        let path = entry.path();
        if kind_of(&entry.file_name().to_string_lossy()) != ContentKind::Level {
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("Nothing moved, can't read {}: {e}", path.display()))?;
        let corrected = text
            .replace(&format!("\"{from}\""), &format!("\"{to}\""))
            .replace(&format!("\"{from}/"), &format!("\"{to}/"));
        if corrected != text {
            levels.push((path, corrected));
        }
    }
    std::fs::rename(&source, &target).map_err(|e| format!("Can't move {from}: {e}"))?;
    for (path, text) in &levels {
        std::fs::write(path, text)
            .map_err(|e| format!("Moved, but couldn't correct {}: {e}", path.display()))?;
    }
    Ok(levels.len())
}

/// Corrects the open level and the undo steps after [`move_asset`].
pub fn follow_move(world: &mut World, from: &str, to: &str) {
    let correct = |path: &mut String| {
        if let Some(new) = after_move(path, from, to) {
            *path = new;
        }
    };
    let mut objects = world.query::<(
        &mut LevelObject,
        Option<&mut SoundSource>,
        Option<&mut Footsteps>,
        Option<&mut ActorData>,
    )>();
    for (mut object, sound, footsteps, actor) in objects.iter_mut(world) {
        object.0.asset_path_mut().map(correct);
        if let Some(mut sound) = sound {
            correct(&mut sound.sound);
        }
        if let Some(mut footsteps) = footsteps {
            correct(&mut footsteps.0);
        }
        if let Some(mut actor) = actor {
            actor.texts_mut().for_each(correct);
        }
    }
    if let Some(mut history) = world.get_resource_mut::<EditorHistory>() {
        history.for_each_object(|data| data.asset_paths_mut().into_iter().for_each(correct));
    }
}

// ---------------------------------------------------------------------------
// Panel
// ---------------------------------------------------------------------------

/// Shared by folders and files: drag it, drop on it (folders), right-click it.
fn item(ui: &mut egui::Ui, content: &mut Content, path: &str, folder: bool) -> Option<Action> {
    let mut action = None;
    let label = match (path, folder) {
        ("", _) => "📁 assets".to_owned(),
        (_, true) => format!("📁 {}", file_name(path)),
        (_, false) => file_name(path).to_owned(),
    };
    let selected = folder && content.folder == path;
    let button = egui::Button::new(label)
        .frame(selected)
        .fill(ui.visuals().selection.bg_fill)
        .sense(egui::Sense::click_and_drag());
    let response = ui.add(button);
    let movable = !path.is_empty() && !is_fixed(path);

    if movable {
        response.dnd_set_drag_payload(path.to_owned());
        if response.dragged() {
            response.show_tooltip_text(format!("Move {} to…", file_name(path)));
        }
    }
    if folder {
        if response.clicked() {
            action = Some(Action::Show(path.to_owned()));
        }
        if response.dnd_hover_payload::<String>().is_some() {
            let stroke = ui.visuals().selection.stroke;
            ui.painter().rect_stroke(response.rect, 2.0, stroke, egui::StrokeKind::Outside);
        }
        if let Some(dragged) = response.dnd_release_payload::<String>() {
            action = into_folder(&dragged, path);
        }
    }
    if movable {
        response.context_menu(|ui| {
            if ui.button("Rename…").clicked() {
                content.naming = Some((Some(path.to_owned()), file_name(path).to_owned()));
                ui.close_menu();
            }
            ui.menu_button("Move to", |ui| {
                for target in std::iter::once(&String::new()).chain(&content.folders) {
                    let name = if target.is_empty() { "assets" } else { target };
                    if !is_fixed(target) && ui.button(name).clicked() {
                        action = into_folder(path, target);
                        ui.close_menu();
                    }
                }
            });
            if folder && ui.button("Delete empty folder").clicked() {
                action = Some(Action::Delete(path.to_owned()));
                ui.close_menu();
            }
        });
    }
    action
}

fn into_folder(path: &str, folder: &str) -> Option<Action> {
    (parent(path) != folder && path != folder).then(|| Action::Move {
        from: path.to_owned(),
        to: join(folder, file_name(path)),
    })
}

fn folder_tree(ui: &mut egui::Ui, content: &mut Content, at: &str) -> Option<Action> {
    let inside: Vec<String> =
        content.folders.iter().filter(|f| parent(f) == at).cloned().collect();
    if inside.is_empty() {
        return ui
            .horizontal(|ui| {
                ui.add_space(ui.spacing().indent);
                item(ui, content, at, true)
            })
            .inner;
    }
    let id = ui.make_persistent_id(("content_folder", at));
    let (_, header, body) =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true)
            .show_header(ui, |ui| item(ui, content, at, true))
            .body(|ui| {
                let mut action = None;
                for folder in &inside {
                    action = folder_tree(ui, content, folder).or(action);
                }
                action
            });
    header.inner.or(body.and_then(|body| body.inner))
}

fn file_buttons(ui: &mut egui::Ui, entry: &ContentEntry) -> Option<Action> {
    let path = || entry.path.clone();
    let mut action = None;
    let mut button = |label: &str, hint: &str, then: Action| {
        let response = ui.button(label);
        if response.clicked() {
            action = Some(then);
        }
        if !hint.is_empty() {
            response.on_hover_text(hint);
        }
    };
    match entry.kind {
        ContentKind::Model => {
            let hint = "Level geometry: gets baked lighting";
            button("Place static", hint, Action::PlaceStatic(path()));
            let hint = "Skinned character / prop: plays its animations";
            button("Place animated", hint, Action::PlaceAnimated(path()));
        }
        ContentKind::Sound => {
            button("▶", "Listen", Action::Listen(path()));
            button("Place sound", "A looping sound with a place in the level", Action::PlaceSound(path()));
        }
        ContentKind::Video => button("Place TV", "", Action::PlaceTv(path())),
        ContentKind::Level => button("Open", "", Action::OpenLevel(path())),
        ContentKind::Sequence => button("Open in Sequencer", "", Action::OpenSequence(path())),
        ContentKind::Image | ContentKind::Other => {}
    }
    action
}

fn naming_window(ctx: &egui::Context, content: &mut Content) -> Option<Action> {
    let (existing, mut name) = content.naming.take()?;
    let (mut open, mut done) = (true, false);
    egui::Window::new(if existing.is_some() { "Rename" } else { "New Folder" })
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let place = existing.as_deref().map_or(content.folder.as_str(), parent);
            ui.label(format!("In {}", join("assets", place).trim_end_matches('/')));
            let edit = ui.text_edit_singleline(&mut name);
            done = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            edit.request_focus();
            done |= ui.button("OK").clicked();
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) || !open {
        return None;
    }
    if !done {
        content.naming = Some((existing, name));
        return None;
    }
    let name = name.trim();
    let Some(from) = existing else {
        return Some(Action::NewFolder(join(&content.folder, name)));
    };
    // Keep the ending, which says what kind of file it is.
    let is_file = content.files.iter().any(|f| f.path == from);
    let ending = file_name(&from).rsplit_once('.').map(|(_, ending)| format!(".{ending}"));
    let name = match ending {
        Some(ending) if is_file && !name.ends_with(&ending) => format!("{name}{ending}"),
        _ => name.to_owned(),
    };
    let to = join(parent(&from), &name);
    (to != from).then_some(Action::Move { from, to })
}

fn panel(ui: &mut egui::Ui, content: &mut Content, editing: bool) -> Option<Action> {
    let mut action = naming_window(ui.ctx(), content);
    ui.horizontal(|ui| {
        if ui.button("⟳ Refresh").clicked() {
            content.scanned = false;
        }
        let allowed = editing && !is_fixed(&content.folder);
        if ui
            .add_enabled(allowed, egui::Button::new("➕ New Folder"))
            .on_hover_text("Inside the folder that's open")
            .clicked()
        {
            content.naming = Some((None, String::new()));
        }
        ui.add(
            egui::TextEdit::singleline(&mut content.search)
                .hint_text("Search all folders")
                .desired_width(160.0),
        );
        ui.small("Drag onto a folder to move, right-click to rename");
    });
    egui::SidePanel::left("content_folders")
        .default_width(230.0)
        .show_inside(ui, |ui| {
            egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
                action = folder_tree(ui, content, "").or(action.take());
            });
        });
    egui::CentralPanel::default().show_inside(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let search = content.search.trim().to_lowercase();
            let shown = |path: &str| match search.as_str() {
                "" => parent(path) == content.folder,
                search => file_name(path).to_lowercase().contains(search),
            };
            let folders: Vec<String> =
                content.folders.iter().filter(|f| shown(f)).cloned().collect();
            let files: Vec<ContentEntry> =
                content.files.iter().filter(|f| shown(&f.path)).cloned().collect();
            if folders.is_empty() && files.is_empty() {
                ui.label("Nothing here. Put .glb models, textures, sounds or videos in this folder and press Refresh.");
            }
            egui::Grid::new("content_grid").striped(true).num_columns(4).show(ui, |ui| {
                for folder in &folders {
                    action = item(ui, content, folder, true).or(action.take());
                    ui.weak("Folder");
                    ui.end_row();
                }
                for file in &files {
                    action = item(ui, content, &file.path, false).or(action.take());
                    ui.weak(format!("{:?}", file.kind));
                    action = ui.horizontal(|ui| file_buttons(ui, file)).inner.or(action.take());
                    if !search.is_empty() {
                        ui.weak(parent(&file.path));
                    }
                    ui.end_row();
                }
            });
        });
    });
    action
}

pub fn content_browser(
    ui: &mut egui::Ui,
    state: &mut EditorState,
    commands: &mut Commands,
    spawn_at: Vec3,
    active: &mut ActiveSequence,
    levels: &mut EventWriter<LevelCommand>,
    editing: bool,
) {
    let root = assets_root();
    if !state.content.scanned {
        state.content.scan(&root);
    }
    let Some(action) = panel(ui, &mut state.content, editing) else {
        return;
    };
    let place = |path: &str, kind| {
        let name = file_name(path).rsplit_once('.').map_or("Asset", |(stem, _)| stem);
        LevelObjectData::new(name, Transform::from_translation(spawn_at), kind)
    };
    let model = |path: &str, animated| ObjectKind::Model {
        path: path.to_owned(),
        animated,
        autoplay: None,
    };
    let result = match action {
        Action::NewFolder(_) | Action::Delete(_) | Action::Move { .. } if !editing => {
            Err("Stop playing first".to_owned())
        }
        Action::Show(folder) => {
            state.content.folder = folder;
            state.content.search.clear();
            return;
        }
        Action::NewFolder(path) => create_folder(&root, &path).map(|()| format!("Created {path}")),
        Action::Delete(path) => delete_folder(&root, &path).map(|()| format!("Deleted {path}")),
        Action::Move { from, to } => move_asset(&root, &from, &to).map(|count| {
            if let Some(folder) = after_move(&state.content.folder, &from, &to) {
                state.content.folder = folder;
            }
            let status = format!("Moved {from} to {to} (levels corrected: {count})");
            commands.queue(move |world: &mut World| follow_move(world, &from, &to));
            status
        }),
        Action::PlaceStatic(path) => {
            return place_object(commands, place(&path, model(&path, false)).with_static());
        }
        Action::PlaceAnimated(path) => {
            return place_object(commands, place(&path, model(&path, true)).with_blob_shadow());
        }
        Action::PlaceTv(path) => {
            let kind = ObjectKind::Tv { video: Some(path.clone()) };
            return place_object(commands, place(&path, kind));
        }
        Action::PlaceSound(path) => {
            let mut sound = place(&path, ObjectKind::Sound(SoundSource::ambient(path.clone())));
            sound.transform.translation[1] += 1.0;
            return place_object(commands, sound);
        }
        Action::Listen(path) => return listen_to_file(commands, &path),
        Action::OpenLevel(path) => {
            levels.write(LevelCommand::Load(root.join(path)));
            state.selected = None;
            return;
        }
        Action::OpenSequence(path) => match Sequence::load_ron(&root.join(path)) {
            Ok(sequence) => {
                *active = ActiveSequence { sequence, scrubbed: true, ..default() };
                state.bottom_tab = BottomTab::Sequencer;
                return;
            }
            Err(e) => Err(format!("Load failed: {e}")),
        },
    };
    state.content.scanned = false;
    state.status = result.unwrap_or_else(|e| e);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// An assets folder of its own for each test.
    fn assets(test: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("ps2_content_{test}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["levels", "models", "Kitchen", "gltf"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        for file in ["models/sofa.glb", "models/sofa2.glb", "gltf/a.gltf", "gltf/a.png"] {
            std::fs::write(root.join(file), "x").unwrap();
        }
        let level = r#"a: "models/sofa.glb", b: "models/sofa2.glb", c: "other/models/sofa.glb""#;
        std::fs::write(root.join("levels/A.level.ron"), level).unwrap();
        root
    }

    fn level(root: &Path) -> String {
        std::fs::read_to_string(root.join("levels/A.level.ron")).unwrap()
    }

    #[test]
    fn moving_corrects_levels() {
        let root = assets("move");
        create_folder(&root, "Kitchen/Kitchen Furniture").unwrap();
        let to = "Kitchen/Kitchen Furniture/sofa.glb";
        assert_eq!(move_asset(&root, "models/sofa.glb", to), Ok(1));
        assert!(root.join(to).exists() && !root.join("models/sofa.glb").exists());
        let expected = r#"a: "Kitchen/Kitchen Furniture/sofa.glb", b: "models/sofa2.glb", c: "other/models/sofa.glb""#;
        assert_eq!(level(&root), expected);
        // A whole folder.
        assert_eq!(move_asset(&root, "Kitchen", "Cooking"), Ok(1));
        assert!(level(&root).contains(r#""Cooking/Kitchen Furniture/sofa.glb""#));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn refuses_what_would_break() {
        let root = assets("refuse");
        let before = level(&root);
        for (from, to) in [
            ("models/sofa.glb", "models/sofa2.glb"),   // exists
            ("models", "models/models"),               // into itself
            ("levels/A.level.ron", "A.level.ron"),     // fixed place
            ("models/sofa.glb", "levels/sofa.glb"),    // fixed place
            ("gltf/a.png", "Kitchen/a.png"),           // used by the .gltf beside it
            ("models/sofa.glb", "models/so\"fa.glb"),  // name
            ("models/missing.glb", "Kitchen/missing.glb"),
        ] {
            assert!(move_asset(&root, from, to).is_err(), "{from} to {to}");
        }
        assert_eq!(level(&root), before);
        assert!(move_asset(&root, "gltf", "Kitchen/gltf").is_ok());
        assert!(delete_folder(&root, "Kitchen").is_err(), "not empty");
        create_folder(&root, "New").unwrap();
        assert!(create_folder(&root, "New").is_err(), "exists");
        delete_folder(&root, "New").unwrap();
        assert!(!root.join("New").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn open_level_follows_a_move() {
        let mut world = World::new();
        let kind = |path: &str| ObjectKind::Tv { video: Some(path.into()) };
        let moved = world.spawn(LevelObject(kind("videos/a.mp4"))).id();
        let other = world.spawn(LevelObject(kind("videos2/a.mp4"))).id();
        follow_move(&mut world, "videos", "Living Room/Tapes");
        assert_eq!(world.get::<LevelObject>(moved).unwrap().0, kind("Living Room/Tapes/a.mp4"));
        assert_eq!(world.get::<LevelObject>(other).unwrap().0, kind("videos2/a.mp4"));

        // Sounds: placed, underfoot and in the fields of a class.
        let mut actor = ActorData::new("Door");
        actor.set("open_sound", "\"Sounds/Open\"").unwrap();
        let object = world
            .spawn((
                LevelObject(ObjectKind::Empty),
                SoundSource::ambient("Sounds/a.wav"),
                Footsteps("Sounds/Wood".into()),
                actor,
            ))
            .id();
        follow_move(&mut world, "Sounds", "Shared/Audio");
        assert_eq!(world.get::<SoundSource>(object).unwrap().sound, "Shared/Audio/a.wav");
        assert_eq!(world.get::<Footsteps>(object).unwrap().0, "Shared/Audio/Wood");
        let mut actor = world.get_mut::<ActorData>(object).unwrap();
        assert_eq!(actor.texts_mut().next().unwrap(), "Shared/Audio/Open");
    }

    /// Draws the panel; returns what the user did and where each text is.
    fn frame(
        ctx: &egui::Context,
        content: &mut Content,
        events: Vec<egui::Event>,
    ) -> (Option<Action>, Vec<(String, egui::Pos2)>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 400.0))),
            events,
            ..Default::default()
        };
        let mut action = None;
        let output = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                action = panel(ui, content, true).or(action.take());
            });
        });
        let texts = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(t) => {
                    let middle = t.pos + t.galley.size() / 2.0;
                    Some((t.galley.text().to_owned(), middle))
                }
                _ => None,
            })
            .collect();
        (action, texts)
    }

    #[test]
    fn click_and_drag_in_the_panel() {
        let root = assets("panel");
        let mut content = Content::default();
        content.scan(&root);
        let ctx = egui::Context::default();
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: default(),
        };
        let mut texts = Vec::new();
        for _ in 0..3 {
            texts = frame(&ctx, &mut content, vec![]).1;
        }
        let font = egui::FontId::proportional(13.0);
        assert!(ctx.fonts(|fonts| fonts.has_glyphs(&font, "📁➕⟳…")), "icons in the font");
        // The first one is in the tree.
        let find = |texts: &[(String, egui::Pos2)], text: &str| {
            texts.iter().find(|(t, _)| t == text).unwrap_or_else(|| panic!("{text} in {texts:?}")).1
        };

        let models = find(&texts, "📁 models");
        frame(&ctx, &mut content, vec![egui::Event::PointerMoved(models)]);
        frame(&ctx, &mut content, vec![button(models, true)]);
        let (action, _) = frame(&ctx, &mut content, vec![button(models, false)]);
        assert_eq!(action, Some(Action::Show("models".into())));

        content.folder = "models".into();
        let (_, texts) = frame(&ctx, &mut content, vec![]);
        let (sofa, kitchen) = (find(&texts, "sofa.glb"), find(&texts, "📁 Kitchen"));
        frame(&ctx, &mut content, vec![egui::Event::PointerMoved(sofa)]);
        frame(&ctx, &mut content, vec![button(sofa, true)]);
        for step in [0.3, 0.7, 1.0] {
            let at = sofa.lerp(kitchen, step);
            frame(&ctx, &mut content, vec![egui::Event::PointerMoved(at)]);
        }
        let (action, _) = frame(&ctx, &mut content, vec![button(kitchen, false)]);
        let expected = Action::Move { from: "models/sofa.glb".into(), to: "Kitchen/sofa.glb".into() };
        assert_eq!(action, Some(expected));
        std::fs::remove_dir_all(root).unwrap();
    }
}
