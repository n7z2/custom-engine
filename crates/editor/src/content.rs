//! Content Browser: the folders and files in `assets/`.
//!
//! Assets can live in any folder. Objects refer to them by path, so moving or
//! renaming here also corrects the saved levels, the open one and undo steps.
//! (Doing it in Windows Explorer doesn't.)

use std::{collections::HashSet, path::Path};

use bevy::prelude::*;
use bevy_egui::egui;
use ps2_engine::{
    level::{apply_object, object_data},
    prelude::*,
    sound::is_sound_file,
    widget::{Widget, WIDGET_EXTENSION},
};

use crate::{
    camera::EditorCamera,
    history::EditorHistory,
    outliner::add_objects,
    sound_ui::listen_to_file,
    theme::{self, icons, Row},
    thumbs::{Picture, Thumbnails},
    ui::{assets_root, BottomTab, EditorHidden, EditorState, Leave, Leaving},
};

/// The engine looks for these files in a fixed place.
const FIXED: [&str; 2] = ["levels", "sequences"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ContentKind {
    Level,
    Prefab,
    Model,
    Sound,
    Video,
    Sequence,
    Image,
    Widget,
    Other,
}

impl ContentKind {
    pub fn icon(self) -> &'static str {
        match self {
            Self::Level => icons::MAP_TRIFOLD,
            Self::Prefab => icons::PACKAGE,
            Self::Model => icons::CUBE,
            Self::Sound => icons::SPEAKER_HIGH,
            Self::Video => icons::TELEVISION,
            Self::Sequence => icons::FILM_STRIP,
            Self::Widget => icons::LAYOUT,
            Self::Image => icons::IMAGE,
            Self::Other => icons::FILE,
        }
    }

    pub fn color(self) -> egui::Color32 {
        match self {
            Self::Level | Self::Sequence => theme::kind::LEVEL,
            Self::Widget => theme::kind::EFFECT,
            Self::Prefab => theme::kind::PREFAB,
            Self::Model | Self::Video => theme::kind::MODEL,
            Self::Sound => theme::kind::SOUND,
            Self::Image => theme::kind::IMAGE,
            Self::Other => theme::TEXT_DIM,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Image => "Texture",
            Self::Level => "Level",
            Self::Prefab => "Prefab",
            Self::Model => "Model",
            Self::Sound => "Sound",
            Self::Video => "Video",
            Self::Sequence => "Sequence",
            Self::Widget => "Widget",
            Self::Other => "File",
        }
    }

    pub fn can_place(self) -> bool {
        matches!(self, Self::Prefab | Self::Model | Self::Sound | Self::Video)
    }
}

#[derive(Clone, Debug)]
pub struct ContentEntry {
    /// Path relative to `assets/`, forward slashes.
    pub path: String,
    pub kind: ContentKind,
}

pub struct Content {
    files: Vec<ContentEntry>,
    /// Like the files' paths; `assets/` itself is "".
    folders: Vec<String>,
    scanned: bool,
    /// The folder on show.
    folder: String,
    search: String,
    /// Show only this kind, from all folders inside the one on show.
    only: Option<ContentKind>,
    /// Width of a picture.
    tile: f32,
    /// File or folder that was clicked last.
    selected: Option<String>,
    scroll_to_selected: bool,
    /// Folders that are folded out in the tree.
    open: HashSet<String>,
    /// The name being typed for a new folder (`None`) or an existing path.
    naming: Option<(Option<String>, String)>,
}

