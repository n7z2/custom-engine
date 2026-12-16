//! The menu bar, as Unreal 5.8's level editor: File, Edit, Window, Tools,
//! Build, Select, Actor, Help, with section names in grey capitals and each
//! line's shortcut at its right. Only what this editor can do is listed (what
//! Unreal has and we don't yet: [EDITOR.md](../../../docs/roadmap/EDITOR.md) 1).
//!
//! Every line runs a [`MenuCommand`], and the shortcut it shows is the one that
//! runs the same command from the keyboard ([`menu_shortcuts`]), so the two
//! can't drift apart. The main toolbar's buttons run the same commands
//! (`toolbar`), as Unreal's menus and toolbars share its UI commands.

use std::path::PathBuf;

use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};
use ps2_engine::{prelude::*, sound::SoundVolumes};

use crate::{
    history::{EditorHistory, HistoryRequest},
    layout::{window_menu, EditorLayout, EditorTab},
    selection,
    sound_ui::volume_menu,
    theme::{self, icons},
    ui::{level_files, open_save_as, save_level, EditorState, Leave, Leaving},
};

/// The menus of the bar, in Unreal's order, with our names (rule 15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    File,
    Edit,
    Window,
    Tools,
    Build,
    Select,
    /// What the selected objects can do (Unreal's Actor menu).
    Object,
    Help,
}

impl Menu {
    pub const ALL: [Self; 8] =
        [Self::File, Self::Edit, Self::Window, Self::Tools, Self::Build, Self::Select, Self::Object, Self::Help];

    pub fn name(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Edit => "Edit",
            Self::Window => "Window",
            Self::Tools => "Tools",
            Self::Build => "Build",
            Self::Select => "Select",
            Self::Object => "Object",
            Self::Help => "Help",
        }
    }

    /// `--menu file`: a menu by its name, any case.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name().eq_ignore_ascii_case(name))
    }
}

/// What a new level starts from (Unreal's New Level dialog: Empty Level, Basic...).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Template {
    Empty,
    Demo,
}

/// Everything a line of the menu bar, a button of the main toolbar, or their
/// shortcut does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuCommand {
    NewLevel(Template),
    SaveLevel,
    SaveLevelAs,
    Exit,
    Undo,
    Redo,
    Duplicate,
    Delete,
    BakeLighting,
    SelectAll,
    DeselectAll,
    InvertSelection,
    Rename,
    HideSelected,
    ShowAll,
    DropToFloor,
    /// The toolbar's Play (Alt+P): play in the viewport.
    Play,
    /// The toolbar's Stop while playing (Esc).
    Stop,
    /// Edit > Project Settings: opens its window.
    ProjectSettings,
    /// Edit > Preferences: opens the person's own settings for the editor.
    Preferences,
}

/// A key with its modifiers, e.g. Ctrl+Shift+Z.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub key: KeyCode,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Shortcut {
    pub const fn key(key: KeyCode) -> Self {
        Self { key, ctrl: false, shift: false, alt: false }
    }

    pub const fn ctrl(key: KeyCode) -> Self {
        Self { ctrl: true, ..Self::key(key) }
    }

    pub const fn shift(self) -> Self {
        Self { shift: true, ..self }
    }

    pub const fn alt(self) -> Self {
        Self { alt: true, ..self }
    }

    /// As Unreal writes it: "Ctrl+Alt+S", "Delete", "Esc".
    pub fn text(self) -> String {
        let key = match self.key {
            KeyCode::Escape => "Esc".to_owned(),
            KeyCode::Semicolon => ";".to_owned(),
            key => format!("{key:?}").trim_start_matches("Key").to_owned(),
        };
        let mut text = String::new();
        for (held, name) in [(self.ctrl, "Ctrl+"), (self.shift, "Shift+"), (self.alt, "Alt+")] {
            if held {
                text.push_str(name);
            }
        }
        text + &key
    }

    /// Its key went down this frame with exactly its modifiers held (so H isn't
    /// Ctrl+H, nor Alt+H, which is the front view; AltGr, which winit gives as the
    /// right Alt alone on Windows, + S isn't Ctrl+Alt+S).
    pub fn pressed(self, keys: &ButtonInput<KeyCode>) -> bool {
        let held = |l, r| keys.any_pressed([l, r]);
        keys.just_pressed(self.key)
            && held(KeyCode::ControlLeft, KeyCode::ControlRight) == self.ctrl
            && held(KeyCode::ShiftLeft, KeyCode::ShiftRight) == self.shift
            && held(KeyCode::AltLeft, KeyCode::AltRight) == self.alt
    }
}

impl MenuCommand {
    /// Every command, for the shortcuts.
    pub const ALL: [Self; 21] = [
        Self::NewLevel(Template::Empty),
        Self::NewLevel(Template::Demo),
        Self::SaveLevel,
        Self::SaveLevelAs,
        Self::Exit,
        Self::Undo,
        Self::Redo,
        Self::Duplicate,
        Self::Delete,
        Self::BakeLighting,
        Self::SelectAll,
        Self::DeselectAll,
        Self::InvertSelection,
        Self::Rename,
        Self::HideSelected,
        Self::ShowAll,
        Self::DropToFloor,
        Self::Play,
        Self::Stop,
        Self::ProjectSettings,
        Self::Preferences,
    ];

