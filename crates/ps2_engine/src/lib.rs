//! `ps2_engine` – a small runtime layer on top of Bevy for PS2-era looking
//! first / third person games.
//!
//! * [`render`]  – vertex-lit (Gouraud) material, baked vertex-colour lighting,
//!   per-vertex fog, 16-bit colour + ordered dither, low-res render target.
//! * [`bake`]    – in-engine vertex lighting baker (sun, point lights, AO).
//! * [`shadows`] – dynamic blob shadows (the classic PS2 approach).
//! * [`video`]   – video textures: play a video on any mesh (e.g. a TV).
//! * [`anim`]    – glTF / Mixamo animation playback and a keyframe sequencer.
//! * [`physics`] – collision for level geometry (`avian3d`).
//! * [`actor`]   – game code: actor classes with on_begin / on_tick / on_event / on_end and the engine grouped by system.
//! * [`character`] – pawns and walking characters, for players and AI.
//! * [`nav`]     – sending characters to a place or an object.
//! * [`player`]  – first / third person controller.
//! * [`sound`]   – 3D sound, ambience and footsteps.
//! * [`demo`]    – a test level built from primitives.
//! * [`widget`]  – a game's own interface, made of building blocks.
//! * [`project`] – the game's own settings, `project.ron` (Unreal: Project Settings).

pub mod actor;
pub mod anim;
pub mod bake;
pub mod cctv;
pub mod character;
pub mod demo;
pub mod flashlight;
pub mod level;
pub mod look;
pub mod nav;
pub mod object_light;
pub mod particles;
pub mod physics;
pub mod player;
pub mod prefab;
pub mod project;
pub mod render;
pub mod shadows;
pub mod sound;
pub mod testing;
pub mod video;
pub mod widget;

use bevy::{
    app::PluginGroupBuilder,
    image::{ImageAddressMode, ImageSamplerDescriptor},
    prelude::*,
};

/// Asset folder, relative to the crate running: each game keeps its assets in an
/// `assets/` folder next to its `Cargo.toml`, like Unreal's `Content/`.
pub const ASSET_DIR: &str = "assets";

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
        if !app.world().contains_resource::<project::ProjectSettings>() {
            app.insert_resource(project::ProjectSettings::load(&project::ProjectSettings::file()));
        }
        app.insert_state(self.start_mode).add_plugins((
            render::Ps2RenderPlugin,
            bake::BakePlugin,
            shadows::BlobShadowPlugin,
            video::VideoTexturePlugin,
            anim::AnimPlugin,
            physics::PhysicsPlugin,
            actor::ActorPlugin,
            character::CharacterPlugin,
            nav::NavPlugin,
            player::PlayerPlugin,
            flashlight::FlashlightPlugin,
            object_light::ObjectLightPlugin,
            (level::LevelPlugin, look::LookPlugin, particles::ParticlesPlugin, cctv::CctvPlugin),
        ))
        .add_plugins((sound::SoundPlugin::default(), widget::WidgetPlugin));
    }
}

/// Absolute path of the `assets/` folder, resolved the same way Bevy's asset
/// server does (`BEVY_ASSET_ROOT`, else `CARGO_MANIFEST_DIR`, else the exe dir).
pub fn asset_root() -> std::path::PathBuf {
    std::env::var_os("BEVY_ASSET_ROOT")
        .or_else(|| std::env::var_os("CARGO_MANIFEST_DIR"))
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        })
        .unwrap_or_default()
        .join(ASSET_DIR)
}

/// Bevy's default plugins configured for the PS2 look (nearest filtering)
/// and the running crate's `assets/` folder.
pub fn default_plugins(title: &str) -> PluginGroupBuilder {
    DefaultPlugins
        .build()
        .disable::<bevy::audio::AudioPlugin>() // see `sound`
        .set(ImagePlugin {
            // Textures repeat, so walls and floors can tile them.
            default_sampler: ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                ..ImageSamplerDescriptor::nearest()
            },
        })
        .set(AssetPlugin {
            file_path: ASSET_DIR.to_string(),
            ..default()
        })
        .set(window_plugin(title))
        .set(bevy::render::RenderPlugin {
            // Edges drawn as lines: `DrawMode::Wireframe`.
            render_creation: bevy::render::settings::WgpuSettings {
                features: bevy::render::settings::WgpuFeatures::POLYGON_MODE_LINE,
                ..default()
            }
            .into(),
            ..default()
        })
        .add(bevy::pbr::wireframe::WireframePlugin::default())
}

