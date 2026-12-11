//! Screenshots.
//!
//! * **F12** saves the game view (the low resolution render target) to
//!   `screenshots/game-<time>.png`.
//! * `cargo run -p editor -- --screenshot out.png [--frames N]` waits N frames
//!   (default 90, so baking and the scene can settle), saves, and quits.
//!   Handy for checking visuals from a terminal or in CI.
//! * `--save-level FILE` saves the current level at frame 60 (testing).
//! * `--pick X,Y` simulates a viewport click at render-target pixel X,Y
//!   (at frame 60), to test selection without a mouse.
//!
//! * `--light-shapes` keeps the shapes of lights in the picture.
//!
//! The egui panels are drawn after Bevy captures the frame, so captures
//! contain the 3D game view, not the editor UI.

use std::path::PathBuf;

use bevy::{
    prelude::*,
    render::view::screenshot::{save_to_disk, Screenshot, ScreenshotCaptured},
};
use bevy_egui::EguiContexts;
use ps2_engine::prelude::Ps2RenderTarget;

pub struct ScreenshotPlugin;

impl Plugin for ScreenshotPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(AutoScreenshot::from_args())
            .add_systems(Update, (screenshot_hotkey, auto_screenshot));
    }
}

#[derive(Resource, Debug, Default)]
struct AutoScreenshot {
    path: Option<PathBuf>,
    frames: u32,
    elapsed: u32,
    requested: bool,
    pick: Option<Vec2>,
    save_level: Option<PathBuf>,
}

impl AutoScreenshot {
    fn from_args() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let value_after = |flag: &str| {
            args.iter()
                .position(|a| a == flag)
                .and_then(|i| args.get(i + 1))
                .cloned()
        };
        Self {
            path: value_after("--screenshot").map(PathBuf::from),
            save_level: value_after("--save-level").map(PathBuf::from),
            pick: value_after("--pick").and_then(|v| {
                let (x, y) = v.split_once(',')?;
                Some(Vec2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
            }),
            frames: value_after("--frames")
                .and_then(|f| f.parse().ok())
                .unwrap_or(90),
            ..default()
        }
    }
}

fn screenshots_dir() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../screenshots")
}

fn screenshot_hotkey(
    mut commands: Commands,
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    target: Res<Ps2RenderTarget>,
) {
    if !keys.just_pressed(KeyCode::F12) {
        return;
    }
    if contexts.try_ctx_mut().is_some_and(|c| c.wants_keyboard_input()) {
        return;
    }
    let dir = screenshots_dir();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        error!("Can't create {}: {e}", dir.display());
        return;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("game-{stamp}.png"));
    info!("Saving screenshot to {}", path.display());
    commands
        .spawn(Screenshot::image(target.image.clone()))
        .observe(save_to_disk(path));
}

fn auto_screenshot(
    mut commands: Commands,
    mut auto: ResMut<AutoScreenshot>,
    target: Res<Ps2RenderTarget>,
    mut state: ResMut<crate::ui::EditorState>,
    mut levels: EventWriter<ps2_engine::prelude::LevelCommand>,
) {
    if auto.elapsed == 60 {
        if let Some(path) = auto.save_level.clone() {
            levels.write(ps2_engine::prelude::LevelCommand::Save(path));
        }
        if let Some(pick) = auto.pick {
            info!("Simulated viewport click at {pick}");
            state.pending_pick = Some(pick);
        }
    }
    let Some(path) = auto.path.clone() else {
        if auto.elapsed <= 60 {
            auto.elapsed += 1;
        }
        return;
    };
    state.game_view = !std::env::args().any(|a| a == "--light-shapes");
    auto.elapsed += 1;
    if auto.requested || auto.elapsed < auto.frames {
        return;
    }
    auto.requested = true;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(dir);
    }
    info!("Auto screenshot → {}", path.display());
    commands
        .spawn(Screenshot::image(target.image.clone()))
        .observe(save_to_disk(path))
        .observe(|_: Trigger<ScreenshotCaptured>, mut exit: EventWriter<AppExit>| {
            exit.write(AppExit::Success);
        });
}