    /// Its words in the menu (Unreal's lines, in our own words: rule 15).
    pub fn label(self) -> &'static str {
        match self {
            Self::NewLevel(Template::Empty) => "Empty Level",
            Self::NewLevel(Template::Demo) => "Demo Level",
            Self::SaveLevel => "Save Level",
            Self::SaveLevelAs => "Save Level As...",
            Self::Exit => "Exit",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
            Self::Duplicate => "Duplicate",
            Self::Delete => "Delete",
            Self::BakeLighting => "Bake Lighting",
            Self::SelectAll => "Select All",
            Self::DeselectAll => "Deselect All",
            Self::InvertSelection => "Invert Selection",
            Self::Rename => "Rename",
            Self::HideSelected => "Hide Selected",
            Self::ShowAll => "Show All",
            Self::DropToFloor => "Drop to Floor",
            Self::Play => "Play",
            Self::Stop => "Stop",
            Self::ProjectSettings => "Project Settings...",
            Self::Preferences => "Preferences...",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::NewLevel(_) => icons::FILE_PLUS,
            Self::SaveLevel => icons::FLOPPY_DISK,
            Self::SaveLevelAs => "",
            Self::Exit => icons::SIGN_OUT,
            Self::Undo => icons::ARROW_U_UP_LEFT,
            Self::Redo => icons::ARROW_U_UP_RIGHT,
            Self::Duplicate => icons::COPY,
            Self::Delete => icons::TRASH,
            Self::BakeLighting => icons::LIGHTBULB,
            Self::SelectAll => icons::SELECTION_ALL,
            Self::DeselectAll => icons::SELECTION_SLASH,
            Self::InvertSelection => icons::SELECTION_INVERSE,
            Self::Rename => icons::PENCIL_SIMPLE,
            Self::HideSelected => icons::EYE_SLASH,
            Self::ShowAll => icons::EYE,
            Self::DropToFloor => icons::ARROW_LINE_DOWN,
            Self::Play => icons::PLAY,
            Self::Stop => icons::STOP,
            Self::ProjectSettings => icons::GEAR_SIX,
            Self::Preferences => icons::USER_GEAR,
        }
    }

    /// The keys that run it, Unreal's; the first is shown in the menu.
    pub fn shortcuts(self) -> Vec<Shortcut> {
        use KeyCode::*;
        match self {
            Self::NewLevel(Template::Empty) => vec![Shortcut::ctrl(KeyN)],
            Self::SaveLevel => vec![Shortcut::ctrl(KeyS)],
            Self::SaveLevelAs => vec![Shortcut::ctrl(KeyS).alt()],
            Self::Undo => vec![Shortcut::ctrl(KeyZ)],
            Self::Redo => vec![Shortcut::ctrl(KeyY), Shortcut::ctrl(KeyZ).shift()],
            Self::Duplicate => vec![Shortcut::ctrl(KeyD)],
            Self::Delete => vec![Shortcut::key(Delete)],
            Self::BakeLighting => vec![Shortcut::ctrl(Semicolon).shift()],
            Self::SelectAll => vec![Shortcut::ctrl(KeyA)],
            Self::DeselectAll => vec![Shortcut::key(Escape)],
            Self::InvertSelection => vec![Shortcut::ctrl(KeyI)],
            Self::Rename => vec![Shortcut::key(F2)],
            Self::HideSelected => vec![Shortcut::key(KeyH)],
            Self::ShowAll => vec![Shortcut::ctrl(KeyH)],
            Self::DropToFloor => vec![Shortcut::key(End)],
            Self::Play => vec![Shortcut::key(KeyP).alt()],
            // While playing only, so not Unselect All's.
            Self::Stop => vec![Shortcut::key(Escape)],
            Self::NewLevel(Template::Demo) | Self::Exit | Self::ProjectSettings | Self::Preferences => vec![],
        }
    }

    /// Works on the selection or what can be selected (the Content Browser's
    /// selection has its own keys).
    pub fn acts_on_selection(self) -> bool {
        use MenuCommand::*;
        matches!(
            self,
            Duplicate | Delete | Rename | HideSelected | ShowAll | DropToFloor | SelectAll | DeselectAll | InvertSelection
        )
    }

    /// The shortcut as the menu shows it, or "".
    pub fn shortcut_text(self) -> String {
        self.shortcuts().first().map(|s| s.text()).unwrap_or_default()
    }

    /// A toolbar button's tooltip, as Unreal's: its name and shortcut, e.g.
    /// "Save Level (Ctrl+S)"; if it can't run now, why.
    pub fn tooltip(self, now: &MenuContext) -> String {
        let keys = self.shortcut_text();
        let name = if keys.is_empty() { self.label().to_owned() } else { format!("{} ({keys})", self.label()) };
        match self.why_not(now) {
            Some(why) => format!("{name}\n{why}"),
            None => name,
        }
    }

    /// Whether it can run now; if not, why (said when the greyed line is hovered).
    pub fn why_not(self, now: &MenuContext) -> Option<&'static str> {
        use MenuCommand::*;
        let editing = "Not while playing";
        match self {
            Play if now.playing => Some("Already playing"),
            Stop if !now.playing => Some("Not playing"),
            // Project Settings and Preferences can change while playing, as in Unreal.
            NewLevel(_) | Exit | Play | Stop | ProjectSettings | Preferences => None,
            _ if now.playing => Some(editing),
            Undo if now.undo.is_none() && !now.picking_colour => Some("Nothing to undo"),
            Redo if now.redo.is_none() => Some("Nothing to redo"),
            Redo if now.colour_changed => Some("A colour is being picked"),
            Duplicate | Delete | Rename | HideSelected | DropToFloor | DeselectAll if now.selected == 0 => {
                Some("Nothing is selected")
            }
            _ => None,
        }
    }
}

/// What the menus need to know to grey out lines.
#[derive(Clone, Debug, Default)]
pub struct MenuContext {
    pub playing: bool,
    /// How many objects are selected.
    pub selected: usize,
    /// What Undo and Redo would do, e.g. "Move TV".
    pub undo: Option<String>,
    pub redo: Option<String>,
    /// The Content Browser has the keys: Delete, Ctrl+D, F2... are its own.
    pub content_keys: bool,
    /// A menu or popup was open last frame: Esc and the keys were its.
    pub menu_open: bool,
    /// An object picker's eyedropper was on last frame, or the colour picker
    /// had the focus or the mouse: Esc ends it (and only it), the other
    /// shortcuts work as ever.
    pub picking: bool,
    /// The colour picker is open: Undo takes back the colour being picked
    /// first, even with nothing else to undo.
    pub picking_colour: bool,
    /// ...and has changed the colour: nothing to redo after that change.
    pub colour_changed: bool,
}

