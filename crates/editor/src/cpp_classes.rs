//! The game's C++ classes in the editor, as Unreal's New C++ Class wizard and
//! the Content Browser's C++ Classes folder:
//!
//! * **Tools > New C++ Class**: a window to choose the class it builds on
//!   (Actor, Pawn, Character) and a name. Create Class makes its `.h` and
//!   `.cpp` in the game's classes folder and lists it in the game's classes
//!   file (`nos_build_tool::new_class`), opens both in the code editor (Visual
//!   Studio, else VS Code: never in a test or a run nobody is at), and builds
//!   (Build C++): Hot Reload then brings the class in, and it's in Assets >
//!   C++ Classes.
//! * **Assets > C++ Classes** (`content`): the classes of the game's libraries,
//!   a tile each, with the class each builds on and its header. Dragged into
//!   the level (or Place in the level) one is placed as an Empty with the
//!   class, as Create > Custom Scripts does; a double-click opens its header.

use std::path::PathBuf;

use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};
use nos_build_tool::{ClassFiles, GameSources, ParentClass};
use nos_engine::{
    actor::{cpp::CppGameLibraries, ActorRegistry},
    project::project_dir,
};

use crate::{
    build_cpp::open_files_in_code_editor,
    theme::{self, icons},
    toast::ToastKind,
    ui::EditorState,
};

/// The C++ Classes folder in Assets, as its path there. A `:` can't be in a
/// file's name on Windows, so no folder of `assets/` is called this.
pub const CLASSES_FOLDER: &str = ":C++ Classes";
/// Its name as it's shown (and given in flags: `--folder "C++ Classes"`).
pub const CLASSES_NAME: &str = "C++ Classes";

/// A class's path in Assets (`:C++ Classes/Door`).
pub fn class_path(name: &str) -> String {
    format!("{CLASSES_FOLDER}/{name}")
}

/// The class a path in Assets is, if it's one.
pub fn class_in(path: &str) -> Option<&str> {
    path.strip_prefix(CLASSES_FOLDER)?.strip_prefix('/').filter(|name| !name.is_empty())
}

/// A path as a flag gives it ("C++ Classes/Door") as Assets has it.
pub fn from_shown(path: &str) -> String {
    match path.strip_prefix(CLASSES_NAME) {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{CLASSES_FOLDER}{rest}"),
        _ => path.to_owned(),
    }
}

/// One class in C++ Classes.
#[derive(Clone, Debug, PartialEq)]
pub struct CppClassEntry {
    pub name: String,
    /// Its `.h` and `.cpp`, and the class it builds on, as found in the game's sources.
    pub files: ClassFiles,
    /// Its header as it's said ("src/Door.h"), or "".
    pub header_shown: String,
}

impl CppClassEntry {
    /// The line under its name in its tooltip: "C++ class · nos::Pawn · src/Guard.h".
    pub fn about(&self) -> String {
        let mut said = vec!["C++ class".to_string()];
        said.extend(self.files.parent.clone());
        if !self.header_shown.is_empty() {
            said.push(self.header_shown.clone());
        }
        said.join(" · ")
    }

    /// The file a double-click opens: its header, else its source.
    pub fn code_file(&self) -> Option<PathBuf> {
        self.files.header.clone().or_else(|| self.files.source.clone())
    }
}

/// The game's C++ classes as C++ Classes shows them, found again when the
/// libraries' classes change (a Hot Reload) or Assets looks for new files.
#[derive(Default)]
pub struct CppClassList {
    names: Vec<String>,
    pub entries: Vec<CppClassEntry>,
}

impl CppClassList {
    /// `names`: the classes of the game's libraries. Their files are looked
    /// for again only if those changed, or `again`.
    pub fn follow(&mut self, names: Vec<String>, again: bool) {
        if names == self.names && !again {
            return;
        }
        let sources = GameSources::find(&project_dir()).ok();
        self.entries = names
            .iter()
            .map(|name| {
                let files = sources.as_ref().map(|s| s.files_of(name)).unwrap_or_default();
                let header_shown = match (&sources, &files.header) {
                    (Some(sources), Some(header)) => sources.shown(header),
                    _ => String::new(),
                };
                CppClassEntry { name: name.clone(), files, header_shown }
            })
            .collect();
        self.names = names;
    }

