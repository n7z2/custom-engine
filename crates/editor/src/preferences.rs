//! The Preferences window (Edit > Preferences: Unreal's Editor Preferences),
//! each person's own settings for the editor, saved in the project's
//! `.editor/Preferences.ron` (not with the game: `.editor/` isn't committed),
//! as Unreal keeps them per user. Laid out as Project Settings: sections
//! listed on the left under EDITOR with a search box over them, the chosen
//! one's rows on the right, each with an arrow back to its default.
//!
//! - **Interface:** Interface Size (the whole editor's, at once; Unreal's
//!   Application Scale) and Show Units (`1.50 m` or `1.50` in number boxes;
//!   Unreal's Display Units).
//! - **Camera and Mouse:** the viewport camera's speed and multiplier (the same
//!   as the viewport toolbar's camera speed dropdown, and the wheel while
//!   flying), how far the view turns for the mouse, looking up and down turned
//!   over (Unreal: Level Editor > Viewports' controls).
//! - **Autosave:** on or off, and how many minutes after a change a copy of
//!   unsaved work is kept (Unreal: Loading & Saving's Auto Save); the copy
//!   right before playing is kept either way (crash recovery, apart in Unreal too).
//! - **Startup:** the level the editor opens: the last one opened, or the
//!   project's Editor Start Level (Unreal: Loading & Saving's level at startup).
//! - **Shortcuts:** the keys of every editor command, each changeable, searched
//!   (Unreal: Keyboard Shortcuts; the page is `shortcuts`'s).
//!
//! A change counts at once and is written at once; while something is dragged
//! (a slider), once it's let go of. The camera speed was kept in
//! `viewport.ron` before: read from there once, when there's no
//! `Preferences.ron` yet.

use std::path::{Path, PathBuf};

use bevy::{
    ecs::system::InMut,
    prelude::*,
    window::{PrimaryWindow, WindowFocused},
};
use bevy_egui::{egui, EguiContextSettings, EguiContexts};
use serde::{Deserialize, Serialize};

use crate::{
    asset_picker::{dropdown_button, dropdown_menu},
    number_field,
    own_program::PlayIn,
    project_input::KeyCapture,
    project_settings::{is_asked_row, rows, setting, when_to_save},
    shortcuts::{self, Command, Keymap},
    theme::{self, icons},
    viewport::CAMERA_SPEEDS,
};

/// Interface Size, in percent, smallest and largest.
pub const INTERFACE_SIZE_RANGE: (f32, f32) = (50.0, 200.0);
/// The viewport camera's speed, slowest and fastest (a step of [`CAMERA_SPEEDS`]).
pub const CAMERA_SPEED_RANGE: (usize, usize) = (1, 8);
/// The camera speed's multiplier, smallest and largest.
pub const SPEED_SCALE_RANGE: (f32, f32) = (0.1, 10.0);
/// Mouse Sensitivity, in percent, smallest and largest.
pub const MOUSE_SENSITIVITY_RANGE: (f32, f32) = (10.0, 400.0);
/// Minutes between a change and its autosave, fewest and most.
pub const AUTOSAVE_MINUTES_RANGE: (u32, u32) = (1, 60);
/// Radians the view turns for a pixel of the mouse, at 100 % sensitivity.
const LOOK_PER_PIXEL: f32 = 0.0025;

/// A person's own settings for the editor (Unreal's Editor Preferences),
/// in `.editor/Preferences.ron`.
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub interface: InterfacePreferences,
    pub camera: CameraPreferences,
    pub autosave: AutosavePreferences,
    /// The level the editor opens when it starts (a `--level` file first).
    pub startup_level: StartupLevel,
    /// Where Play plays, chosen in its options beside it (Unreal keeps its last
    /// play mode per person too).
    pub play_in: PlayIn,
    /// The keys the person set for the editor's commands (only those that
    /// differ from the editor's own).
    pub shortcuts: Keymap,
}

/// How the editor's panels look (Unreal: Appearance).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InterfacePreferences {
    /// The whole editor's size, in percent of the display's own (Unreal's
    /// Application Scale), [`INTERFACE_SIZE_RANGE`].
    pub size: f32,
    /// Number boxes show their unit after the number (Unreal's Display Units).
    pub show_units: bool,
}

impl Default for InterfacePreferences {
    fn default() -> Self {
        Self { size: 100.0, show_units: true }
    }
}

impl InterfacePreferences {
    /// What egui's sizes are multiplied by: [`Self::size`] as a factor, in range.
    pub fn scale(&self) -> f32 {
        let (low, high) = INTERFACE_SIZE_RANGE;
        self.size.clamp(low, high) / 100.0
    }
}