impl MenuContext {
    pub fn new(playing: bool, state: &EditorState, history: &EditorHistory) -> Self {
        Self {
            playing,
            selected: state.selected.all().len(),
            undo: history.next_label(HistoryRequest::Undo).map(str::to_owned),
            redo: history.next_label(HistoryRequest::Redo).map(str::to_owned),
            content_keys: state.content.has_keys(),
            menu_open: state.menu_open,
            picking: state.eyedropper_on || state.colour_picker.escape,
            picking_colour: state.colour_picker.open,
            colour_changed: state.colour_picker.changed,
        }
    }
}

/// A line of a menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// A section's name, as Unreal's ("LOAD AND SAVE").
    Heading(&'static str),
    Separator,
    Command(MenuCommand),
    /// Icon, label and what's in it.
    Submenu(&'static str, &'static str, Vec<Entry>),
    /// The levels in `assets/levels/`, each opening it.
    LevelList,
    /// The panels and Load Layout (`layout::window_menu`).
    Panels,
    /// The sliders of the sound volumes.
    SoundVolumes,
    /// The viewport's mouse and keys.
    Controls,
}

/// What's in each menu, in Unreal's order and sections.
pub fn entries(menu: Menu) -> Vec<Entry> {
    use Entry::*;
    use MenuCommand as C;
    match menu {
        Menu::File => vec![
            Heading("LEVEL"),
            Submenu(
                icons::FILE_PLUS,
                "New Level",
                vec![Command(C::NewLevel(Template::Empty)), Command(C::NewLevel(Template::Demo))],
            ),
            Submenu(icons::FOLDER_OPEN, "Open Level", vec![LevelList]),
            Command(C::SaveLevel),
            Command(C::SaveLevelAs),
            Separator,
            Command(C::Exit),
        ],
        Menu::Edit => vec![
            Heading("HISTORY"),
            Command(C::Undo),
            Command(C::Redo),
            Separator,
            Heading("EDIT"),
            Command(C::Duplicate),
            Command(C::Delete),
            Separator,
            Heading("SETTINGS"),
            Command(C::Preferences),
            Command(C::ProjectSettings),
        ],
        Menu::Window => vec![Panels],
        Menu::Tools => vec![Heading("AUDIO"), Submenu(icons::SPEAKER_HIGH, "Sound Volumes", vec![SoundVolumes])],
        Menu::Build => vec![Heading("LIGHTING"), Command(C::BakeLighting)],
        Menu::Select => vec![
            Heading("SELECTION"),
            Command(C::SelectAll),
            Command(C::DeselectAll),
            Command(C::InvertSelection),
        ],
        Menu::Object => vec![
            Heading("OBJECT"),
            Submenu(
                icons::PENCIL_SIMPLE,
                "Edit",
                vec![Command(C::Duplicate), Command(C::Delete), Command(C::Rename)],
            ),
            Submenu(icons::EYE, "Visibility", vec![Command(C::HideSelected), Command(C::ShowAll)]),
            Submenu(icons::ARROWS_OUT_CARDINAL, "Transform", vec![Command(C::DropToFloor)]),
        ],
        Menu::Help => vec![Heading("HELP"), Submenu(icons::KEYBOARD, "Editor Controls", vec![Controls])],
    }
}

/// The commands in a list of lines, submenus too, in order.
#[cfg(test)]
pub fn commands_in(entries: &[Entry]) -> Vec<MenuCommand> {
    let mut found = Vec::new();
    for entry in entries {
        match entry {
            Entry::Command(command) => found.push(*command),
            Entry::Submenu(_, _, inside) => found.extend(commands_in(inside)),
            _ => {}
        }
    }
    found
}

/// The command whose shortcut was just pressed, if it can run now. None while a
/// menu is open (Esc closes it, as in Unreal, and doesn't unselect too); the
/// commands on the selection wait while the Content Browser has the keys (its
/// Delete, Ctrl+D, F2 are for its files), but Undo, Save... work wherever. Two
/// commands share a key only if they never run at the same time (Esc: Unselect
/// All while editing, Stop while playing).
pub fn shortcut_command(keys: &ButtonInput<KeyCode>, now: &MenuContext) -> Option<MenuCommand> {
    if now.menu_open {
        return None;
    }
    // Esc ends the eyedropper, as Unreal's actor picker mode, not Unselect All.
    if now.picking && keys.just_pressed(KeyCode::Escape) {
        return None;
    }
    MenuCommand::ALL
        .into_iter()
        .filter(|c| c.why_not(now).is_none())
        .filter(|c| !(now.content_keys && c.acts_on_selection()))
        .find(|c| c.shortcuts().iter().any(|s| s.pressed(keys)))
}

/// Opens the dropdown of `button` (drawn in the `Ui` whose id is `parent`) as
/// a click on it would: for the screenshot flags `--menu` and `--top-bar-menu`.
pub fn force_open(ctx: &egui::Context, parent: egui::Id, button: &egui::Response) {
    // Where egui puts a menu opened by its button.
    let at = button.rect.left_bottom()
        + egui::vec2(-egui::Frame::menu(&ctx.style()).total_margin().left, ctx.style().spacing.menu_spacing);
    let mut open = egui::menu::BarState::load(ctx, parent);
    **open = Some(egui::menu::MenuRoot::new(at, button.id));
    open.store(ctx, parent);
}

/// Whether a menu or popup was on screen this frame or the last: a menu of the
/// bar or a dropdown, a combo box or colour picker, a right-click menu, a modal
/// (egui draws them all on its foreground layer). Only what was drawn counts:
/// egui keeps a popup "open" in its memory until the widget that owns it is drawn
/// again, which a closed or hidden tab never is.
pub fn menus_open(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.areas().visible_layer_ids().iter().any(|l| l.order == egui::Order::Foreground))
}

// ---------------------------------------------------------------------------
// Drawing
// ---------------------------------------------------------------------------

