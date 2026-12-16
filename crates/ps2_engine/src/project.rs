//! The game's own settings, the same for every player: `project.ron` beside its
//! `assets/` folder (Unreal: Project Settings, kept in `Config/Default*.ini`).
//!
//! The editor's Project Settings window (Edit > Project Settings) shows them and
//! saves the file at each change ([`ProjectSettings::save`]); it can also be
//! written by hand. A missing file, or a missing line in it, means the default.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::settings::WindowMode;

/// The project file's name, in the folder that holds `assets/`.
pub const PROJECT_FILE: &str = "project.ron";

/// Smallest and largest [`ProjectRendering::render_scale`].
pub const RENDER_SCALE_RANGE: (f32, f32) = (0.1, 1.0);

/// Everything in `project.ron`, by section like Unreal's Project Settings.
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectSettings {
    pub description: ProjectDescription,
    pub levels: ProjectLevels,
    pub input: ProjectInput,
    pub rendering: ProjectRendering,
    pub screen: ProjectScreen,
}

/// Project Settings > Input: the keys the game ships with, as mapping contexts
/// of input actions (Unreal: Input Mapping Context assets, and Enhanced Input's
/// Default Mapping Contexts in Project Settings). The engine makes them as play
/// starts, before any class's `on_begin`
/// ([`InputActions::add_project_input`](crate::input_actions::InputActions::add_project_input));
/// game code then reads its actions by name, and may still bind, unbind and turn
/// contexts on and off (`input.bind_key`, `input.add_context`), a players'
/// options menu rebinding on top of these.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectInput {
    pub contexts: Vec<ProjectInputContext>,
}

/// A mapping context of [`ProjectInput`]: a named set of keys bound to actions
/// (Unreal: `UInputMappingContext`, with its entry in Default Mapping Contexts).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectInputContext {
    /// What game code calls it (`input.add_context("Player")`).
    pub name: String,
    /// Where a key is bound in several contexts that are on, the highest has it.
    /// Only counts with [`on_at_start`](Self::on_at_start) (Unreal: Priority
    /// beside Add Immediately): game code turning a context on later gives its
    /// own priority (`input.add_context(name, priority)`), so the editor greys
    /// it out when On at Start is off.
    pub priority: i32,
    /// On as play starts (Unreal: Add Immediately); off, game code turns it on
    /// with `input.add_context`.
    pub on_at_start: bool,
    /// Its keys, in order.
    pub bindings: Vec<ProjectKeyBinding>,
}

impl Default for ProjectInputContext {
    fn default() -> Self {
        Self { name: String::new(), priority: 0, on_at_start: true, bindings: Vec::new() }
    }
}

/// One key of a [`ProjectInputContext`] (Unreal: `FEnhancedActionKeyMapping`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectKeyBinding {
    /// The input action it's bound to ("Jump"), as game code reads it.
    pub action: String,
    /// A key, mouse button or mouse axis by name, as
    /// [`InputKey::from_name`](crate::input_actions::InputKey::from_name) reads
    /// it: "E", "Space", "Shift", "MouseLeft", "MouseXY". Empty: none yet (an
    /// action listed without a key, Unreal's None key), which binds nothing.
    pub key: String,
    /// What it adds to the action's value while held, x y z (for a mouse axis,
    /// times how far it moved). Unreal: the mapping's Negate, Swizzle and Scalar
    /// modifiers. Left out of the file when it's 1 0 0, a plain press.
    #[serde(skip_serializing_if = "is_plain_press")]
    pub value: [f32; 3],
}

/// A [`ProjectKeyBinding::value`] of a key that's simply pressed.
pub const PLAIN_PRESS: [f32; 3] = [1.0, 0.0, 0.0];

fn is_plain_press(value: &[f32; 3]) -> bool {
    *value == PLAIN_PRESS
}

impl Default for ProjectKeyBinding {
    fn default() -> Self {
        Self { action: String::new(), key: String::new(), value: PLAIN_PRESS }
    }
}

impl ProjectKeyBinding {
    /// `key` bound to `action` with `value`.
    pub fn new(action: &str, key: &str, value: [f32; 3]) -> Self {
        Self { action: action.into(), key: key.into(), value }
    }
}

/// Project Settings > Description.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectDescription {
    /// The game's name, also its folder for each player's own files (Unreal:
    /// Project Name). Empty: the name of the folder holding `project.ron`.
    pub name: String,
}

