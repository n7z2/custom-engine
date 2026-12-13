//! The game's own settings, the same for every player: `project.ron` beside its
//! `assets/` folder (Unreal: Project Settings, kept in `Config/Default*.ini`).
//!
//! Until the editor has its Project Settings window (roadmap item 21), the file is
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
    pub rendering: ProjectRendering,
    pub screen: ProjectScreen,
}

/// Project Settings > Description.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectDescription {
    /// The game's name, also its folder for each player's own files (Unreal:
    /// Project Name). Empty: the name of the folder holding `project.ron`.
    pub name: String,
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

    pub fn from_ron(text: &str) -> Result<Self, String> {
        let mut settings: Self = ron::from_str(text).map_err(|e| e.to_string())?;
        settings.rendering.render_scale = clamp_render_scale(settings.rendering.render_scale);
        Ok(settings)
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
    fn no_file_gives_the_defaults() {
        let nowhere = std::env::temp_dir().join("ps2_engine_no_such_dir").join(PROJECT_FILE);
        assert_eq!(ProjectSettings::load(&nowhere), ProjectSettings::default());
    }
}