impl Default for Content {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            folders: Vec::new(),
            scanned: false,
            folder: String::new(),
            search: String::new(),
            only: None,
            tile: 96.0,
            selected: None,
            scroll_to_selected: false,
            open: HashSet::from([String::new()]),
            naming: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Action {
    Show(String),
    /// Ask for the name of a new folder in this one.
    AskFolder(String),
    NewFolder(String),
    Delete(String),
    Move { from: String, to: String },
    Place(String),
    PlaceAnimated(String),
    Listen(String),
    OpenLevel(String),
    OpenSequence(String),
    OpenWidget(String),
    /// Make a new, empty widget in this folder and open it.
    NewWidget(String),
}

// ---------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------

pub fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

pub fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

fn is_fixed(path: &str) -> bool {
    FIXED.contains(&path.split('/').next().unwrap_or(""))
}

pub fn kind_of(name: &str) -> ContentKind {
    let name = name.to_ascii_lowercase();
    if name.ends_with(&format!(".{LEVEL_EXTENSION}")) {
        return ContentKind::Level;
    }
    if name.ends_with(&format!(".{PREFAB_EXTENSION}")) {
        return ContentKind::Prefab;
    }
    if name.ends_with(&format!(".{WIDGET_EXTENSION}")) {
        return ContentKind::Widget;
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

/// The first sound file in a folder.
pub fn sounds_in(root: &Path, folder: &str) -> Option<String> {
    let files = std::fs::read_dir(root.join(folder)).ok()?.flatten();
    files.map(|f| join(folder, &f.file_name().to_string_lossy())).filter(|f| is_sound_file(f)).min()
}

impl Content {
    pub fn show(&mut self, folder: &str) {
        self.folder = folder.to_owned();
        self.search.clear();
        self.only = None;
        self.selected = None;
        let mut around = folder;
        while !around.is_empty() {
            around = parent(around);
            self.open.insert(around.to_owned());
        }
    }

    /// Shows a file that was just made.
    pub fn reveal(&mut self, path: &str) {
        self.show(parent(path));
        self.selected = Some(path.to_owned());
        self.scroll_to_selected = true;
        self.scanned = false;
    }

    pub fn folder_for_new_files(&self) -> String {
        if self.folder.is_empty() || is_fixed(&self.folder) {
            "Prefabs".into()
        } else {
            self.folder.clone()
        }
    }

    pub fn files_of(&mut self, kind: ContentKind) -> Vec<String> {
        if !self.scanned {
            self.scan(&assets_root());
        }
        self.files.iter().filter(|f| f.kind == kind).map(|f| f.path.clone()).collect()
    }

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
pub fn after_move(path: &str, from: &str, to: &str) -> Option<String> {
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

/// Levels and prefabs, which refer to other files.
fn files_with_paths(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.path().is_dir() {
            found.extend(files_with_paths(&entry.path()));
        } else if matches!(
            kind_of(&entry.file_name().to_string_lossy()),
            ContentKind::Level | ContentKind::Prefab
        ) {
            found.push(entry.path());
        }
    }
    found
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
    for path in files_with_paths(root) {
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
        // It may be inside what just moved.
        let path = match path.strip_prefix(&source) {
            Ok(rest) if rest.as_os_str().is_empty() => target.clone(),
            Ok(rest) => target.join(rest),
            Err(_) => path.clone(),
        };
        std::fs::write(&path, text)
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

/// Dragged out of the Content Browser: the path of a file or folder.
#[derive(Clone)]
pub struct DraggedAsset(pub String);

/// An asset on its way into the level. See [`place_assets`].
pub struct Placing {
    pub path: String,
    /// Where in the viewport (render-target pixels); the middle if `None`.
    pub pixel: Option<Vec2>,
    pub animated: bool,
}

type Pictures<'a> = &'a mut dyn FnMut(&str, ContentKind) -> Picture;

fn shown_name(path: &str, kind: Option<ContentKind>) -> String {
    let name = file_name(path);
    let name = match kind {
        _ if path.is_empty() => "Assets",
        Some(ContentKind::Prefab) => name.strip_suffix(&format!(".{PREFAB_EXTENSION}")).unwrap_or(name),
        Some(ContentKind::Widget) => name.strip_suffix(&format!(".{WIDGET_EXTENSION}")).unwrap_or(name),
        Some(ContentKind::Level) => name.strip_suffix(&format!(".{LEVEL_EXTENSION}")).unwrap_or(name),
        Some(_) => name.rsplit_once('.').map_or(name, |(stem, _)| stem),
        None => name,
    };
    // "coffee_table" next to "Breakfast Bar".
    let name = name.replace('_', " ");
    let mut letters = name.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

fn into_folder(path: &str, folder: &str) -> Option<Action> {
    (parent(path) != folder && path != folder).then(|| Action::Move {
        from: path.to_owned(),
        to: join(folder, file_name(path)),
    })
}

/// Dragging it, dropping on it (folders), and its right-click menu.
fn handle(
    ui: &egui::Ui,
    content: &mut Content,
    response: &egui::Response,
    path: &str,
    kind: Option<ContentKind>,
) -> Option<Action> {
    let mut action = None;
    let folder = kind.is_none();
    let movable = !path.is_empty() && !is_fixed(path);
    if movable || kind.is_some_and(ContentKind::can_place) {
        response.dnd_set_drag_payload(DraggedAsset(path.to_owned()));
        if response.dragged() {
            let icon = kind.map_or(icons::FOLDER, ContentKind::icon);
            theme::drag_label(ui, icon, &shown_name(path, kind));
        }
    }
    if folder {
        if response.dnd_hover_payload::<DraggedAsset>().is_some() {
            theme::drop_mark(ui, response.rect);
        }
        if let Some(dragged) = response.dnd_release_payload::<DraggedAsset>() {
            action = into_folder(&dragged.0, path);
        }
    }
    response.context_menu(|ui| {
        let mut button = |ui: &mut egui::Ui, icon: &str, label: &str, hint: &str, then: Action| {
            let mut response = ui.button(format!("{icon}  {label}"));
            if !hint.is_empty() {
                response = response.on_hover_text(hint);
            }
            if response.clicked() {
                action = Some(then);
                ui.close_menu();
            }
        };
        let own = || path.to_owned();
        if let Some(kind) = kind {
            if kind == ContentKind::Sound {
                button(ui, icons::PLAY, "Listen", "", Action::Listen(own()));
            }
            match kind {
                ContentKind::Level => button(ui, icons::FOLDER_OPEN, "Open", "", Action::OpenLevel(own())),
                ContentKind::Sequence => {
                    button(ui, icons::FILM_STRIP, "Open in Sequencer", "", Action::OpenSequence(own()));
                }
                ContentKind::Widget => {
                    button(ui, icons::LAYOUT, "Open in Widget Designer", "", Action::OpenWidget(own()));
                }
                _ if kind.can_place() => {
                    let hint = "In the middle of the view. Or drag it there.";
                    button(ui, icons::PLUS, "Place in the level", hint, Action::Place(own()));
                }
                _ => {}
            }
            if kind == ContentKind::Model {
                let hint = "A character or prop that plays its animations";
                button(ui, icons::PERSON, "Place animated", hint, Action::PlaceAnimated(own()));
            }
        } else if !is_fixed(path) {
            button(ui, icons::FOLDER_PLUS, "New folder in it", "", Action::AskFolder(own()));
            button(ui, icons::LAYOUT, "New widget in it", "", Action::NewWidget(own()));
        }
        if !movable {
            return;
        }
        ui.separator();
        if ui.button(format!("{}  Rename", icons::PENCIL_SIMPLE)).clicked() {
            content.naming = Some((Some(path.to_owned()), file_name(path).to_owned()));
            ui.close_menu();
        }
        ui.menu_button(format!("{}  Move to", icons::FOLDER), |ui| {
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for target in std::iter::once(&String::new()).chain(&content.folders) {
                    let name = if target.is_empty() { "Assets" } else { target };
                    if !is_fixed(target) && ui.button(name).clicked() {
                        action = into_folder(path, target);
                        ui.close_menu();
                    }
                }
            });
        });
        if folder && ui.button(format!("{}  Delete empty folder", icons::TRASH)).clicked() {
            action = Some(Action::Delete(path.to_owned()));
            ui.close_menu();
        }
    });
    action
}

fn folder_tree(ui: &mut egui::Ui, content: &mut Content, at: &str, depth: usize) -> Option<Action> {
    let inside: Vec<String> =
        content.folders.iter().filter(|f| parent(f) == at).cloned().collect();
    let open = content.open.contains(at);
    let row = Row {
        depth,
        open: (!inside.is_empty()).then_some(open),
        icon: if open && !inside.is_empty() { icons::FOLDER_OPEN } else { icons::FOLDER },
        color: theme::kind::FOLDER,
        text: &shown_name(at, None),
        note: "",
        selected: content.folder == at,
        faded: false,
        room: 0.0,
    };
    let (response, arrow) = row.show(ui, egui::Id::new(("content_folder", at)));
    if arrow || response.double_clicked() {
        if !content.open.remove(at) {
            content.open.insert(at.to_owned());
        }
    }
    let mut action = handle(ui, content, &response, at, None);
    if response.clicked() && !arrow {
        action = Some(Action::Show(at.to_owned()));
    }
    if open {
        for folder in &inside {
            action = folder_tree(ui, content, folder, depth + 1).or(action);
        }
    }
    action
}

/// A card with a picture and a name.
fn tile(
    ui: &mut egui::Ui,
    path: &str,
    kind: Option<ContentKind>,
    size: f32,
    selected: bool,
    pictures: Pictures,
) -> egui::Response {
    let (_, rect) = ui.allocate_space(egui::vec2(size, size + 40.0));
    let id = egui::Id::new(("content_tile", path));
    let response = ui.interact(rect, id, egui::Sense::click_and_drag());
    let name = shown_name(path, kind);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let picture = match kind {
        Some(kind) => pictures(path, kind),
        None => Picture::Icon(icons::FOLDER, theme::kind::FOLDER),
    };
    let painter = ui.painter();
    let color = kind.map_or(theme::kind::FOLDER, ContentKind::color);
    let fill = if selected {
        theme::ACCENT.gamma_multiply(0.4)
    } else if response.hovered() {
        theme::BG_HOVER
    } else if kind.is_some() {
        theme::BG_WIDGET
    } else {
        egui::Color32::TRANSPARENT
    };
    painter.rect_filled(rect, 6.0, fill);
    let top = egui::Rect::from_min_size(rect.min, egui::vec2(size, size)).shrink(4.0);
    if kind.is_some() {
        painter.rect_filled(top, 4.0, egui::Color32::from_rgb(37, 38, 46));
        let line = egui::Rect::from_min_max(top.left_bottom() - egui::vec2(0.0, 2.0), top.right_bottom());
        painter.rect_filled(line, 1.0, color);
    }
    match picture {
        Picture::Image(texture, aspect) => {
            let fit = egui::vec2(aspect.min(1.0), (1.0 / aspect).min(1.0)) * (top.width() - 2.0);
            let at = egui::Rect::from_center_size(top.center() - egui::vec2(0.0, 1.0), fit);
            let all = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
            painter.image(texture, at, all, egui::Color32::WHITE);
        }
        Picture::Wave(peaks, seconds) => {
            let step = (top.width() - 12.0) / peaks.len().max(1) as f32;
            let loudest = peaks.iter().copied().fold(0.01, f32::max);
            for (i, peak) in peaks.iter().enumerate() {
                let half = (peak / loudest * top.height() * 0.3).max(0.5);
                let x = top.left() + 6.0 + (i as f32 + 0.5) * step;
                let y = egui::Rangef::new(top.center().y - half, top.center().y + half);
                painter.vline(x, y, egui::Stroke::new((step * 0.6).max(1.0), theme::kind::SOUND));
            }
            let text = if seconds < 10.0 { format!("{seconds:.1} s") } else { format!("{seconds:.0} s") };
            let at = top.right_top() + egui::vec2(-5.0, 4.0);
            let font = egui::FontId::proportional(10.5);
            painter.text(at, egui::Align2::RIGHT_TOP, text, font, theme::TEXT_DIM);
        }
        Picture::Icon(icon, color) => {
            let font = egui::FontId::proportional(size * if kind.is_some() { 0.42 } else { 0.72 });
            painter.text(top.center(), egui::Align2::CENTER_CENTER, icon, font, color);
        }
    }
    let font = egui::FontId::proportional(12.0);
    let galley = theme::fitted(ui, &name, font, theme::TEXT, size - 10.0, 2);
    let at = rect.left_top() + egui::vec2(6.0, size + 2.0);
    ui.painter().galley(at, galley, theme::TEXT);
    match kind {
        Some(kind) if !ui.ctx().dragged_id().is_some_and(|d| d == id) => response.on_hover_ui(|ui| {
            ui.label(egui::RichText::new(&name).strong());
            ui.weak(format!("{} · {path}", kind.label()));
            match kind {
                ContentKind::Level | ContentKind::Sequence => ui.weak("Double-click to open"),
                _ if kind.can_place() => ui.weak("Drag into the level, or double-click"),
                _ => ui.weak("Choose it in the settings of an object"),
            };
        }),
        _ => response,
    }
}

fn naming_window(ctx: &egui::Context, content: &mut Content) -> Option<Action> {
    let (existing, mut name) = content.naming.take()?;
    let (mut open, mut done) = (true, false);
    egui::Window::new(if existing.is_some() { "Rename" } else { "New folder" })
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let place = existing.as_deref().map_or(content.folder.as_str(), parent);
            ui.label(format!("In {}", join("Assets", place).trim_end_matches('/')));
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
    let ending = if from.ends_with(&format!(".{PREFAB_EXTENSION}")) {
        Some(format!(".{PREFAB_EXTENSION}"))
    } else if from.ends_with(&format!(".{WIDGET_EXTENSION}")) {
        Some(format!(".{WIDGET_EXTENSION}"))
    } else {
        file_name(&from).rsplit_once('.').map(|(_, ending)| format!(".{ending}"))
    };
    let name = match ending {
        Some(ending) if is_file && !name.ends_with(&ending) => format!("{name}{ending}"),
        _ => name.to_owned(),
    };
    let to = join(parent(&from), &name);
    (to != from).then_some(Action::Move { from, to })
}

/// Assets > Meshes > Kitchen
fn breadcrumbs(ui: &mut egui::Ui, content: &mut Content) -> Option<Action> {
    let mut steps = vec![String::new()];
    for part in content.folder.split('/').filter(|p| !p.is_empty()) {
        steps.push(join(steps.last().map_or("", String::as_str), part));
    }
    let mut action = None;
    ui.spacing_mut().item_spacing.x = 2.0;
    for (i, step) in steps.iter().enumerate() {
        if i > 0 {
            ui.label(egui::RichText::new(icons::CARET_RIGHT).size(11.0).color(theme::TEXT_DIM));
        }
        let last = i + 1 == steps.len();
        let color = if last { egui::Color32::WHITE } else { theme::TEXT_DIM };
        let text = egui::RichText::new(shown_name(step, None)).color(color);
        let response = ui.add(egui::Button::new(text).fill(egui::Color32::TRANSPARENT));
        if response.clicked() {
            action = Some(Action::Show(step.clone()));
        }
        if response.dnd_hover_payload::<DraggedAsset>().is_some() {
            theme::drop_mark(ui, response.rect);
        }
        if let Some(dragged) = response.dnd_release_payload::<DraggedAsset>() {
            action = into_folder(&dragged.0, step);
        }
    }
    action
}

fn panel(ui: &mut egui::Ui, content: &mut Content, editing: bool, pictures: Pictures) -> Option<Action> {
    let mut action = naming_window(ui.ctx(), content);
    ui.horizontal(|ui| {
        let allowed = editing && !is_fixed(&content.folder);
        let button = egui::Button::new(format!("{}  New folder", icons::FOLDER_PLUS));
        if ui.add_enabled(allowed, button).on_hover_text("Inside the folder that's open").clicked() {
            content.naming = Some((None, String::new()));
        }
        let button = egui::Button::new(format!("{}  New widget", icons::LAYOUT));
        if ui.add_enabled(allowed, button).on_hover_text("Inside the folder that's open").clicked() {
            action = Some(Action::NewWidget(content.folder.clone()));
        }
        if theme::icon_button(ui, icons::ARROWS_CLOCKWISE, "Look for new files").clicked() {
            content.scanned = false;
        }
        ui.separator();
        // Scrolls if it's long, so that searching stays within reach.
        let width = (ui.available_width() - 440.0).max(80.0);
        egui::ScrollArea::horizontal()
            .id_salt("breadcrumbs")
            .max_width(width)
            .stick_to_right(true)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                action = ui.horizontal(|ui| breadcrumbs(ui, content)).inner.or(action.take());
            });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().slider_width = 70.0;
            ui.add(egui::Slider::new(&mut content.tile, 64.0..=168.0).show_value(false))
                .on_hover_text("Size of the pictures");
            theme::search_field(ui, &mut content.search, "Search", 170.0);
            ui.spacing_mut().item_spacing.x = 2.0;
            for kind in [
                ContentKind::Level,
                ContentKind::Image,
                ContentKind::Sound,
                ContentKind::Prefab,
                ContentKind::Model,
            ] {
                let on = content.only == Some(kind);
                let hint = format!("Only {}s, also from the folders inside this one", kind.label().to_lowercase());
                if theme::toggle(ui, on, kind.icon(), &hint).clicked() {
                    content.only = (!on).then_some(kind);
                }
            }
        });
    });
    ui.add_space(2.0);
    egui::SidePanel::left("content_folders")
        .default_width(230.0)
        .frame(egui::Frame::default().inner_margin(egui::Margin { right: 6, ..default() }))
        .show_inside(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                action = folder_tree(ui, content, "", 0).or(action.take());
            });
        });
    let frame = egui::Frame::default().inner_margin(egui::Margin { left: 8, ..default() });
    egui::CentralPanel::default().frame(frame).show_inside(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let search = content.search.trim().to_lowercase();
            let deep = !search.is_empty() || content.only.is_some();
            let shown = |path: &str| match deep {
                false => parent(path) == content.folder,
                true => {
                    let inside = content.folder.is_empty()
                        || after_move(path, &content.folder, "").is_some_and(|rest| !rest.is_empty());
                    inside && file_name(path).to_lowercase().contains(&search)
                }
            };
            let only = content.only;
            let folders: Vec<String> =
                content.folders.iter().filter(|f| only.is_none() && shown(f)).cloned().collect();
            let files: Vec<ContentEntry> = content
                .files
                .iter()
                .filter(|f| only.is_none_or(|only| only == f.kind) && shown(&f.path))
                .cloned()
                .collect();
            if folders.is_empty() && files.is_empty() {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new(if deep {
                        "Nothing found in this folder"
                    } else {
                        "This folder is empty.\nPut .glb models, textures, sounds or videos in it, or save objects from the Outliner as assets."
                    }).color(theme::TEXT_DIM));
                });
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                for (path, kind) in folders
                    .iter()
                    .map(|f| (f, None))
                    .chain(files.iter().map(|f| (&f.path, Some(f.kind))))
                {
                    let selected = content.selected.as_ref() == Some(path);
                    let response = tile(ui, path, kind, content.tile, selected, pictures);
                    if response.clicked() || response.secondary_clicked() {
                        content.selected = Some(path.clone());
                    }
                    if std::mem::take(&mut content.scroll_to_selected) {
                        if selected { response.scroll_to_me(None) } else { content.scroll_to_selected = true }
                    }
                    action = handle(ui, content, &response, path, kind).or(action.take());
                    if response.double_clicked() {
                        action = match kind {
                            None => Some(Action::Show(path.clone())),
                            Some(ContentKind::Level) => Some(Action::OpenLevel(path.clone())),
                            Some(ContentKind::Sequence) => Some(Action::OpenSequence(path.clone())),
                            Some(ContentKind::Widget) => Some(Action::OpenWidget(path.clone())),
                            Some(ContentKind::Sound) => Some(Action::Listen(path.clone())),
                            Some(kind) if kind.can_place() => Some(Action::Place(path.clone())),
                            _ => None,
                        };
                    }
                }
            });
            content.scroll_to_selected = false;
        });
    });
    action
}