/// The viewport camera and the mouse (Unreal: Level Editor > Viewports'
/// controls, with the camera speed of its viewport toolbar).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraPreferences {
    /// 1 to 8: a step of [`CAMERA_SPEEDS`] (Unreal: Camera Speed).
    pub speed: usize,
    /// Times the speed (Unreal: Camera Speed Scalar).
    pub speed_scale: f32,
    /// How far the view turns for the mouse while flying, in percent.
    pub mouse_sensitivity: f32,
    /// Moving the mouse up looks down (Unreal: Invert Mouse Look Y Axis).
    pub invert_look: bool,
}

impl Default for CameraPreferences {
    fn default() -> Self {
        Self { speed: 5, speed_scale: 1.0, mouse_sensitivity: 100.0, invert_look: false }
    }
}

impl CameraPreferences {
    /// Metres per second the camera flies.
    pub fn fly_speed(&self) -> f32 {
        let (low, high) = CAMERA_SPEED_RANGE;
        let (least, most) = SPEED_SCALE_RANGE;
        CAMERA_SPEEDS[self.speed.clamp(low, high) - 1] * self.speed_scale.clamp(least, most)
    }

    /// Radians the view turns for a pixel the mouse moves, sideways and up
    /// and down (that one negative when looking is turned over).
    pub fn look_per_pixel(&self) -> Vec2 {
        let (low, high) = MOUSE_SENSITIVITY_RANGE;
        let turn = LOOK_PER_PIXEL * self.mouse_sensitivity.clamp(low, high) / 100.0;
        Vec2::new(turn, if self.invert_look { -turn } else { turn })
    }

    /// Every value back in its range.
    pub fn clamp(&mut self) {
        self.speed = self.speed.clamp(CAMERA_SPEED_RANGE.0, CAMERA_SPEED_RANGE.1);
        self.speed_scale = self.speed_scale.clamp(SPEED_SCALE_RANGE.0, SPEED_SCALE_RANGE.1);
        self.mouse_sensitivity = self.mouse_sensitivity.clamp(MOUSE_SENSITIVITY_RANGE.0, MOUSE_SENSITIVITY_RANGE.1);
    }
}

/// The copy of unsaved work kept in `.editor/` (`autosave`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutosavePreferences {
    pub on: bool,
    /// Minutes after a change, [`AUTOSAVE_MINUTES_RANGE`].
    pub minutes: u32,
}

impl Default for AutosavePreferences {
    fn default() -> Self {
        Self { on: true, minutes: 1 }
    }
}

impl AutosavePreferences {
    /// Seconds a change waits before it's kept; none when timed copies are
    /// off (the copy right before playing is kept anyway).
    pub fn wait(&self) -> Option<f32> {
        let (low, high) = AUTOSAVE_MINUTES_RANGE;
        self.on.then(|| self.minutes.clamp(low, high) as f32 * 60.0)
    }
}

/// The level the editor opens when it starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupLevel {
    /// The level open when the editor last closed (else the next one).
    #[default]
    LastLevel,
    /// Project Settings > Levels' Editor Start Level, whatever was open last.
    EditorStartLevel,
}

impl StartupLevel {
    pub const ALL: [Self; 2] = [Self::LastLevel, Self::EditorStartLevel];

    pub fn name(self) -> &'static str {
        match self {
            Self::LastLevel => "Last Level Opened",
            Self::EditorStartLevel => "Editor Start Level",
        }
    }

    /// The level to open: `last` (the one open when the editor last closed)
    /// when it's chosen and there, else `project`'s (its Editor Start Level).
    pub fn choose(self, last: Option<PathBuf>, project: Option<PathBuf>) -> Option<PathBuf> {
        match self {
            Self::LastLevel => last.or(project),
            Self::EditorStartLevel => project.or(last),
        }
    }
}

/// The settings `viewport.ron` kept before Preferences, read from it once
/// (0 where it had none).
#[derive(Deserialize, Default)]
#[serde(default)]
struct OldViewportFile {
    camera_speed: usize,
    speed_scale: f32,
}

impl Preferences {
    /// The person's file for this project.
    pub fn file() -> PathBuf {
        crate::ui::editor_dir().join("Preferences.ron")
    }

    /// Where the camera speed was kept before.
    fn old_viewport_file() -> PathBuf {
        crate::ui::editor_dir().join("viewport.ron")
    }