/// What drawing a menu may need besides the commands.
/// (The resources stay `ResMut`, so they're only marked changed when changed.)
pub struct MenuParts<'a, 'l, 'v, 'w, 's> {
    pub layout: &'a mut ResMut<'l, EditorLayout>,
    pub volumes: &'a mut ResMut<'v, SoundVolumes>,
    /// The project's sound groups, a slider each under Tools > Sound Volumes.
    pub sound_groups: Vec<String>,
    pub commands: &'a mut Commands<'w, 's>,
    /// A level chosen under File > Open Level.
    pub open: Option<PathBuf>,
}

/// Draws `entries` in an open menu; gives the command clicked.
pub fn draw(ui: &mut egui::Ui, entries: &[Entry], now: &MenuContext, parts: &mut MenuParts<'_, '_, '_, '_, '_>) -> Option<MenuCommand> {
    ui.set_min_width(240.0);
    let mut clicked = None;
    for entry in entries {
        match entry {
            Entry::Heading(text) => theme::menu_heading(ui, text),
            Entry::Separator => {
                ui.separator();
            }
            Entry::Command(command) => {
                let step = match command {
                    MenuCommand::Undo => now.undo.as_deref(),
                    MenuCommand::Redo => now.redo.as_deref(),
                    _ => None,
                };
                let label = match step {
                    Some(step) => format!("{} {step}", command.label()),
                    None => command.label().to_owned(),
                };
                let why_not = command.why_not(now);
                let keys = command.shortcut_text();
                let line =
                    theme::menu_line(ui, command.icon(), &label, &keys, why_not.is_none(), why_not.unwrap_or(""));
                if line.clicked() {
                    clicked = Some(*command);
                }
            }
            Entry::Submenu(icon, label, inside) => {
                if let Some(Some(command)) = theme::submenu(ui, icon, label, |ui| draw(ui, inside, now, parts)).inner {
                    clicked = Some(command);
                }
            }
            Entry::LevelList => {
                let files = level_files();
                if files.is_empty() {
                    ui.label(egui::RichText::new("No levels in assets/levels yet").color(theme::TEXT_DIM));
                }
                for file in files {
                    let name = file.file_name().and_then(|f| f.to_str()).unwrap_or("?");
                    let name = name.trim_end_matches(&format!(".{LEVEL_EXTENSION}")).to_owned();
                    if theme::menu_row(ui, icons::FILE, &name, "", true).clicked() {
                        parts.open = Some(file);
                    }
                }
            }
            Entry::Panels => window_menu(ui, parts.layout),
            Entry::SoundVolumes => {
                let mut edited = parts.volumes.clone();
                volume_menu(ui, &mut edited, &parts.sound_groups, parts.commands);
                parts.volumes.set_if_neq(edited);
            }
            Entry::Controls => {
                ui.label(CONTROLS);
            }
        }
    }
    clicked
}

/// Help > Editor Controls.
const CONTROLS: &str = "Viewport: hold RMB + WASD / Q E to fly, wheel while flying = speed, Shift = fast\n\
     Wheel: forward and back (top, front… views: zoom)   RMB drag in top, front… views: pan\n\
     Click: select (Alt+click: exact mesh)   W/E/R: move/rotate/scale   Ctrl+`: world/local\n\
     Alt+2 wireframe, Alt+3 unlit, Alt+4 lit, Alt+5 lit wireframe, Alt+6 lighting only, Alt+7 light count\n\
     Alt+G perspective, Alt+J top, Alt+H front, Alt+K left (Shift: bottom, back, right)\n\
     Ctrl or Shift+click: several   Drag over the view: everything in the box   Ctrl+A: all   Esc: none\n\
     H: hide   Ctrl+H: show all hidden   F: focus selected   End: drop to the floor\n\
     G: hide editor shapes (the grid and the shapes of lights and sounds)   F12: screenshot\n\
     F2: rename   Ctrl+D: duplicate   Delete: delete   Ctrl+Space: Asset Tray on / off\n\
     Ctrl+Z: undo   Ctrl+Y / Ctrl+Shift+Z: redo   Ctrl+S: save   Ctrl+N: new level\n\
     Alt+P: play   Play: the game's own keys (its input actions), Esc stop, Shift+F1 free the mouse (click the view to take it back)";

// ---------------------------------------------------------------------------
// What the commands do
// ---------------------------------------------------------------------------

/// A new level from `template`, with the project's colour levels and dither
/// (Project Settings > Rendering > New Levels).
fn new_level(world: &World, template: Template) -> Level {
    let mut level = match template {
        Template::Empty => Level::empty("Untitled"),
        Template::Demo => demo_level(),
    };
    let rendering = world.get_resource::<ps2_engine::project::ProjectSettings>().map(|p| p.rendering.clone()).unwrap_or_default();
    rendering.new_level_look(&mut level.environment);
    level
}