    pub fn get(&self, name: &str) -> Option<&CppClassEntry> {
        self.entries.iter().find(|e| e.name == name)
    }
}

/// The classes of the game's libraries that loaded, in order, each once.
pub fn library_classes(libraries: Option<&CppGameLibraries>) -> Vec<String> {
    let mut names: Vec<String> = libraries
        .into_iter()
        .flat_map(|l| l.0.iter())
        .filter_map(|loaded| loaded.as_ref().ok())
        .flat_map(|game| game.classes.iter().cloned())
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

// ---------------------------------------------------------------------------
// Tools > New C++ Class
// ---------------------------------------------------------------------------

/// The New C++ Class window, while it's open (in [`EditorState`]).
pub struct NewClassWindow {
    pub parent: ParentClass,
    pub name: String,
    /// Where the game's classes are, or why that isn't known.
    sources: Result<GameSources, String>,
    /// The classes file a class is listed in (found once, as it opens).
    listed_in: Option<PathBuf>,
    /// The name last checked, and what was found.
    checked: Option<(String, Result<(), String>)>,
    focus: bool,
}

/// The name a new class on `parent` starts with.
pub fn default_name(parent: ParentClass) -> String {
    format!("New{}", parent.name())
}

impl NewClassWindow {
    pub fn new(name: Option<String>) -> Self {
        let parent = ParentClass::default();
        let sources = GameSources::find(&project_dir());
        let listed_in = sources.as_ref().ok().map(|s| s.classes_file().unwrap_or_else(|| s.folder.join(format!("{}.cpp", s.name))));
        Self { parent, name: name.unwrap_or_else(|| default_name(parent)), sources, listed_in, checked: None, focus: true }
    }

    /// Whether a class can be made with the name typed; why not. Looked at
    /// again only when the name changes.
    fn check(&mut self, taken: &[String]) -> Result<(), String> {
        let name = self.name.trim().to_owned();
        if let Some((checked, result)) = &self.checked {
            if *checked == name {
                return result.clone();
            }
        }
        let result = match &self.sources {
            Ok(sources) => sources.check_new_class(&name, taken),
            Err(why) => Err(why.clone()),
        };
        self.checked = Some((name, result.clone()));
        result
    }

    /// Chooses `parent`; the name follows it while it's still the one given.
    pub fn choose(&mut self, parent: ParentClass) {
        if self.name == default_name(self.parent) {
            self.name = default_name(parent);
        }
        self.parent = parent;
    }
}

/// Tools > New C++ Class: opens its window (`name` typed in it already, for
/// `--new-cpp-class`).
pub fn open_new_class(world: &mut World, name: Option<String>) {
    world.resource_mut::<EditorState>().new_cpp_class = Some(NewClassWindow::new(name));
}

/// The classes there are, by name, so a new one doesn't take a name of theirs.
fn taken(registry: Option<&ActorRegistry>) -> Vec<String> {
    registry.map(|r| r.0.keys().cloned().collect()).unwrap_or_default()
}

/// The New C++ Class window: the class it builds on, its name, what it makes;
/// Create Class or Cancel.
pub fn ui_new_cpp_class(mut contexts: EguiContexts, mut state: ResMut<EditorState>, registry: Option<Res<ActorRegistry>>, mut commands: Commands) {
    if state.new_cpp_class.is_none() {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut() else { return };
    let taken = taken(registry.as_deref());
    let window = state.new_cpp_class.as_mut().expect("open");
    let mut answer = None;
    let modal = egui::Modal::new("new_cpp_class".into()).show(ctx, |ui| {
        ui.set_width(460.0);
        ui.label(egui::RichText::new("New C++ Class").font(theme::bold(15.0)));
        ui.add_space(8.0);
        theme::menu_heading(ui, "PARENT CLASS");
        for parent in ParentClass::ALL {
            if parent_row(ui, parent, window.parent == parent) {
                window.choose(parent);
            }
        }
        ui.add_space(8.0);
        theme::menu_heading(ui, "NAME");
        let field = ui.add(egui::TextEdit::singleline(&mut window.name).desired_width(f32::INFINITY).hint_text("Lamp"));
        if std::mem::take(&mut window.focus) {
            field.request_focus();
        }
        let checked = window.check(&taken);
        ui.add_space(4.0);
        match (&checked, &window.sources) {
            (Ok(()), Ok(sources)) => {
                let (header, source) = sources.new_files(window.name.trim());
                let listed = window.listed_in.as_deref().map(|f| sources.shown(f)).unwrap_or_default();
                let said = format!("Makes {} and {}, listed in {listed}, then builds it", sources.shown(&header), sources.shown(&source));
                ui.label(egui::RichText::new(said).color(theme::TEXT_DIM));
            }
            (Err(why), _) => {
                ui.label(egui::RichText::new(format!("{}  {why}", icons::WARNING)).color(theme::STOP));
            }
            (Ok(()), Err(_)) => {}
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let can = checked.is_ok();
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if theme::tool_button(ui, "Create Class", theme::ACCENT_FILL, can).clicked() || (enter && can) {
                answer = Some(true);
            }
            if ui.button("Cancel").clicked() {
                answer = Some(false);
            }
        });
    });
    if modal.should_close() && answer.is_none() {
        answer = Some(false);
    }
    match answer {
        Some(true) => {
            let window = state.new_cpp_class.take().expect("open");
            let (name, parent) = (window.name.trim().to_owned(), window.parent);
            commands.queue(move |world: &mut World| create_class(world, &name, parent));
        }
        Some(false) => state.new_cpp_class = None,
        None => {}
    }
}

/// One class to build on, as a radio button with what it is. True if chosen.
fn parent_row(ui: &mut egui::Ui, parent: ParentClass, chosen: bool) -> bool {
    let icon = match parent {
        ParentClass::Actor => icons::CUBE,
        ParentClass::Pawn => icons::PERSON_SIMPLE,
        ParentClass::Character => icons::PERSON_SIMPLE_WALK,
    };
    let fill = if chosen { theme::SELECTED } else { egui::Color32::TRANSPARENT };
    let shown = egui::Frame::new().fill(fill).corner_radius(4).inner_margin(egui::Margin::symmetric(6, 4)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let radio = ui.add(egui::RadioButton::new(chosen, ""));
            ui.label(egui::RichText::new(icon).size(18.0).color(theme::kind::EVENT));
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(parent.cpp_name()).strong().color(theme::TEXT));
                ui.label(egui::RichText::new(parent.about()).small().color(theme::TEXT_DIM));
            });
            radio.clicked()
        })
        .inner
    });
    let row = ui.interact(shown.response.rect, ui.id().with(("new_class_parent", parent.name())), egui::Sense::click());
    shown.inner || row.clicked()
}