    /// The preferences written in `text` (the file), or, with no file yet,
    /// the defaults with the camera speed from `old_viewport` (`viewport.ron`
    /// before Preferences), if any; true when they came from there.
    pub fn from_files(text: Option<&str>, old_viewport: Option<&str>) -> (Self, bool) {
        if let Some(text) = text {
            match ron::from_str(text) {
                Ok(preferences) => return (preferences, false),
                Err(e) => warn!("{}: {e}", Self::file().display()),
            }
        }
        let mut preferences = Self::default();
        let old: Option<OldViewportFile> = old_viewport.and_then(|text| ron::from_str(text).ok());
        let Some(old) = old.filter(|old| old.camera_speed > 0 || old.speed_scale > 0.0) else {
            return (preferences, false);
        };
        let camera = &mut preferences.camera;
        if old.camera_speed > 0 {
            camera.speed = old.camera_speed;
        }
        if old.speed_scale > 0.0 {
            camera.speed_scale = old.speed_scale;
        }
        camera.clamp();
        (preferences, true)
    }

    /// The person's preferences; in a screenshot run the defaults (with
    /// `--interface-size 150`, that size; with `--shortcut "Save Level=Ctrl+Shift+S"`,
    /// those keys; with `--play-in "In Its Own Program"`, that choice), which aren't kept.
    pub fn load() -> Self {
        if crate::layout::is_screenshot_run() {
            let mut preferences = Self::default();
            let args = crate::screenshot::args();
            let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1));
            if let Some(size) = after("--interface-size") {
                match size.trim_end_matches('%').trim().parse() {
                    Ok(size) => preferences.interface.size = size,
                    Err(_) => warn!("--interface-size {size}: expected a percentage, 50 to 200"),
                }
            }
            if let Some(name) = after("--play-in") {
                match PlayIn::named(name) {
                    Some(chosen) => preferences.play_in = chosen,
                    None => {
                        let names = PlayIn::ALL.map(|p| format!("\"{}\"", p.name())).join(", ");
                        warn!("--play-in {name}: expected one of {names}");
                    }
                }
            }
            if let Some(set) = after("--shortcut") {
                let (name, keys) = set.split_once('=').unwrap_or((set, ""));
                match (Command::named(name), shortcuts::Chord::parse(keys)) {
                    (Some(command), Some(chord)) => preferences.shortcuts.set(command, vec![chord]),
                    _ => warn!("--shortcut {set}: expected a command and keys, \"Save Level=Ctrl+Shift+S\""),
                }
            }
            return preferences;
        }
        let read = |path: &Path| std::fs::read_to_string(path).ok();
        let (preferences, from_old) = Self::from_files(read(&Self::file()).as_deref(), read(&Self::old_viewport_file()).as_deref());
        if from_old {
            // Kept in their new place at once, before the viewport's file is
            // written without them.
            if let Err(e) = preferences.save(&Self::file()) {
                warn!("Can't keep the preferences: {e}");
            }
        }
        preferences
    }

    /// Writes them to `path` (made whole, never half written).
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = ron::ser::to_string_pretty(self, default()).map_err(|e| e.to_string())?;
        nos_engine::level::write_safely(path, &text)
    }
}

/// Writes the preferences when they change, from the window, the viewport
/// toolbar or the wheel (not in screenshot runs); while something is dragged,
/// once it's let go of.
pub fn save_preferences(preferences: Res<Preferences>, mut contexts: EguiContexts, mut unsaved: Local<bool>) {
    if crate::layout::is_screenshot_run() {
        return;
    }
    let changed = preferences.is_changed() && !preferences.is_added();
    let dragging = contexts.try_ctx_mut().is_some_and(|ctx| ctx.dragged_id().is_some());
    let save;
    (save, *unsaved) = when_to_save(changed, *unsaved, dragging);
    if save {
        if let Err(e) = preferences.save(&Preferences::file()) {
            warn!("Can't keep the preferences: {e}");
        }
    }
}

/// Uses the Interface rows: the editor's size (once a drag of its slider is
/// let go of, so the slider doesn't move under the mouse) and the units in
/// number boxes.
pub fn apply_interface(
    preferences: Res<Preferences>,
    mut contexts: EguiContexts,
    mut window: Query<&mut EguiContextSettings, With<PrimaryWindow>>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else { return };
    number_field::set_show_units(ctx, preferences.interface.show_units);
    // The person's keys, for the menus and panels drawn with egui.
    if preferences.is_changed() || !shortcuts::is_shared(ctx) {
        shortcuts::share(ctx, &preferences.shortcuts);
    }
    if ctx.dragged_id().is_some() {
        return;
    }
    let scale = preferences.interface.scale();
    if let Ok(mut settings) = window.single_mut() {
        if settings.scale_factor != scale {
            settings.scale_factor = scale;
        }
    }
}