/// The window, 1600 by 900 unless `--window 1280x720` asks for another size
/// (Unreal's `-ResX=1280 -ResY=720`), in screen points.
pub fn window_plugin(title: &str) -> WindowPlugin {
    let size = window_size_arg(std::env::args()).unwrap_or(Vec2::new(1600.0, 900.0));
    WindowPlugin {
        primary_window: Some(Window {
            title: title.to_string(),
            resolution: size.into(),
            ..default()
        }),
        ..default()
    }
}

/// The size after `--window`, like `1280x720`.
fn window_size_arg(args: impl Iterator<Item = String>) -> Option<Vec2> {
    let value = args.skip_while(|a| a != "--window").nth(1)?;
    match value.split_once('x').map(|(w, h)| (w.parse::<u32>(), h.parse::<u32>())) {
        Some((Ok(w @ 64..=16384), Ok(h @ 64..=16384))) => Some(Vec2::new(w as f32, h as f32)),
        _ => {
            warn!("--window {value}: expected something like 1280x720");
            None
        }
    }
}

pub mod prelude {
    pub use crate::actor::{Actor, ActorAppExt, ActorContext, ActorData, ActorRegistry, Bounds, Hit, TimerHandle};
    pub use crate::actor::cpp::{CppActor, CppAppExt};
    pub use crate::character::{Character, Pawn};
    pub use crate::nav::{MoveEnd, MoveResult};
    pub use crate::anim::{
        sequence::{ActiveSequence, Interp, Sequence, TransformKey, TransformTrack},
        AnimatedModel, AnimationLibrary, PlayAnimation, SkeletonBakeJob,
    };
    pub use crate::cctv::{CameraFeed, SecurityCamera};
    pub use crate::widget::{PlacedWidget, WidgetSpace};
    pub use crate::bake::{BakeLightingRequest, BakeReport, BakeSettings, StaticGeometry};
    pub use crate::demo::{demo_level, spawn_demo_level, DemoPlugin};
    pub use crate::flashlight::Flashlight;
    pub use crate::look::Look;
    pub use crate::prefab::{Prefab, PREFAB_EXTENSION};
    pub use crate::level::{
        Folder, HiddenInEditor, HiddenInGame, LevelFolders, ListOrder, Locked, NoCollision,
        level_path, spawn_object, CurrentLevel, Level, LevelCommand, LevelObject, LevelObjectData,
        ObjectKind, Shape, LEVEL_EXTENSION,
    };
    pub use crate::particles::Particles;
    pub use crate::physics::PhysicsProp;
    pub use crate::player::{PlayerCamera, PlayerController, ViewMode};
    pub use crate::render::{
        ps2_camera, KeepStandardMaterial, EDITOR_LAYER, LightMobility, Ps2Camera, Ps2Environment, Ps2Material,
        Ps2PointLight, Ps2PresentPlugin, Ps2RenderSettings, Ps2RenderTarget, Ps2SpotLight,
    };
    pub use crate::render::draw_mode::{DrawMode, ShowFlag, ShowFlags};
    pub use crate::render::sky::{Clouds, Sky};
    pub use crate::render::vhs::{Vhs, VhsLook};
    pub use crate::shadows::{BlobShadow, BlobShadowDecal, Effect};
    pub use crate::sound::{
        zone::SoundZone, Attenuation, FalloffCurve, Footsteps, SoundBus, SoundPlace, SoundShape, SoundSource, SoundVolumes,
    };
    pub use crate::video::{VideoScreen, VideoSource};
    pub use crate::{asset_root, default_plugins, EngineMode, Ps2EnginePlugin, ASSET_DIR};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_window_size_argument() {
        let read = |args: &[&str]| window_size_arg(args.iter().map(|a| a.to_string()));
        assert_eq!(read(&["game"]), None);
        assert_eq!(read(&["game", "--window", "1280x720"]), Some(Vec2::new(1280.0, 720.0)));
        assert_eq!(read(&["game", "--window", "big"]), None);
        assert_eq!(read(&["game", "--window", "0x0"]), None);
    }
}