/// Project Settings > Levels: which level opens first (Unreal: Maps & Modes'
/// Game Default Map and Editor Startup Map, `UGameMapsSettings`). Paths in the
/// game's `assets/`, as the editor's asset pickers give them
/// (`levels/Apartment.level.ron`); empty for none.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectLevels {
    /// The level the game opens when it starts (a `--level file` on its command
    /// line comes first). Unreal: Game Default Map.
    pub start_level: String,
    /// The level the editor opens when there's none from the last session (a
    /// `--level file` comes first); empty: the start level. Unreal: Editor
    /// Startup Map.
    pub editor_start_level: String,
}

/// Project Settings > Screen: what a player starts with, until they choose
/// otherwise (`settings` in game code; Unreal: `DefaultGameUserSettings.ini`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectScreen {
    /// Width and height in pixels: a window's inside, or the monitor's mode in
    /// full screen. Borderless uses the monitor's own.
    pub resolution: (u32, u32),
    pub window_mode: WindowMode,
    /// Frames a second at most; 0 for no limit.
    pub frame_rate_limit: f32,
    pub vsync: bool,
}

impl Default for ProjectScreen {
    fn default() -> Self {
        Self { resolution: (1600, 900), window_mode: WindowMode::Windowed, frame_rate_limit: 0.0, vsync: true }
    }
}

/// Project Settings > Rendering.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectRendering {
    /// The 3D picture's size as a share of the screen's, 0.1 to 1 (Unreal: Manual
    /// Screen Percentage, `r.ScreenPercentage`, divided by 100). 1, the default,
    /// draws at the screen's own size; less gives the PS2's big pixels, sharp
    /// (0.4 at 1080p is about a PS2's 448 lines). Widgets keep their size.
    pub render_scale: f32,
}

impl Default for ProjectRendering {
    fn default() -> Self {
        Self { render_scale: 1.0 }
    }
}

/// `render_scale` kept between 0.1 and 1; nonsense becomes 1.
pub fn clamp_render_scale(scale: f32) -> f32 {
    if scale.is_finite() { scale.clamp(RENDER_SCALE_RANGE.0, RENDER_SCALE_RANGE.1) } else { 1.0 }
}

impl ProjectSettings {
    /// The running game's `project.ron`, beside its `assets/` folder.
    pub fn file() -> PathBuf {
        let assets = crate::asset_root();
        assets.parent().map(Path::to_path_buf).unwrap_or_default().join(PROJECT_FILE)
    }

    /// The game's name: [`ProjectDescription::name`], or the project folder's.
    pub fn name(&self) -> String {
        if !self.description.name.trim().is_empty() {
            return self.description.name.trim().to_string();
        }
        let folder = Self::file().parent().and_then(|dir| dir.file_name()).map(|n| n.to_string_lossy().to_string());
        folder.filter(|n| !n.is_empty()).unwrap_or_else(|| "Game".to_string())
    }

    /// [`ProjectLevels::start_level`] as a file in the running game's `assets/`;
    /// none if it isn't set. Unreal: `UGameMapsSettings::GetGameDefaultMap`.
    pub fn start_level(&self) -> Option<PathBuf> {
        asset_file(&self.levels.start_level)
    }

    /// [`ProjectLevels::editor_start_level`] as a file in `assets/`, else the
    /// start level; none if neither is set.
    pub fn editor_start_level(&self) -> Option<PathBuf> {
        asset_file(&self.levels.editor_start_level).or_else(|| self.start_level())
    }

    pub fn from_ron(text: &str) -> Result<Self, String> {
        let mut settings: Self = ron::from_str(text).map_err(|e| e.to_string())?;
        settings.rendering.render_scale = clamp_render_scale(settings.rendering.render_scale);
        Ok(settings)
    }

    /// As the file is written: every setting, a section on each line.
    pub fn to_ron(&self) -> String {
        // Lines end with \n on every system, as the repository keeps text files.
        let pretty =
            ron::ser::PrettyConfig::new().struct_names(false).indentor("    ".to_string()).new_line("\n".to_string());
        let body = ron::ser::to_string_pretty(self, pretty).unwrap_or_default();
        format!("{FILE_HEADER}{body}\n")
    }