/// A page of the window, chosen in its list (Unreal: a category of Editor
/// Preferences).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Interface,
    Shortcuts,
    CameraAndMouse,
    Autosave,
    Startup,
}

impl Section {
    pub const ALL: [Self; 5] = [Self::Interface, Self::Shortcuts, Self::CameraAndMouse, Self::Autosave, Self::Startup];

    pub fn title(self) -> &'static str {
        match self {
            Self::Interface => "Interface",
            Self::Shortcuts => "Shortcuts",
            Self::CameraAndMouse => "Camera and Mouse",
            Self::Autosave => "Autosave",
            Self::Startup => "Startup",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Interface => icons::TEXT_AA,
            Self::Shortcuts => icons::KEYBOARD,
            Self::CameraAndMouse => icons::MOUSE,
            Self::Autosave => icons::CLOCK_COUNTER_CLOCKWISE,
            Self::Startup => icons::ROCKET_LAUNCH,
        }
    }

    /// The line under its title: what it's for.
    fn about(self) -> &'static str {
        match self {
            Self::Interface => "How big the editor is drawn, and what number boxes show.",
            Self::Shortcuts => "The keys that run the editor's commands. Click a box and press the keys; Esc keeps the old ones.",
            Self::CameraAndMouse => "How the viewport camera flies (right mouse button held) and turns with the mouse.",
            Self::Autosave => "A copy of unsaved work, kept in case the editor closes without saving and offered when it opens again.",
            Self::Startup => "Which level the editor opens when it starts.",
        }
    }

    /// The names of its rows and headings, which the search box finds.
    fn rows(self) -> &'static [&'static str] {
        match self {
            Self::Interface => &["Size", "Interface Size", "Numbers", "Show Units"],
            Self::Shortcuts => &["Reset All Shortcuts", "Level", "Edit", "Viewport", "Views", "View Modes", "Flying", "Windows", "Build", "Play"],
            Self::CameraAndMouse => &["Viewport Camera", "Camera Speed", "Speed Multiplier", "Mouse", "Mouse Sensitivity", "Invert Looking Up and Down"],
            Self::Autosave => &["Unsaved Work", "Autosave", "Every"],
            Self::Startup => &["Level", "Startup Level", "Last Level Opened", "Editor Start Level"],
        }
    }

    /// Whether the search box's `search` finds it: each of its words in the
    /// section's title, what it's for, or a row's name, any case (Shortcuts:
    /// a command's name or the keys `keymap` gives it).
    pub fn matches(self, search: &str, keymap: &Keymap) -> bool {
        let mut words: Vec<String> = [self.title(), self.about()].into_iter().chain(self.rows().iter().copied()).map(str::to_owned).collect();
        if self == Self::Shortcuts {
            for command in Command::all() {
                words.push(command.name().to_owned());
                words.extend(keymap.chords(command).iter().map(|c| c.text()));
            }
        }
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        crate::project_settings::has_every_word(&words, search)
    }

    /// `--preferences camera`: a section by its title or its first word, any case.
    pub fn named(name: &str) -> Option<Self> {
        let name = name.trim();
        Self::ALL.into_iter().find(|s| {
            s.title().eq_ignore_ascii_case(name) || s.title().split(' ').next().is_some_and(|w| w.eq_ignore_ascii_case(name))
        })
    }
}

fn chosen_id() -> egui::Id {
    egui::Id::new("preferences section")
}

/// Shows `section` in the window (the list's click, and `--preferences`).
pub fn show_section(ctx: &egui::Context, section: Section) {
    ctx.data_mut(|d| d.insert_temp(chosen_id(), section));
}

fn search_id() -> egui::Id {
    egui::Id::new("preferences search")
}

/// `--preferences-search units`: types `text` in the search box over the sections.
pub fn search_for(ctx: &egui::Context, text: &str) {
    ctx.data_mut(|d| d.insert_temp(search_id(), text.to_owned()));
}

/// The section to show while `search` is typed: `chosen` if the search finds
/// it, else the first it finds; none if it finds none.
fn shown_section(chosen: Section, search: &str, keymap: &Keymap) -> Option<Section> {
    if chosen.matches(search, keymap) {
        return Some(chosen);
    }
    Section::ALL.into_iter().find(|s| s.matches(search, keymap))
}