/// Runs `command` (from a menu or its shortcut).
pub fn run(world: &mut World, command: MenuCommand) {
    use MenuCommand::*;
    // The colour picker open: Undo takes back its colour first, a save keeps
    // it first; the command runs once it has ended (`end_colour_picker`).
    if let Some(end) = crate::colour_picker::ends_before(command) {
        let mut state = world.resource_mut::<EditorState>();
        if state.colour_picker.open {
            state.colour_picker.then = Some((end, command));
            return;
        }
    }
    let selected = world.resource::<EditorState>().selected.all().to_vec();
    let leave = |world: &mut World, to: Leave| world.resource_mut::<EditorState>().leaving = Some(Leaving::new(to));
    match command {
        NewLevel(template) => {
            let level = new_level(world, template);
            leave(world, Leave::New(level.into()));
        }
        SaveLevel => {
            let current = world.resource::<CurrentLevel>().clone();
            if let Some(save) = save_level(&mut world.resource_mut::<EditorState>(), &current) {
                world.send_event(save);
            }
        }
        SaveLevelAs => {
            let current = world.resource::<CurrentLevel>().clone();
            open_save_as(&mut world.resource_mut::<EditorState>(), &current);
        }
        Exit => leave(world, Leave::Exit),
        Undo => world.resource_mut::<EditorHistory>().request = Some(HistoryRequest::Undo),
        Redo => world.resource_mut::<EditorHistory>().request = Some(HistoryRequest::Redo),
        Duplicate => crate::outliner::duplicate(world, &selected),
        Delete => crate::outliner::delete(world, &selected),
        BakeLighting => {
            world.send_event(BakeLightingRequest);
            // A pending toast (Unreal's "Building lighting"), until the bake reports (`toast`).
            let mut state = world.resource_mut::<EditorState>();
            if state.lighting_build.is_none() {
                state.lighting_build = Some(state.toasts.pending("Baking lighting"));
            }
        }
        SelectAll | InvertSelection => {
            let mut selectable =
                world.query_filtered::<Entity, (With<LevelObject>, Without<HiddenInEditor>, Without<Locked>)>();
            let mut all: Vec<Entity> = selectable.iter(world).collect();
            if command == InvertSelection {
                all.retain(|e| !selected.contains(e));
            }
            world.resource_mut::<EditorState>().selected.set(all);
        }
        DeselectAll => world.resource_mut::<EditorState>().selected.clear(),
        Rename => {
            let Some(main) = world.resource::<EditorState>().selected.main() else { return };
            if world.get::<LevelObject>(main).is_none() {
                return; // a part of a model, which isn't the level's to name
            }
            let name = world.get::<Name>(main).map(|n| n.to_string()).unwrap_or_default();
            let mut state = world.resource_mut::<EditorState>();
            state.outliner.start_renaming(main, name);
            state.open_tab = Some(EditorTab::Scene);
        }
        HideSelected => selection::set_hidden(world, &selected, true),
        ShowAll => selection::show_all(world),
        DropToFloor => world.resource_mut::<EditorState>().drop_to_floor = true,
        Play => {
            world.resource_mut::<NextState<EngineMode>>().set(EngineMode::Playing);
        }
        Stop => {
            world.resource_mut::<NextState<EngineMode>>().set(EngineMode::Editing);
        }
        ProjectSettings => world.resource_mut::<EditorState>().open_tab = Some(EditorTab::ProjectSettings),
        Preferences => world.resource_mut::<EditorState>().open_tab = Some(EditorTab::Preferences),
    }
}

/// After the panels are drawn: whether a menu is open, for the next frame's keys.
pub fn note_open_menus(mut contexts: EguiContexts, mut state: ResMut<EditorState>) {
    let Some(ctx) = contexts.try_ctx_mut() else { return };
    // An array element being dragged: Esc is the drag's (Unreal's), not
    // Unselect All or Stop.
    let open = menus_open(ctx) || crate::array_field::is_dragging(ctx);
    if state.menu_open != open {
        state.menu_open = open;
    }
    let typing = ctx.wants_keyboard_input();
    if state.typing != typing {
        state.typing = typing;
    }
}

