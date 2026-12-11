//! Prefabs: objects with their settings, kept in a file to be placed again. A
//! lamp with its light and hum, a door with its sounds.
//!
//! Placing one copies it: changing the file later doesn't change the copies.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::level::LevelObjectData;

/// Files end in `.prefab.ron`.
pub const PREFAB_EXTENSION: &str = "prefab.ron";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Prefab {
    /// Around x = z = 0. Heights are above the floor it was made on.
    pub objects: Vec<LevelObjectData>,
}

impl Prefab {
    /// From objects in a level, which stay as they are. The first one's place is
    /// the middle.
    pub fn new(mut objects: Vec<LevelObjectData>) -> Self {
        let middle = objects.first().map_or([0.0; 3], |o| o.transform.translation);
        for object in &mut objects {
            object.folder.clear();
            (object.hidden_in_editor, object.locked) = (false, false);
            object.transform.translation[0] -= middle[0];
            object.transform.translation[2] -= middle[2];
        }
        Self { objects }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        ron::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let config = ron::ser::PrettyConfig::default().struct_names(false);
        let text = ron::ser::to_string_pretty(self, config).map_err(|e| e.to_string())?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    }
}