/// Create Class: makes the class's files and lists it, says so, opens them in
/// the code editor, builds the game's C++ (Hot Reload brings the class in)
/// and shows C++ Classes. A name that can't be used says why and makes nothing.
pub fn create_class(world: &mut World, name: &str, parent: ParentClass) {
    let taken = taken(world.get_resource::<ActorRegistry>());
    let made = GameSources::find(&project_dir()).and_then(|sources| {
        let made = sources.add_class(name, parent, &taken)?;
        Ok((made, sources))
    });
    let (made, sources) = match made {
        Ok(made) => made,
        Err(why) => {
            world.resource_mut::<EditorState>().toasts.push(ToastKind::Fail, format!("Couldn't make the class {name}"), why);
            return;
        }
    };
    info!("Made the C++ class {name} ({}): {} and {}", parent.name(), made.header.display(), made.source.display());
    let files = format!("{} and {}", sources.shown(&made.header), sources.shown(&made.source));
    {
        let mut state = world.resource_mut::<EditorState>();
        match &made.not_listed {
            None => {
                let listed = format!("{files}, listed in {}", sources.shown(&made.classes_file));
                state.toasts.push(ToastKind::Success, format!("Made the C++ class {name}"), listed);
            }
            Some(why) => {
                warn!("{name} isn't listed in {}: {why}", made.classes_file.display());
                state.toasts.push(ToastKind::Fail, format!("Made {files}, but couldn't list {name}"), why.clone());
            }
        }
        if let Err(why) = open_files_in_code_editor(&[made.header.clone(), made.source.clone()]) {
            state.toasts.fail(why);
        }
        // Shown in C++ Classes once it's built and loaded.
        state.cpp_build.has_cpp = true;
        state.content.reveal(&class_path(name));
    }
    crate::build_cpp::start_build(world);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classes_have_paths_no_asset_can_have() {
        assert_eq!(class_path("Door"), ":C++ Classes/Door");
        assert_eq!(class_in(":C++ Classes/Door"), Some("Door"));
        assert_eq!((class_in(":C++ Classes"), class_in(":C++ Classes/"), class_in("Meshes/Door.glb")), (None, None, None));
        assert_eq!(from_shown("C++ Classes"), CLASSES_FOLDER);
        assert_eq!(from_shown("C++ Classes/Door"), ":C++ Classes/Door");
        assert_eq!(from_shown("C++ Classes Old/x.glb"), "C++ Classes Old/x.glb", "a folder of assets");
    }

    #[test]
    fn the_name_follows_the_class_it_builds_on_until_its_typed() {
        let mut window = NewClassWindow::new(None);
        assert_eq!((window.parent, window.name.as_str()), (ParentClass::Actor, "NewActor"));
        window.choose(ParentClass::Character);
        assert_eq!(window.name, "NewCharacter");
        window.name = "Lamp".into();
        window.choose(ParentClass::Pawn);
        assert_eq!((window.parent, window.name.as_str()), (ParentClass::Pawn, "Lamp"));
    }

    #[test]
    fn a_name_in_use_or_wrong_cant_be_made() {
        let dir = std::env::temp_dir().join(format!("editor_new_class_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("CMakeLists.txt"), "nos_add_game(Game src)\n").unwrap();
        let mut window = NewClassWindow { sources: GameSources::find(&dir), ..NewClassWindow::new(Some("Lamp".into())) };
        assert!(window.sources.is_ok());
        assert_eq!(window.check(&[]), Ok(()));
        assert_eq!(window.check(&["Lamp".into()]), Ok(()), "the same name isn't looked at again");
        window.name = " Door ".into();
        assert_eq!(window.check(&["Door".into()]), Err("There's a class called Door already".to_string()));
        window.name = "2D".into();
        assert!(window.check(&[]).is_err());
        let gone = NewClassWindow { sources: GameSources::find(&dir.join("nowhere")), ..NewClassWindow::new(None) };
        assert!(gone.sources.is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_class_says_what_it_builds_on_and_where_it_is() {
        let entry = CppClassEntry {
            name: "Door".into(),
            files: ClassFiles { header: Some("C:/g/src/Door.h".into()), source: Some("C:/g/src/Door.cpp".into()), parent: Some("nos::Pawn".into()) },
            header_shown: "src/Door.h".into(),
        };
        assert_eq!(entry.about(), "C++ class · nos::Pawn · src/Door.h");
        assert_eq!(entry.code_file(), Some(PathBuf::from("C:/g/src/Door.h")));
        let only_source = CppClassEntry { files: ClassFiles { header: None, ..entry.files.clone() }, ..entry.clone() };
        assert_eq!(only_source.code_file(), Some(PathBuf::from("C:/g/src/Door.cpp")));
        let unknown = CppClassEntry { files: ClassFiles::default(), header_shown: String::new(), ..entry };
        assert_eq!((unknown.about().as_str(), unknown.code_file()), ("C++ class", None));
    }
}