/// Runs the command whose shortcut was pressed, as the menu would.
pub fn menu_shortcuts(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<EditorState>,
    history: Res<EditorHistory>,
    mode: Res<State<EngineMode>>,
    mut commands: Commands,
) {
    if contexts.try_ctx_mut().is_none_or(|c| c.wants_keyboard_input()) {
        return;
    }
    if state.leaving.is_some() {
        return; // the question about saving is open
    }
    let now = MenuContext::new(*mode.get() == EngineMode::Playing, &state, &history);
    let Some(command) = shortcut_command(&keys, &now) else { return };
    // Undo waits while something is being dragged, so a whole drag is one step.
    // (With the colour picker open, it ends the pick first: `run`.)
    if matches!(command, MenuCommand::Undo | MenuCommand::Redo) && history.busy() {
        return;
    }
    commands.queue(move |world: &mut World| run(world, command));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        let mut world = World::new();
        world.init_resource::<EditorState>();
        world.init_resource::<EditorHistory>();
        world.init_resource::<CurrentLevel>();
        world.init_resource::<LevelFolders>();
        world.init_resource::<ps2_engine::bake::BakeCountdown>();
        world.init_resource::<Events<LevelCommand>>();
        world.init_resource::<Events<BakeLightingRequest>>();
        world.init_resource::<NextState<EngineMode>>();
        world
    }

    fn add(world: &mut World, name: &str) -> Entity {
        spawn_object(world, &LevelObjectData::new(name, Transform::IDENTITY, ObjectKind::Empty))
    }

    fn select(world: &mut World, entities: &[Entity]) {
        world.resource_mut::<EditorState>().selected.set(entities.iter().copied());
    }

    fn selected(world: &World) -> Vec<Entity> {
        world.resource::<EditorState>().selected.all().to_vec()
    }

    fn keys(held: &[KeyCode], pressed: KeyCode) -> ButtonInput<KeyCode> {
        let mut keys = ButtonInput::default();
        for key in held {
            keys.press(*key);
        }
        keys.clear_just_pressed(KeyCode::ControlLeft);
        keys.press(pressed);
        keys
    }

    #[test]
    fn the_menus_are_unreals_in_its_order() {
        let names: Vec<_> = Menu::ALL.iter().map(|m| m.name()).collect();
        assert_eq!(names, ["File", "Edit", "Window", "Tools", "Build", "Select", "Object", "Help"]);
        assert_eq!(Menu::named("object"), Some(Menu::Object));
    }

    #[test]
    fn each_menu_has_its_lines_in_unreals_order() {
        use MenuCommand as C;
        let lines = |menu| commands_in(&entries(menu));
        assert_eq!(lines(Menu::File), [C::NewLevel(Template::Empty), C::NewLevel(Template::Demo), C::SaveLevel, C::SaveLevelAs, C::Exit]);
        assert_eq!(lines(Menu::Edit), [C::Undo, C::Redo, C::Duplicate, C::Delete, C::Preferences, C::ProjectSettings]);
        assert_eq!(lines(Menu::Build), [C::BakeLighting]);
        assert_eq!(lines(Menu::Select), [C::SelectAll, C::DeselectAll, C::InvertSelection]);
        assert_eq!(lines(Menu::Object), [C::Duplicate, C::Delete, C::Rename, C::HideSelected, C::ShowAll, C::DropToFloor]);
        assert!(entries(Menu::File).contains(&Entry::Submenu(icons::FOLDER_OPEN, "Open Level", vec![Entry::LevelList])));
        assert_eq!(entries(Menu::Window), [Entry::Panels]);
        assert!(commands_in(&entries(Menu::Tools)).is_empty());
        // Every command is somewhere in the bar or on the main toolbar.
        let mut all: Vec<_> = Menu::ALL.into_iter().flat_map(lines).collect();
        for playing in [false, true] {
            all.extend(crate::toolbar::tools(playing).iter().filter_map(|t| t.command()));
        }
        for command in MenuCommand::ALL {
            assert!(all.contains(&command), "{command:?} in a menu or on the toolbar");
        }
        // Sections named as Unreal's, in grey capitals.
        assert_eq!(entries(Menu::File)[0], Entry::Heading("LEVEL"));
        assert_eq!(entries(Menu::Edit)[0], Entry::Heading("HISTORY"));
    }

    #[test]
    fn shortcuts_are_unreals_and_shown_as_it_writes_them() {
        use MenuCommand as C;
        let shown: Vec<(C, String)> = MenuCommand::ALL.into_iter().map(|c| (c, c.shortcut_text())).collect();
        let text = |c| shown.iter().find(|(s, _)| *s == c).unwrap().1.clone();
        assert_eq!(text(C::NewLevel(Template::Empty)), "Ctrl+N");
        assert_eq!(text(C::SaveLevel), "Ctrl+S");
        assert_eq!(text(C::SaveLevelAs), "Ctrl+Alt+S");
        assert_eq!(text(C::Undo), "Ctrl+Z");
        assert_eq!(text(C::Redo), "Ctrl+Y");
        assert_eq!(text(C::Duplicate), "Ctrl+D");
        assert_eq!(text(C::Delete), "Delete");
        assert_eq!(text(C::BakeLighting), "Ctrl+Shift+;");
        assert_eq!(text(C::SelectAll), "Ctrl+A");
        assert_eq!(text(C::DeselectAll), "Esc");
        assert_eq!(text(C::InvertSelection), "Ctrl+I");
        assert_eq!(text(C::Rename), "F2");
        assert_eq!(text(C::HideSelected), "H");
        assert_eq!(text(C::ShowAll), "Ctrl+H");
        assert_eq!(text(C::DropToFloor), "End");
        assert_eq!(text(C::Play), "Alt+P");
        assert_eq!(text(C::Stop), "Esc");
        assert_eq!(text(C::Exit), "");
        // No two commands that can run at the same time share a key (Esc is Unselect
        // All while editing, Stop while playing).
        let can_run_together = |a: C, b: C| {
            [false, true].into_iter().any(|playing| {
                let now = MenuContext { playing, selected: 1, undo: Some("Move".into()), redo: Some("Move".into()), ..default() };
                a.why_not(&now).is_none() && b.why_not(&now).is_none()
            })
        };
        for (i, a) in MenuCommand::ALL.iter().enumerate() {
            for b in &MenuCommand::ALL[i + 1..] {
                let shared = a.shortcuts().iter().any(|s| b.shortcuts().contains(s));
                assert!(!(shared && can_run_together(*a, *b)), "{a:?} and {b:?} share a key");
            }
        }
    }

    #[test]
    fn each_shortcut_runs_the_command_its_menu_line_shows() {
        let now = MenuContext { selected: 1, undo: Some("Move".into()), redo: Some("Move".into()), ..default() };
        let playing = MenuContext { playing: true, ..now.clone() };
        for command in MenuCommand::ALL {
            let now = if command == MenuCommand::Stop { &playing } else { &now };
            for shortcut in command.shortcuts() {
                let mut held = Vec::new();
                for (on, key) in [(shortcut.ctrl, KeyCode::ControlLeft), (shortcut.shift, KeyCode::ShiftLeft), (shortcut.alt, KeyCode::AltLeft)] {
                    if on {
                        held.push(key);
                    }
                }
                let keys = keys(&held, shortcut.key);
                assert_eq!(shortcut_command(&keys, now), Some(command), "{}", shortcut.text());
            }
        }
        // Exactly its modifiers: Alt+H is the front view, Ctrl+H shows all.
        assert_eq!(shortcut_command(&keys(&[KeyCode::AltLeft], KeyCode::KeyH), &now), None);
        assert_eq!(shortcut_command(&keys(&[KeyCode::ControlRight], KeyCode::KeyH), &now), Some(MenuCommand::ShowAll));
        // Greyed-out lines don't run from their keys either.
        let nothing = MenuContext::default();
        assert_eq!(shortcut_command(&keys(&[], KeyCode::Delete), &nothing), None);
        assert_eq!(shortcut_command(&keys(&[KeyCode::ControlLeft], KeyCode::KeyZ), &nothing), None);
        assert_eq!(shortcut_command(&keys(&[KeyCode::ControlLeft], KeyCode::KeyS), &playing), None);
        // Esc: Unselect All while editing, Stop while playing; Alt+P plays.
        assert_eq!(shortcut_command(&keys(&[], KeyCode::Escape), &now), Some(MenuCommand::DeselectAll));
        assert_eq!(shortcut_command(&keys(&[], KeyCode::Escape), &playing), Some(MenuCommand::Stop));
        assert_eq!(shortcut_command(&keys(&[KeyCode::AltLeft], KeyCode::KeyP), &playing), None);
    }

    #[test]
    fn undo_and_save_work_wherever_the_keys_are_but_not_over_an_open_menu() {
        use MenuCommand as C;
        let ctrl = |key| keys(&[KeyCode::ControlLeft], key);
        let browser = MenuContext { selected: 1, undo: Some("Move".into()), content_keys: true, ..default() };
        // The Content Browser has the keys: Undo, Save, New Level, Build still work...
        assert_eq!(shortcut_command(&ctrl(KeyCode::KeyZ), &browser), Some(C::Undo));
        assert_eq!(shortcut_command(&ctrl(KeyCode::KeyS), &browser), Some(C::SaveLevel));
        assert_eq!(shortcut_command(&ctrl(KeyCode::KeyN), &browser), Some(C::NewLevel(Template::Empty)));
        let build = keys(&[KeyCode::ControlLeft, KeyCode::ShiftLeft], KeyCode::Semicolon);
        assert_eq!(shortcut_command(&build, &browser), Some(C::BakeLighting));
        // ...the keys of its own files don't touch the level's selection.
        for (held, key) in [(&[][..], KeyCode::Delete), (&[KeyCode::ControlLeft][..], KeyCode::KeyD), (&[][..], KeyCode::F2), (&[KeyCode::ControlLeft][..], KeyCode::KeyA), (&[][..], KeyCode::Escape)] {
            assert_eq!(shortcut_command(&keys(held, key), &browser), None, "{key:?}");
        }
        // Esc with a menu open closes the menu only, as in Unreal.
        let menu = MenuContext { selected: 1, menu_open: true, ..default() };
        assert_eq!(shortcut_command(&keys(&[], KeyCode::Escape), &menu), None);
        let closed = MenuContext { menu_open: false, ..menu };
        assert_eq!(shortcut_command(&keys(&[], KeyCode::Escape), &closed), Some(C::DeselectAll));
        // With the eyedropper on, Esc is its own; Undo and the rest still work.
        let picking = MenuContext { picking: true, undo: Some("Move".into()), ..closed.clone() };
        assert_eq!(shortcut_command(&keys(&[], KeyCode::Escape), &picking), None);
        assert_eq!(shortcut_command(&ctrl(KeyCode::KeyZ), &picking), Some(C::Undo));
        assert_eq!(shortcut_command(&keys(&[], KeyCode::Delete), &picking), Some(C::Delete));
        // The colour picker open: the shortcuts work (it isn't modal); Undo is
        // there to take back the pick even with nothing else to undo; Esc is
        // the editor's unless the picker has the focus or the mouse.
        let colour = MenuContext { picking_colour: true, ..closed.clone() };
        assert_eq!(shortcut_command(&ctrl(KeyCode::KeyZ), &colour), Some(C::Undo));
        assert_eq!(shortcut_command(&ctrl(KeyCode::KeyS), &colour), Some(C::SaveLevel));
        assert_eq!(shortcut_command(&keys(&[], KeyCode::Delete), &colour), Some(C::Delete));
        assert_eq!(shortcut_command(&keys(&[], KeyCode::Escape), &colour), Some(C::DeselectAll));
        let focused = MenuContext { picking: true, ..colour.clone() };
        assert_eq!(shortcut_command(&keys(&[], KeyCode::Escape), &focused), None);
        // Redo waits once the pick has changed the colour.
        let redo = keys(&[KeyCode::ControlLeft], KeyCode::KeyY);
        let can_redo = MenuContext { redo: Some("Move".into()), ..colour };
        assert_eq!(shortcut_command(&redo, &can_redo), Some(C::Redo));
        let changed = MenuContext { colour_changed: true, ..can_redo };
        assert_eq!(shortcut_command(&redo, &changed), None);
        assert_eq!(C::Redo.why_not(&changed), Some("A colour is being picked"));
        // AltGr (the right Alt alone, as winit gives it on Windows) + S types a
        // letter; Ctrl with either Alt + S is Save As.
        let now = MenuContext::default();
        assert_eq!(shortcut_command(&keys(&[KeyCode::AltRight], KeyCode::KeyS), &now), None);
        for alt in [KeyCode::AltLeft, KeyCode::AltRight] {
            let save_as = keys(&[KeyCode::ControlLeft, alt], KeyCode::KeyS);
            assert_eq!(shortcut_command(&save_as, &now), Some(C::SaveLevelAs), "{alt:?}");
        }
    }

    #[test]
    fn an_open_menu_or_popup_is_seen() {
        let ctx = egui::Context::default();
        let frame = |menu: bool| {
            let mut input = egui::RawInput::default();
            input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0)));
            let mut open = false;
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| ui.label("panel"));
                if menu {
                    egui::Area::new("menu".into()).kind(egui::UiKind::Menu).order(egui::Order::Foreground).show(ctx, |ui| {
                        ui.label("Undo");
                    });
                }
                // Where `note_open_menus` looks: after the panels, in the same pass.
                open = menus_open(ctx);
            });
            open
        };
        assert!(!frame(false), "panels alone aren't a menu");
        assert!(frame(true));
        assert!(frame(false), "the frame Esc closed it in still counts");
        assert!(!frame(false), "closed");
    }

    #[test]
    fn a_popup_counts_while_drawn_and_not_once_its_tab_is_gone() {
        let ctx = egui::Context::default();
        let id = egui::Id::new("mobility");
        // A combo box in a tab: its button, and its popup below while open.
        let frame = |tab_shown: bool| {
            let mut input = egui::RawInput::default();
            input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0)));
            let mut open = false;
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if tab_shown {
                        let button = ui.button("Static");
                        let close = egui::PopupCloseBehavior::CloseOnClickOutside;
                        egui::popup_below_widget(ui, id, &button, close, |ui| ui.label("Movable"));
                    }
                });
                open = menus_open(ctx);
            });
            open
        };
        assert!(!frame(true), "closed: just its button");
        ctx.memory_mut(|m| m.open_popup(id));
        assert!(frame(true), "drawn open");
        // Another tab clicked: the combo box isn't drawn, so egui never closes it.
        assert!(frame(false), "the frame it went in still counts");
        assert!(!frame(false), "not on screen, so not open");
        assert!(ctx.memory(|m| m.is_popup_open(id)), "though egui still has it open");
        // Never drawn at all: not open either.
        ctx.memory_mut(|m| m.open_popup(egui::Id::new("stale")));
        assert!(!frame(false));
    }

    #[test]
    fn lines_are_greyed_out_when_they_cant_run() {
        use MenuCommand as C;
        let nothing = MenuContext::default();
        for command in [C::Duplicate, C::Delete, C::Rename, C::HideSelected, C::DropToFloor, C::DeselectAll, C::Undo, C::Redo] {
            assert!(command.why_not(&nothing).is_some(), "{command:?}");
        }
        for command in [C::SaveLevel, C::SelectAll, C::ShowAll, C::BakeLighting, C::Exit, C::NewLevel(Template::Empty), C::Play] {
            assert_eq!(command.why_not(&nothing), None, "{command:?}");
        }
        assert_eq!(C::Stop.why_not(&nothing), Some("Not playing"));
        let playing = MenuContext { playing: true, selected: 2, ..default() };
        assert_eq!(C::SaveLevel.why_not(&playing), Some("Not while playing"));
        assert_eq!(C::Exit.why_not(&playing), None);
        assert_eq!(C::Stop.why_not(&playing), None);
        assert_eq!(C::Play.why_not(&playing), Some("Already playing"));
    }

    #[test]
    fn each_command_does_its_job() {
        use MenuCommand as C;
        let mut world = world();
        let [a, b, c] = ["Lamp", "Sofa", "TV"].map(|n| add(&mut world, n));

        run(&mut world, C::SelectAll);
        assert_eq!(selected(&world).len(), 3);
        select(&mut world, &[a]);
        run(&mut world, C::InvertSelection);
        let mut inverted = selected(&world);
        inverted.sort();
        assert_eq!(inverted, { let mut v = vec![b, c]; v.sort(); v });
        run(&mut world, C::DeselectAll);
        assert!(selected(&world).is_empty());

        select(&mut world, &[a]);
        run(&mut world, C::HideSelected);
        assert!(world.get::<HiddenInEditor>(a).is_some());
        run(&mut world, C::ShowAll);
        assert!(world.get::<HiddenInEditor>(a).is_none());

        select(&mut world, &[b]);
        run(&mut world, C::Duplicate);
        let copy = selected(&world)[0];
        assert_ne!(copy, b);
        assert_eq!(world.get::<Name>(copy).unwrap().as_str(), "Sofa 2");
        run(&mut world, C::Delete);
        assert!(world.get_entity(copy).is_err());

        select(&mut world, &[c]);
        run(&mut world, C::Rename);
        let state = world.resource::<EditorState>();
        assert_eq!(state.outliner.renaming_object(), Some((c, "TV")));
        assert_eq!(state.open_tab, Some(EditorTab::Scene));
        run(&mut world, C::ProjectSettings);
        assert_eq!(world.resource::<EditorState>().open_tab, Some(EditorTab::ProjectSettings));
        run(&mut world, C::Preferences);
        assert_eq!(world.resource::<EditorState>().open_tab, Some(EditorTab::Preferences));
        run(&mut world, C::DropToFloor);
        assert!(world.resource::<EditorState>().drop_to_floor);

        run(&mut world, C::Undo);
        assert_eq!(world.resource::<EditorHistory>().request, Some(HistoryRequest::Undo));
        run(&mut world, C::Redo);
        assert_eq!(world.resource::<EditorHistory>().request, Some(HistoryRequest::Redo));

        run(&mut world, C::BakeLighting);
        assert_eq!(world.resource::<Events<BakeLightingRequest>>().len(), 1);
        // Unreal's pending toast, until the bake reports (`toast::report_work`).
        let state = world.resource::<EditorState>();
        let building = state.lighting_build.and_then(|id| state.toasts.get(id)).expect("a toast");
        assert_eq!((building.kind, building.text.as_str()), (crate::toast::ToastKind::Pending, "Baking lighting"));
        run(&mut world, C::BakeLighting);
        let pending = |world: &World| {
            let toasts = world.resource::<EditorState>().toasts.list().iter();
            toasts.filter(|t| t.kind == crate::toast::ToastKind::Pending).count()
        };
        assert_eq!(pending(&world), 1, "one toast for one build at a time");

        let next = |world: &World| match world.resource::<NextState<EngineMode>>() {
            NextState::Pending(mode) => Some(*mode),
            NextState::Unchanged => None,
        };
        run(&mut world, C::Play);
        assert_eq!(next(&world), Some(EngineMode::Playing));
        run(&mut world, C::Stop);
        assert_eq!(next(&world), Some(EngineMode::Editing));

        // Not saved yet: Save asks for a name, as Save As does.
        run(&mut world, C::SaveLevel);
        assert!(world.resource::<EditorState>().show_save_as);
        world.resource_mut::<EditorState>().show_save_as = false;
        run(&mut world, C::SaveLevelAs);
        assert!(world.resource::<EditorState>().show_save_as);
        // Saved before: Save writes it to its file.
        world.resource_mut::<CurrentLevel>().path = Some("levels/Flat.level.ron".into());
        run(&mut world, C::SaveLevel);
        let mut saves = world.resource_mut::<Events<LevelCommand>>();
        assert!(saves.drain().any(|c| matches!(c, LevelCommand::Save(p) if p.ends_with("Flat.level.ron"))));

        let leaving = |world: &World| world.resource::<EditorState>().leaving.as_ref().map(|l| l.to().clone());
        let objects = |level: &Level| level.objects.len();
        run(&mut world, C::NewLevel(Template::Empty));
        assert!(matches!(leaving(&world), Some(Leave::New(l)) if objects(&l) == objects(&Level::empty("x"))));
        run(&mut world, C::NewLevel(Template::Demo));
        assert!(matches!(leaving(&world), Some(Leave::New(l)) if objects(&l) == objects(&demo_level())));
        world.insert_resource(ps2_engine::project::ProjectSettings::from_ron("(rendering: (new_level_color_levels: 0.0))").unwrap());
        run(&mut world, C::NewLevel(Template::Empty));
        assert!(matches!(leaving(&world), Some(Leave::New(l)) if l.environment.color_levels == 0.0), "the project's colour levels");
        run(&mut world, C::Exit);
        assert!(matches!(leaving(&world), Some(Leave::Exit)));
    }
}