/// Width of the list of sections.
const LIST_WIDTH: f32 = 180.0;
/// Width of the Startup Level dropdown.
const DROPDOWN_WIDTH: f32 = 170.0;

/// The Preferences tab: the list of sections and the chosen one's rows. What
/// changes goes to [`Preferences`] at once ([`save_preferences`] writes it). A
/// key box of Shortcuts that waits takes the keys pressed this frame, and stops
/// waiting when the editor's window loses or gets back the focus.
pub fn ui_preferences(
    InMut(ui): InMut<egui::Ui>,
    mut preferences: ResMut<Preferences>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    buttons: Option<Res<ButtonInput<MouseButton>>>,
    mut window_focus: EventReader<WindowFocused>,
) {
    let ctx = ui.ctx().clone();
    let mut section: Section = ctx.data(|d| d.get_temp(chosen_id())).unwrap_or_default();
    let mut edited = preferences.clone();
    let mut capture = KeyCapture::load_in(&ctx, shortcuts::SCOPE);
    capture.follow_focus(&ctx, window_focus.read().count() > 0);
    if capture.waiting.is_some() {
        // `--preferences-press "Ctrl+D"` first, as if pressed.
        let given = shortcuts::take_pressed(&ctx).map(crate::project_input::Heard::Key);
        capture.heard = given.or_else(|| keys.zip(buttons).and_then(|(keys, buttons)| shortcuts::heard(&keys, &buttons)));
    }
    egui::SidePanel::left("preferences list")
        .resizable(false)
        .exact_width(LIST_WIDTH)
        .frame(egui::Frame::NONE.inner_margin(egui::Margin { right: 8, ..default() }))
        .show_inside(ui, |ui| section_list(ui, &mut section, &edited.shortcuts));
    let search: String = ctx.data(|d| d.get_temp(search_id())).unwrap_or_default();
    egui::CentralPanel::default().frame(egui::Frame::NONE.inner_margin(egui::Margin { left: 10, ..default() })).show_inside(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match shown_section(section, &search, &edited.shortcuts) {
            Some(section) => page(ui, section, &mut edited, &mut capture, &search),
            None => {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(format!("No preferences match \"{}\".", search.trim())).color(theme::TEXT_DIM));
            }
        });
    });
    capture.store(&ctx);
    show_section(&ctx, section);
    if edited != *preferences {
        *preferences = edited;
    }
}

/// The list on the left: a search box, then the sections it finds under the
/// EDITOR heading, the one shown lit.
fn section_list(ui: &mut egui::Ui, section: &mut Section, keymap: &Keymap) {
    ui.add_space(4.0);
    let mut search: String = ui.data(|d| d.get_temp(search_id())).unwrap_or_default();
    theme::search_field(ui, &mut search, "Search", ui.available_width());
    ui.data_mut(|d| d.insert_temp(search_id(), search.clone()));
    ui.add_space(4.0);
    theme::menu_heading(ui, "EDITOR");
    let shown = shown_section(*section, &search, keymap);
    ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
        ui.spacing_mut().button_padding = egui::vec2(8.0, 5.0);
        for each in Section::ALL.into_iter().filter(|s| s.matches(&search, keymap)) {
            let text = egui::RichText::new(format!("{}  {}", each.icon(), each.title()));
            if ui.selectable_label(shown == Some(each), text).clicked() {
                *section = each;
            }
        }
        if shown.is_none() {
            ui.label(egui::RichText::new("No section matches").small().color(theme::TEXT_DIM));
        }
    });
}

/// The chosen section: its title, what it's for, where it's saved, its rows
/// (Shortcuts': those `search` finds).
fn page(ui: &mut egui::Ui, section: Section, preferences: &mut Preferences, capture: &mut KeyCapture, search: &str) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(section.title()).font(theme::bold(16.0)));
    ui.label(egui::RichText::new(section.about()).color(theme::TEXT_DIM));
    ui.add_space(2.0);
    let file = Preferences::file();
    ui.label(egui::RichText::new(format!("{}  Yours only, kept in .editor/Preferences.ron", icons::USER)).small().color(theme::TEXT_DIM))
        .on_hover_text(file.display().to_string());
    ui.add_space(6.0);
    match section {
        Section::Interface => interface(ui, &mut preferences.interface),
        Section::Shortcuts => shortcuts::shortcuts_page(ui, &mut preferences.shortcuts, capture, search),
        Section::CameraAndMouse => camera(ui, &mut preferences.camera),
        Section::Autosave => autosave(ui, &mut preferences.autosave),
        Section::Startup => startup(ui, &mut preferences.startup_level),
    }
}