pub fn content_browser(
    ui: &mut egui::Ui,
    state: &mut EditorState,
    commands: &mut Commands,
    active: &mut ActiveSequence,
    (thumbs, images): (&mut Thumbnails, &Assets<Image>),
    editing: bool,
) {
    let root = assets_root();
    if !state.content.scanned {
        state.content.scan(&root);
    }
    let mut pictures = |path: &str, kind| thumbs.picture(path, kind, images);
    let Some(action) = panel(ui, &mut state.content, editing, &mut pictures) else {
        return;
    };
    let result = match action {
        Action::NewFolder(_)
        | Action::NewWidget(_)
        | Action::Delete(_)
        | Action::Move { .. }
        | Action::Place(_)
        | Action::PlaceAnimated(_)
            if !editing =>
        {
            Err("Stop playing first".to_owned())
        }
        Action::Show(folder) => {
            state.content.show(&folder);
            return;
        }
        Action::AskFolder(folder) => {
            state.content.show(&folder);
            state.content.naming = Some((None, String::new()));
            return;
        }
        Action::NewFolder(path) => create_folder(&root, &path).map(|()| {
            state.content.show(parent(&path));
            format!("Created {path}")
        }),
        Action::Delete(path) => delete_folder(&root, &path).map(|()| format!("Deleted {path}")),
        Action::Move { from, to } => move_asset(&root, &from, &to).map(|count| {
            if let Some(folder) = after_move(&state.content.folder, &from, &to) {
                state.content.folder = folder;
            }
            let status = format!("Moved {from} to {to} (files corrected: {count})");
            commands.queue(move |world: &mut World| follow_move(world, &from, &to));
            status
        }),
        Action::Place(path) => {
            state.placing = Some(Placing { path, pixel: None, animated: false });
            return;
        }
        Action::PlaceAnimated(path) => {
            state.placing = Some(Placing { path, pixel: None, animated: true });
            return;
        }
        Action::Listen(path) => return listen_to_file(commands, &path),
        Action::OpenLevel(path) => {
            state.leaving = Some(Leaving::new(Leave::Open(root.join(path))));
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
        Action::OpenWidget(path) => {
            state.open_widget = Some(path);
            return;
        }
        Action::NewWidget(folder) => new_widget(&root, &folder).map(|path| {
            state.content.show(&folder);
            let status = format!("Created {path}");
            state.open_widget = Some(path);
            status
        }),
    };
    state.content.scanned = false;
    state.status = result.unwrap_or_else(|e| e);
}

/// An empty widget, "NewWidget.widget.ron" or the first such name that's free.
/// Gives its path in `assets/`.
fn new_widget(root: &Path, folder: &str) -> Result<String, String> {
    let name = |n: usize| {
        let number = if n == 1 { String::new() } else { n.to_string() };
        join(folder, &format!("NewWidget{number}.{WIDGET_EXTENSION}"))
    };
    let path = (1..).map(name).find(|path| !root.join(path).exists()).unwrap_or_default();
    Widget::default().save(&root.join(&path))?;
    Ok(path)
}

/// New files can arrive while the window is in the background.
pub fn look_for_new_files(
    mut focus: EventReader<bevy::window::WindowFocused>,
    mut state: ResMut<EditorState>,
) {
    if focus.read().any(|event| event.focused) {
        state.content.scanned = false;
    }
}

// ---------------------------------------------------------------------------
// Into the level
// ---------------------------------------------------------------------------

/// What placing this file adds, around 0, 0, 0 on the floor.
fn objects_of(path: &str, animated: bool) -> Result<Vec<LevelObjectData>, String> {
    let kind = kind_of(file_name(path));
    let one = |kind, height: f32| {
        let name = shown_name(path, Some(kind_of(file_name(path))));
        LevelObjectData::new(name, Transform::from_xyz(0.0, height, 0.0), kind)
    };
    Ok(match kind {
        ContentKind::Prefab => Prefab::load(&assets_root().join(path))?.objects,
        ContentKind::Model => {
            let model = ObjectKind::Model { path: path.to_owned(), animated, autoplay: None };
            let model = one(model, 0.0);
            vec![if animated { model.with_blob_shadow() } else { model.with_static() }]
        }
        ContentKind::Sound => vec![one(ObjectKind::Sound(SoundSource::ambient(path)), 1.0)],
        ContentKind::Video => vec![one(ObjectKind::Tv { video: Some(path.to_owned()), camera: None }, 0.0)],
        ContentKind::Widget => vec![one(ObjectKind::Widget(PlacedWidget { path: path.to_owned(), ..default() }), 0.0)],
        _ => return Err(format!("{} can't be placed in a level", file_name(path))),
    })
}

/// How far objects made around 0, 0, 0 have to move to be where the mouse
/// points. On a wall or ceiling the lowest one's middle goes there.
fn way_to(objects: &[LevelObjectData], point: Vec3, normal: Vec3) -> Vec3 {
    let on_floor = normal.y > 0.5;
    let lowest = objects.iter().map(|o| o.transform.translation[1]).fold(f32::INFINITY, f32::min);
    let up = if on_floor { 0.0 } else { -lowest };
    point + Vec3::Y * up
}

/// What's being dragged into the viewport, shown where it would go.
#[derive(Component)]
pub struct Preview(String);

fn show_preview(world: &mut World, path: String, objects: Vec<LevelObjectData>, at: Vec3) {
    let root = world
        .spawn((Name::new("Preview"), Preview(path), EditorHidden, Transform::from_translation(at), Visibility::default()))
        .id();
    // Horror levels are dark; what's in your hand shouldn't be.
    let lamp = Ps2PointLight { intensity: 1.2, range: 4.0, mode: LightMobility::Dynamic, ..default() };
    world.spawn((lamp, Transform::from_xyz(0.0, 2.2, 0.0), Visibility::default(), ChildOf(root)));
    for mut object in objects {
        // Only its looks. It isn't part of the level yet.
        object.static_geometry = false;
        (object.blob_shadow, object.physics, object.actor) = (None, None, None);
        let id = spawn_object(world, &object);
        world.entity_mut(id).remove::<(LevelObject, ListOrder)>().insert(ChildOf(root));
    }
}

/// Puts what was dropped in the viewport on the surface under the mouse.
pub fn place_assets(
    mut state: ResMut<EditorState>,
    mut commands: Commands,
    mut ray_cast: MeshRayCast,
    target: Res<Ps2RenderTarget>,
    cameras: Query<(&Camera, &GlobalTransform), With<EditorCamera>>,
    ignore: Query<(), Or<(With<Effect>, With<EditorHidden>)>>,
    parents: Query<&ChildOf>,
    mut previews: Query<(Entity, &Preview, &mut Transform)>,
) {
    let dragged = state.dragged_in.take();
    for (entity, preview, _) in &previews {
        if state.placing.is_some() || dragged.as_ref().is_none_or(|d| d.path != preview.0) {
            commands.entity(entity).despawn();
        }
    }
    let is_preview = state.placing.is_none();
    let Some(placing) = state.placing.take().or(dragged) else { return };
    let pixel = placing.pixel.unwrap_or(target.size.as_vec2() / 2.0);
    let Ok((camera, at)) = cameras.single() else { return };
    let Ok(ray) = camera.viewport_to_world(at, pixel) else { return };
    let filter = |e: Entity| !ignore.contains(e) && !previews.contains(parents.root_ancestor(e));
    let settings = MeshRayCastSettings::default().with_filter(&filter);
    let hit = ray_cast.cast_ray(ray, &settings).first().map(|(e, hit)| (*e, hit.point, hit.normal));
    if kind_of(file_name(&placing.path)) == ContentKind::Image {
        let on = hit.map(|(entity, ..)| parents.root_ancestor(entity));
        let path = placing.path;
        commands.queue(move |world: &mut World| drop_texture(world, on, path, is_preview));
        return;
    }
    let mut objects = match objects_of(&placing.path, placing.animated) {
        Ok(objects) => objects,
        Err(e) => {
            state.status = e;
            return;
        }
    };
    let hit = hit.map(|(_, point, normal)| (point, normal));
    let (point, normal) = hit.filter(|(point, _)| point.distance(ray.origin) < 60.0).unwrap_or_else(|| {
        // Nothing there: on the ground, not too far away.
        let reach = if ray.direction.y < -0.1 { -ray.origin.y / ray.direction.y } else { 5.0 };
        let point = ray.origin + ray.direction * reach.clamp(1.0, 15.0);
        (point.with_y(point.y.min(0.0)), Vec3::Y)
    });
    let way = way_to(&objects, point, normal);
    if is_preview {
        match previews.iter_mut().find(|(_, preview, _)| preview.0 == placing.path) {
            Some((.., mut transform)) => transform.translation = way,
            None => commands.queue(move |world: &mut World| show_preview(world, placing.path, objects, way)),
        }
        return;
    }
    for object in &mut objects {
        let at = Vec3::from_array(object.transform.translation) + way;
        object.transform.translation = at.to_array();
    }
    let name = shown_name(&placing.path, Some(kind_of(file_name(&placing.path))));
    state.status = format!("Placed {name}");
    commands.queue(move |world: &mut World| add_objects(world, objects, &name));
}

/// A texture let go over an object, or only held over it (`is_preview`).
fn drop_texture(world: &mut World, on: Option<Entity>, path: String, is_preview: bool) {
    let name = file_name(&path).to_owned();
    let data = on.and_then(|on| Some((on, object_data(world.get_entity(on).ok()?)?)));
    let data = data.filter(|(_, data)| !data.locked).and_then(|(on, mut data)| {
        *texture_of(&mut data)? = Some(path.clone());
        Some((on, data))
    });
    let mut state = world.resource_mut::<EditorState>();
    let Some((on, data)) = data else {
        state.status = format!("Let go of {name} over a shape or model to put it on that");
        return;
    };
    state.status = format!("Put {name} on {}", data.name);
    if is_preview {
        return;
    }
    state.selected.set([on]);
    apply_object(world, on, &data);
}

/// The texture of a shape, or the one a model gets instead of its own.
fn texture_of(data: &mut LevelObjectData) -> Option<&mut Option<String>> {
    match &mut data.kind {
        ObjectKind::Primitive { texture, .. } => Some(texture),
        ObjectKind::Model { .. } => Some(&mut data.look.texture),
        _ => None,
    }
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
        let kind = |path: &str| ObjectKind::Tv { video: Some(path.into()), camera: None };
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
                let mut pictures = |_: &str, kind: ContentKind| Picture::Icon(kind.icon(), kind.color());
                action = panel(ui, content, true, &mut pictures).or(action.take());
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
    fn moving_corrects_prefabs_even_inside_what_moves() {
        let root = assets("prefab");
        let model = ObjectKind::Model { path: "models/sofa.glb".into(), animated: false, autoplay: None };
        let sofa = LevelObjectData::new("Sofa", Transform::from_xyz(4.0, 0.5, 2.0), model);
        let prefab = Prefab::new(vec![sofa]);
        assert_eq!(prefab.objects[0].transform.translation, [0.0, 0.5, 0.0]);
        prefab.save(&root.join("models/Sofa.prefab.ron")).unwrap();
        assert_eq!(kind_of("Sofa.prefab.ron"), ContentKind::Prefab);

        assert_eq!(move_asset(&root, "models", "Meshes"), Ok(2));
        let mut moved = Prefab::load(&root.join("Meshes/Sofa.prefab.ron")).unwrap();
        assert_eq!(moved.objects[0].kind.asset_path_mut().unwrap(), "Meshes/sofa.glb");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn placed_where_the_mouse_points() {
        let lamp = |y| LevelObjectData::new("Lamp", Transform::from_xyz(0.0, y, 0.0), ObjectKind::Empty);
        let objects = [lamp(2.5), lamp(2.0)];
        let on_floor = Vec3::new(1.0, 0.2, 3.0);
        assert_eq!(way_to(&objects, on_floor, Vec3::Y), on_floor);
        // The lowest one goes exactly there.
        let on_wall = way_to(&objects, Vec3::new(1.0, 1.5, 3.0), Vec3::X);
        assert_eq!(on_wall, Vec3::new(1.0, -0.5, 3.0));
    }

    #[test]
    fn click_and_drag_in_the_panel() {
        let root = assets("panel");
        let mut content = Content::default();
        content.scan(&root);
        let ctx = egui::Context::default();
        ctx.set_fonts(theme::fonts());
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
        // The first one is in the tree.
        let find = |texts: &[(String, egui::Pos2)], text: &str| {
            texts.iter().find(|(t, _)| t == text).unwrap_or_else(|| panic!("{text} in {texts:?}")).1
        };

        let models = find(&texts, "Models");
        frame(&ctx, &mut content, vec![egui::Event::PointerMoved(models)]);
        frame(&ctx, &mut content, vec![button(models, true)]);
        let (action, _) = frame(&ctx, &mut content, vec![button(models, false)]);
        assert_eq!(action, Some(Action::Show("models".into())));

        content.folder = "models".into();
        let (_, texts) = frame(&ctx, &mut content, vec![]);
        let (sofa, kitchen) = (find(&texts, "Sofa"), find(&texts, "Kitchen"));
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
