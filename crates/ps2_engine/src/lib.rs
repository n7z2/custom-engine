//! `ps2_engine` – a small runtime layer on top of Bevy for PS2-era looking
//! first / third person games.
//!
//! * [`render`]  – vertex-lit (Gouraud) material, baked vertex-colour lighting,
//!   per-vertex fog, 16-bit colour + ordered dither, low-res render target.
//! * [`bake`]    – in-engine vertex lighting baker (sun, point lights, AO).
//! * [`shadows`] – dynamic blob shadows (the classic PS2 approach).
//! * [`video`]   – video textures: play a video on any mesh (e.g. a TV).
//! * [`anim`]    – glTF / Mixamo animation playback and a keyframe sequencer.
//! * [`player`]  – first / third person controller.
//! * [`demo`]    – a test level built from primitives.

pub mod anim;
pub mod bake;
pub mod demo;
pub mod player;
pub mod render;
pub mod shadows;
pub mod video;

use bevy::{app::PluginGroupBuilder, prelude::*};

/// Asset folder, relative to the crate running (`crates/<name>/`).
pub const ASSET_DIR: &str = "../../assets";

/// Whether the world is being edited or played.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EngineMode {
    #[default]
    Editing,
    Playing,
}

/// Adds every runtime system of the engine.
#[derive(Default)]
pub struct Ps2EnginePlugin {
    pub start_mode: EngineMode,
}

impl Plugin for Ps2EnginePlugin {
    fn build(&self, app: &mut App) {
        app.insert_state(self.start_mode).add_plugins((
            render::Ps2RenderPlugin,
            bake::BakePlugin,
            shadows::BlobShadowPlugin,
            video::VideoTexturePlugin,
            anim::AnimPlugin,
            player::PlayerPlugin,
        ));
    }
}

/// Bevy's default plugins configured for the PS2 look (nearest filtering)
/// and the shared `assets/` folder at the repo root.
pub fn default_plugins(title: &str) -> PluginGroupBuilder {
    DefaultPlugins
        .set(ImagePlugin::default_nearest())
        .set(AssetPlugin {
            file_path: ASSET_DIR.to_string(),
            ..default()
        })
        .set(WindowPlugin {
            primary_window: Some(Window {
                title: title.to_string(),
                resolution: (1600.0_f32, 900.0_f32).into(),
                ..default()
            }),
            ..default()
        })
}

pub mod prelude {
    pub use crate::anim::{
        sequence::{ActiveSequence, Interp, Sequence, TransformKey, TransformTrack},
        AnimatedModel, AnimationLibrary, PlayAnimation, SkeletonBakeJob,
    };
    pub use crate::bake::{BakeLightingRequest, BakeReport, BakeSettings, StaticGeometry};
    pub use crate::demo::{spawn_demo_level, spawn_tv, DemoPlugin};
    pub use crate::player::{PlayerCamera, PlayerController, ViewMode};
    pub use crate::render::{
        ps2_camera, KeepStandardMaterial, LightMobility, Ps2Camera, Ps2Environment, Ps2Material,
        Ps2PointLight, Ps2PresentPlugin, Ps2RenderSettings, Ps2RenderTarget,
    };
    pub use crate::shadows::{BlobShadow, BlobShadowDecal};
    pub use crate::video::{VideoScreen, VideoSource};
    pub use crate::{default_plugins, EngineMode, Ps2EnginePlugin, ASSET_DIR};
}