fn interface(ui: &mut egui::Ui, interface: &mut InterfacePreferences) {
    let default = InterfacePreferences::default();
    theme::section(ui, "Size", |ui| {
        rows(ui, "preferences size", |ui| {
            setting(
                ui,
                "Interface Size",
                "The size of the whole editor (text, buttons, panels), 50 to 200 % of what the display \
                 gives. Used once the slider is let go of.",
                &mut interface.size,
                &default.size,
                |ui, size| {
                    let (low, high) = INTERFACE_SIZE_RANGE;
                    ui.add(number_field::slider(ui, size, low..=high, " %").max_decimals(0).step_by(5.0));
                },
            );
        });
    });
    theme::section(ui, "Numbers", |ui| {
        rows(ui, "preferences numbers", |ui| {
            setting(
                ui,
                "Show Units",
                "Number boxes (Properties, the settings windows, the viewport's Field of View and custom \
                 snap step, the Timeline's time) show their unit after the number (1.50 m, 90.0°). Off: \
                 the number alone. A unit can still be typed either way.",
                &mut interface.show_units,
                &default.show_units,
                |ui, on| {
                    ui.checkbox(on, "");
                },
            );
        });
    });
}

fn camera(ui: &mut egui::Ui, camera: &mut CameraPreferences) {
    let default = CameraPreferences::default();
    theme::section(ui, "Viewport Camera", |ui| {
        rows(ui, "preferences camera", |ui| {
            setting(
                ui,
                "Camera Speed",
                "How fast the camera flies with W A S D, Q E while the right mouse button is held, 1 to 8 \
                 (the viewport toolbar's camera speed; the wheel changes it while flying).",
                &mut camera.speed,
                &default.speed,
                |ui, speed| {
                    let (low, high) = CAMERA_SPEED_RANGE;
                    ui.add(number_field::slider(ui, speed, low..=high, ""));
                },
            );
            setting(
                ui,
                "Speed Multiplier",
                "Times the camera speed, 0.1 to 10: below 1 for small rooms, above for big outdoors.",
                &mut camera.speed_scale,
                &default.speed_scale,
                |ui, scale| {
                    let (low, high) = SPEED_SCALE_RANGE;
                    ui.add(number_field::slider(ui, scale, low..=high, "").logarithmic(true).max_decimals(2));
                },
            );
            ui.label("");
            ui.label(egui::RichText::new(format!("Flies at {:.1} m/s (Shift: 3 times faster)", camera.fly_speed())).small().color(theme::TEXT_DIM));
            ui.end_row();
        });
    });
    theme::section(ui, "Mouse", |ui| {
        rows(ui, "preferences mouse", |ui| {
            setting(
                ui,
                "Mouse Sensitivity",
                "How far the view turns for the mouse while flying, 10 to 400 %.",
                &mut camera.mouse_sensitivity,
                &default.mouse_sensitivity,
                |ui, sensitivity| {
                    let (low, high) = MOUSE_SENSITIVITY_RANGE;
                    ui.add(number_field::slider(ui, sensitivity, low..=high, " %").max_decimals(0));
                },
            );
            setting(
                ui,
                "Invert Looking Up and Down",
                "Moving the mouse forward looks down, as in a plane.",
                &mut camera.invert_look,
                &default.invert_look,
                |ui, on| {
                    ui.checkbox(on, "");
                },
            );
        });
    });
}

fn autosave(ui: &mut egui::Ui, autosave: &mut AutosavePreferences) {
    let default = AutosavePreferences::default();
    theme::section(ui, "Unsaved Work", |ui| {
        rows(ui, "preferences autosave", |ui| {
            setting(
                ui,
                "Autosave",
                "Keep a copy of unsaved changes in .editor/ every few minutes (Every). A copy right before \
                 playing is always kept, on or off. If the editor closes without saving, it offers the copy \
                 when it opens again. Your level's own file is only written when you save.",
                &mut autosave.on,
                &default.on,
                |ui, on| {
                    ui.checkbox(on, "");
                },
            );
            let on = autosave.on;
            setting(
                ui,
                "Every",
                "Minutes after a change before its copy is kept, 1 to 60 (longer while dragging or typing).",
                &mut autosave.minutes,
                &default.minutes,
                |ui, minutes| {
                    let (low, high) = AUTOSAVE_MINUTES_RANGE;
                    ui.add_enabled(on, number_field::number(ui, minutes, 0.1, low..=high, " min").max_decimals(0));
                },
            );
        });
    });
}