    /// Writes the settings to `path` (the editor's Project Settings window
    /// saves at each change, as Unreal writes `Config/Default*.ini`).
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(path, self.to_ron()).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The file's settings; the defaults when there's none, or it can't be read
    /// (said in the log).
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_ron(&text).unwrap_or_else(|e| {
                warn!("{}: {e}; using the default project settings", path.display());
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }
}

/// The comment at the top of a saved `project.ron`.
const FILE_HEADER: &str = "// The game's project settings, the same for every player. The editor's\n\
// Project Settings window (Edit > Project Settings) saves this file; a missing\n\
// line is the default.\n";

/// `relative` (a path in `assets/`, `/` between folders) as a file there; none
/// if it's empty.
fn asset_file(relative: &str) -> Option<PathBuf> {
    let relative = relative.trim();
    (!relative.is_empty()).then(|| crate::asset_root().join(relative))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_lines_are_the_defaults() {
        assert_eq!(ProjectSettings::from_ron("()").unwrap(), ProjectSettings::default());
        assert_eq!(ProjectSettings::default().rendering.render_scale, 1.0, "off by default");
        let low = ProjectSettings::from_ron("(rendering: (render_scale: 0.4))").unwrap();
        assert_eq!(low.rendering.render_scale, 0.4);
        let named = ProjectSettings::from_ron("(description: (name: \"Apartment\"), screen: (window_mode: Borderless))").unwrap();
        assert_eq!(named.name(), "Apartment");
        assert_eq!(named.screen, ProjectScreen { window_mode: WindowMode::Borderless, ..default() });
        assert!(!ProjectSettings::default().name().is_empty(), "the folder's name without one");

        let keys = ProjectSettings::from_ron("(input: (contexts: [(name: \"Hands\", bindings: [(action: \"Use\", key: \"E\")])]))").unwrap();
        let hands = &keys.input.contexts[0];
        assert!(hands.on_at_start && hands.priority == 0, "on at start, priority 0");
        assert_eq!(hands.bindings, [ProjectKeyBinding::new("Use", "E", PLAIN_PRESS)]);
        assert!(ProjectSettings::default().input.contexts.is_empty(), "no keys of its own");
    }

    #[test]
    fn render_scale_is_kept_in_range() {
        let read = |v: &str| ProjectSettings::from_ron(&format!("(rendering: (render_scale: {v}))")).unwrap();
        assert_eq!(read("0.01").rendering.render_scale, 0.1);
        assert_eq!(read("3.0").rendering.render_scale, 1.0);
        assert_eq!(clamp_render_scale(f32::NAN), 1.0);
        assert!(ProjectSettings::from_ron("(rendering: (render_scale: \"big\"))").is_err());
    }

    #[test]
    fn start_levels_are_files_in_assets() {
        let none = ProjectSettings::default();
        assert_eq!((none.start_level(), none.editor_start_level()), (None, None));

        let game = ProjectSettings::from_ron("(levels: (start_level: \"levels/Hall.level.ron\"))").unwrap();
        let hall = crate::asset_root().join("levels/Hall.level.ron");
        assert_eq!(game.start_level(), Some(hall.clone()));
        assert_eq!(game.editor_start_level(), Some(hall), "the editor's is the game's without one");

        let both = ProjectSettings {
            levels: ProjectLevels { start_level: "levels/Hall.level.ron".into(), editor_start_level: " levels/Test.level.ron ".into() },
            ..default()
        };
        assert_eq!(both.editor_start_level(), Some(crate::asset_root().join("levels/Test.level.ron")));
    }

    #[test]
    fn saved_settings_read_back_the_same() {
        let settings = ProjectSettings {
            description: ProjectDescription { name: "Hall \"One\"".into() },
            levels: ProjectLevels { start_level: "levels/Hall.level.ron".into(), editor_start_level: String::new() },
            input: ProjectInput {
                contexts: vec![
                    ProjectInputContext {
                        name: "Player".into(),
                        priority: 1,
                        on_at_start: true,
                        bindings: vec![
                            ProjectKeyBinding::new("Move", "W", [0.0, 1.0, 0.0]),
                            ProjectKeyBinding::new("Jump", "Space", PLAIN_PRESS),
                        ],
                    },
                    ProjectInputContext { name: "Menu".into(), on_at_start: false, ..default() },
                ],
            },
            rendering: ProjectRendering { render_scale: 0.4 },
            screen: ProjectScreen { window_mode: WindowMode::Fullscreen, ..default() },
        };
        let text = settings.to_ron();
        assert!(text.starts_with("// "), "says what the file is");
        assert!(!text.contains('\r'), "the same file on every system");
        assert!(text.contains("start_level: \"levels/Hall.level.ron\""), "{text}");
        assert!(text.contains("value: (0.0, 1.0, 0.0)"), "{text}");
        assert_eq!(text.matches("value:").count(), 1, "a plain press has no value line: {text}");
        assert_eq!(ProjectSettings::from_ron(&text).unwrap(), settings);

        let dir = std::env::temp_dir().join(format!("ps2_engine_project_{}", std::process::id()));
        let file = dir.join("game").join(PROJECT_FILE);
        settings.save(&file).unwrap();
        assert_eq!(ProjectSettings::load(&file), settings);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_file_gives_the_defaults() {
        let nowhere = std::env::temp_dir().join("ps2_engine_no_such_dir").join(PROJECT_FILE);
        assert_eq!(ProjectSettings::load(&nowhere), ProjectSettings::default());
    }
}