fn startup(ui: &mut egui::Ui, level: &mut StartupLevel) {
    theme::section(ui, "Level", |ui| {
        rows(ui, "preferences startup", |ui| {
            setting(
                ui,
                "Startup Level",
                "Last Level Opened: the level open when the editor last closed. Editor Start Level: the one \
                 Project Settings > Levels names. Either way, the other when that one isn't there, and a \
                 --level file on the command line first.",
                level,
                &StartupLevel::default(),
                |ui, level| {
                    let popup = egui::Id::new("preferences startup level");
                    if is_asked_row(ui, "Startup Level") {
                        ui.memory_mut(|m| m.open_popup(popup));
                    }
                    let button = dropdown_button(ui, popup, level.name(), theme::TEXT, DROPDOWN_WIDTH);
                    dropdown_menu(ui, popup, &button, |ui| {
                        ui.set_min_width(DROPDOWN_WIDTH);
                        for each in StartupLevel::ALL {
                            if ui.radio(*level == each, each.name()).clicked() {
                                *level = each;
                                ui.memory_mut(|m| m.close_popup());
                            }
                        }
                    });
                },
            );
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_speed_is_read_once_from_the_old_viewport_file() {
        let old = "(draw_mode: Lit, snapping: (move_on: true), camera_speed: 3, speed_scale: 2.5, fov: 60.0)";
        let (read, from_old) = Preferences::from_files(None, Some(old));
        assert!(from_old, "taken from viewport.ron");
        assert_eq!((read.camera.speed, read.camera.speed_scale), (3, 2.5));
        assert_eq!(read.interface, InterfacePreferences::default(), "the rest the defaults");

        // Once Preferences.ron is there, it's the one read.
        let text = ron::ser::to_string_pretty(&Preferences { camera: CameraPreferences { speed: 7, ..default() }, ..default() }, default()).unwrap();
        let (read, from_old) = Preferences::from_files(Some(&text), Some(old));
        assert_eq!((read.camera.speed, from_old), (7, false));

        // No old values (or no file): the defaults, nothing to keep.
        assert_eq!(Preferences::from_files(None, Some("(draw_mode: Lit)")), (Preferences::default(), false));
        assert_eq!(Preferences::from_files(None, None), (Preferences::default(), false));
        // Out of range in the old file: brought back in.
        let (read, _) = Preferences::from_files(None, Some("(camera_speed: 20)"));
        assert_eq!(read.camera.speed, 8);
    }

    #[test]
    fn preferences_are_kept_and_read_back() {
        let preferences = Preferences {
            interface: InterfacePreferences { size: 125.0, show_units: false },
            camera: CameraPreferences { speed: 2, speed_scale: 0.5, mouse_sensitivity: 150.0, invert_look: true },
            autosave: AutosavePreferences { on: false, minutes: 10 },
            startup_level: StartupLevel::EditorStartLevel,
            play_in: PlayIn::OwnProgram,
            shortcuts: {
                let mut keymap = Keymap::default();
                keymap.set(Command::MoveTool, vec![shortcuts::Chord::key(KeyCode::KeyT)]);
                keymap
            },
        };
        let path = std::env::temp_dir().join(format!("nos_preferences_{}.ron", std::process::id()));
        preferences.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(Preferences::from_files(Some(&text), None), (preferences, false));
        // A file from before a row was added still reads, that row its default.
        let (old, _) = Preferences::from_files(Some("(camera: (speed: 3))"), None);
        assert_eq!((old.camera.speed, old.camera.mouse_sensitivity, old.autosave.on), (3, 100.0, true));
    }

    #[test]
    fn the_camera_flies_and_turns_as_set() {
        let camera = CameraPreferences::default();
        assert_eq!(camera.fly_speed(), CAMERA_SPEEDS[4], "speed 5, times 1");
        assert_eq!(CameraPreferences { speed: 1, speed_scale: 0.5, ..default() }.fly_speed(), 0.25);
        assert_eq!(CameraPreferences { speed: 99, ..default() }.fly_speed(), 64.0, "kept in range");
        assert_eq!(camera.look_per_pixel(), Vec2::splat(LOOK_PER_PIXEL), "as before Preferences");
        let turned = CameraPreferences { mouse_sensitivity: 200.0, invert_look: true, ..default() }.look_per_pixel();
        assert_eq!(turned, Vec2::new(0.005, -0.005));
    }

    #[test]
    fn autosave_waits_the_minutes_set_or_not_at_all() {
        assert_eq!(AutosavePreferences::default().wait(), Some(60.0), "a minute, as before Preferences");
        assert_eq!(AutosavePreferences { on: true, minutes: 5 }.wait(), Some(300.0));
        assert_eq!(AutosavePreferences { on: true, minutes: 0 }.wait(), Some(60.0), "at least a minute");
        assert_eq!(AutosavePreferences { on: false, minutes: 5 }.wait(), None);
    }

    #[test]
    fn the_startup_level_is_the_one_chosen_if_its_there() {
        let (last, project) = (Some(PathBuf::from("Last.level.ron")), Some(PathBuf::from("Start.level.ron")));
        assert_eq!(StartupLevel::LastLevel.choose(last.clone(), project.clone()), last);
        assert_eq!(StartupLevel::EditorStartLevel.choose(last.clone(), project.clone()), project);
        assert_eq!(StartupLevel::EditorStartLevel.choose(last.clone(), None), last, "none named: the last one");
        assert_eq!(StartupLevel::LastLevel.choose(None, project.clone()), project, "no last one: the project's");
        assert_eq!(StartupLevel::LastLevel.choose(None, None), None);
    }

    #[test]
    fn the_interface_size_stays_in_range() {
        assert_eq!(InterfacePreferences::default().scale(), 1.0);
        assert_eq!(InterfacePreferences { size: 150.0, ..default() }.scale(), 1.5);
        assert_eq!(InterfacePreferences { size: 10.0, ..default() }.scale(), 0.5);
        assert_eq!(InterfacePreferences { size: 900.0, ..default() }.scale(), 2.0);
    }

    #[test]
    fn sections_are_found_by_name_and_search() {
        assert_eq!(Section::named("camera"), Some(Section::CameraAndMouse));
        assert_eq!(Section::named("Camera and Mouse"), Some(Section::CameraAndMouse));
        assert_eq!(Section::named(" autosave "), Some(Section::Autosave));
        assert_eq!(Section::named("startup"), Some(Section::Startup));
        assert_eq!(Section::named("shortcuts"), Some(Section::Shortcuts));
        let keymap = Keymap::default();
        let found = |search: &str| Section::ALL.into_iter().filter(|s| s.matches(search, &keymap)).collect::<Vec<_>>();
        assert_eq!(found("UNITS"), [Section::Interface]);
        assert_eq!(found("sensitivity"), [Section::CameraAndMouse]);
        assert_eq!(found("level opened"), [Section::Startup]);
        assert_eq!(found(""), Section::ALL);
        // Shortcuts by a command's name or its keys, the person's.
        assert_eq!(found("invert selection"), [Section::Shortcuts]);
        assert_eq!(found("ctrl+i"), [Section::Shortcuts]);
        let mut changed = Keymap::default();
        changed.set(Command::MoveTool, vec![shortcuts::Chord::ctrl(KeyCode::KeyM).alt()]);
        assert!(Section::Shortcuts.matches("ctrl+alt+m", &changed) && !Section::Shortcuts.matches("ctrl+alt+m", &keymap));
        assert_eq!(shown_section(Section::Startup, "units", &keymap), Some(Section::Interface));
        assert_eq!(shown_section(Section::Startup, "teleport", &keymap), None);
    }

    /// The texts of a section's page, drawn once in a headless egui.
    fn draw(section: Section, preferences: &mut Preferences) -> Vec<String> {
        let ctx = egui::Context::default();
        ctx.set_fonts(theme::fonts());
        let mut texts = Vec::new();
        for _ in 0..2 {
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| page(ui, section, preferences, &mut KeyCapture::new(shortcuts::SCOPE), ""));
            });
            texts = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
        }
        texts
    }

    #[test]
    fn every_section_shows_its_rows_and_changes_nothing_by_itself() {
        let mut preferences = Preferences::default();
        for section in Section::ALL {
            let texts = draw(section, &mut preferences).join("\n").to_lowercase();
            assert!(texts.contains("yours only"), "{texts}");
            for row in section.rows() {
                // The dropdown shows the chosen one only.
                if *row == "Editor Start Level" {
                    continue;
                }
                assert!(texts.contains(&row.to_lowercase()), "{row} on the {} page: {texts}", section.title());
            }
        }
        assert_eq!(preferences, Preferences::default(), "drawing changes nothing");
        let texts = draw(Section::CameraAndMouse, &mut preferences).join("\n");
        assert!(texts.contains("Flies at 8.0 m/s"), "{texts}");
    }
}
