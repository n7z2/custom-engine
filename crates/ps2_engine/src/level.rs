//! Levels: save / load the editable world as a RON file.
//!
//! A [`Level`] is a list of [`LevelObjectData`]. Each object describes how to
//! *rebuild* itself (a glTF model, a primitive, a light, a TV, the player...)
//! rather than storing meshes, so procedurally generated content round-trips.
//! Every spawned root carries a [`LevelObject`] component recording its kind;
//! saving reads that plus the live Transform / light / flag components.
//!
//! Files live in `assets/levels/*.level.ron`. Drive it with [`LevelCommand`]
//! events; [`CurrentLevel`] tracks the open file.
//!
//! Only root objects are saved: edits to a model's children are not kept.

use std::path::{Path, PathBuf};

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::mesh::{Indices, PrimitiveTopology},
};
use serde::{Deserialize, Serialize};

use crate::{
    actor::ActorData,
    anim::AnimatedModel,
    asset_root,
    bake::{clear_static, BakeCountdown, StaticGeometry},
    demo::{checker_image, DemoFlicker, DemoOrbit},
    physics::{CollisionReady, PhysicsProp},
    player::PlayerController,
    render::{LightMobility, Ps2Environment, Ps2Material, Ps2PointLight},
    shadows::BlobShadow,
    sound::{Footsteps, SoundSource},
    video::{VideoScreen, VideoSource},
};

pub const LEVEL_EXTENSION: &str = "level.ron";
/// `texture` value for the built-in checker pattern.
pub const BUILTIN_CHECKER: &str = "builtin:checker";

pub struct LevelPlugin;

impl Plugin for LevelPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<LevelCommand>()
            .init_resource::<CurrentLevel>()
            .add_systems(PreUpdate, handle_level_commands);
    }
}

// ---------------------------------------------------------------------------
// File format
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Level {
    pub name: String,
    #[serde(default)]
    pub environment: EnvironmentData,
    /// Folders in the editor's list, so empty ones are kept. "A/B" is B in A.
    #[serde(default)]
    pub folders: Vec<String>,
    pub objects: Vec<LevelObjectData>,
}

impl Level {
    pub fn empty(name: &str) -> Self {
        Self {
            name: name.into(),
            environment: EnvironmentData::default(),
            folders: Vec::new(),
            objects: vec![LevelObjectData::new(
                "Ground",
                Transform::IDENTITY,
                ObjectKind::Primitive {
                    shape: Shape::Plane {
                        size: [40.0, 40.0],
                        subdivisions: 59,
                    },
                    color: [1.0; 4],
                    texture: Some(BUILTIN_CHECKER.into()),
                    vertex_color_is_lighting: true,
                    glow: false,
                },
            )
            .with_static()],
        }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        ron::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let config = ron::ser::PrettyConfig::default().struct_names(false);
        let text = ron::ser::to_string_pretty(self, config).map_err(|e| e.to_string())?;
        write_safely(path, &text)
    }
}

/// Writes a file next to it first, so that a crash halfway doesn't leave half a
/// level.
pub fn write_safely(path: &Path, text: &str) -> Result<(), String> {
    let error = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(error)?;
    }
    let mut new = path.as_os_str().to_owned();
    new.push(".new");
    std::fs::write(&new, text).map_err(error)?;
    std::fs::rename(&new, path).map_err(error)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnvironmentData {
    pub ambient_color: [f32; 3],
    pub ambient_intensity: f32,
    pub sun_direction: [f32; 3],
    pub sun_color: [f32; 3],
    pub sun_intensity: f32,
    pub fog_enabled: bool,
    pub fog_color: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    pub color_levels: f32,
    pub dither: bool,
}

fn srgb3(c: Color) -> [f32; 3] {
    let s = c.to_srgba();
    [s.red, s.green, s.blue]
}

fn from_srgb3(c: [f32; 3]) -> Color {
    Color::srgb(c[0], c[1], c[2])
}

impl From<&Ps2Environment> for EnvironmentData {
    fn from(e: &Ps2Environment) -> Self {
        Self {
            ambient_color: srgb3(e.ambient_color),
            ambient_intensity: e.ambient_intensity,
            sun_direction: e.sun_direction.to_array(),
            sun_color: srgb3(e.sun_color),
            sun_intensity: e.sun_intensity,
            fog_enabled: e.fog_enabled,
            fog_color: srgb3(e.fog_color),
            fog_start: e.fog_start,
            fog_end: e.fog_end,
            color_levels: e.color_levels,
            dither: e.dither,
        }
    }
}

impl From<&EnvironmentData> for Ps2Environment {
    fn from(d: &EnvironmentData) -> Self {
        Self {
            ambient_color: from_srgb3(d.ambient_color),
            ambient_intensity: d.ambient_intensity,
            sun_direction: Vec3::from_array(d.sun_direction),
            sun_color: from_srgb3(d.sun_color),
            sun_intensity: d.sun_intensity,
            fog_enabled: d.fog_enabled,
            fog_color: from_srgb3(d.fog_color),
            fog_start: d.fog_start,
            fog_end: d.fog_end,
            color_levels: d.color_levels,
            dither: d.dither,
        }
    }
}

impl Default for EnvironmentData {
    fn default() -> Self {
        (&Ps2Environment::default()).into()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TransformData {
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
}

impl From<&Transform> for TransformData {
    fn from(t: &Transform) -> Self {
        Self {
            translation: t.translation.to_array(),
            rotation: t.rotation.to_array(),
            scale: t.scale.to_array(),
        }
    }
}

impl From<&TransformData> for Transform {
    fn from(t: &TransformData) -> Self {
        Transform {
            translation: Vec3::from_array(t.translation),
            rotation: Quat::from_array(t.rotation).normalize(),
            scale: Vec3::from_array(t.scale),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Cuboid { size: [f32; 3] },
    Plane { size: [f32; 2], subdivisions: u32 },
    Sphere { radius: f32 },
    Capsule { radius: f32, length: f32 },
    Cylinder { radius: f32, height: f32 },
}

impl Shape {
    pub fn mesh(&self) -> Mesh {
        match *self {
            Shape::Cuboid { size } => box_mesh(size.into()),
            Shape::Plane { size, subdivisions } => Plane3d::default()
                .mesh()
                .size(size[0], size[1])
                .subdivisions(subdivisions)
                .into(),
            Shape::Sphere { radius } => Sphere::new(radius).mesh().uv(24, 16),
            Shape::Capsule { radius, length } => Capsule3d::new(radius, length).into(),
            Shape::Cylinder { radius, height } => {
                Cylinder::new(radius, height).mesh().resolution(16).into()
            }
        }
    }
}

/// Largest gap between the points of a box, in metres. Lighting is worked out
/// at the points, so walls need plenty of them.
const BOX_CELL: f32 = 0.2;

/// A box with a grid of points on each side, and textures that repeat every
/// metre instead of stretching.
fn box_mesh(size: Vec3) -> Mesh {
    let (mut positions, mut normals, mut uvs, mut indices) = (vec![], vec![], vec![], vec![]);
    let half = size / 2.0;
    for (normal, right) in [
        (Vec3::X, Vec3::NEG_Z),
        (Vec3::NEG_X, Vec3::Z),
        (Vec3::Y, Vec3::X),
        (Vec3::NEG_Y, Vec3::X),
        (Vec3::Z, Vec3::X),
        (Vec3::NEG_Z, Vec3::NEG_X),
    ] {
        let up = normal.cross(right);
        let (width, height) = ((right * size).length(), (up * size).length());
        let cells = |length: f32| ((length / BOX_CELL).ceil() as u32).clamp(1, 64);
        let (columns, rows) = (cells(width), cells(height));
        let first = positions.len() as u32;
        for row in 0..=rows {
            for column in 0..=columns {
                let (u, v) = (column as f32 / columns as f32, row as f32 / rows as f32);
                let at = normal * half + right * (u - 0.5) * width + up * (v - 0.5) * height;
                positions.push(at.to_array());
                normals.push(normal.to_array());
                uvs.push([u * width, (1.0 - v) * height]);
            }
        }
        for row in 0..rows {
            for column in 0..columns {
                let a = first + row * (columns + 1) + column;
                let b = a + columns + 1;
                indices.extend([a, a + 1, b + 1, a, b + 1, b]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// How to rebuild an object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ObjectKind {
    /// A glTF file (path relative to `assets/`).
    Model {
        path: String,
        #[serde(default)]
        animated: bool,
        #[serde(default)]
        autoplay: Option<String>,
    },
    Primitive {
        shape: Shape,
        /// sRGB + alpha.
        color: [f32; 4],
        /// Path relative to `assets/`, or [`BUILTIN_CHECKER`].
        #[serde(default)]
        texture: Option<String>,
        #[serde(default = "default_true")]
        vertex_color_is_lighting: bool,
        /// Shows its full colour whatever the lighting: neon tubes, screens.
        /// Place a light next to it to light the room.
        #[serde(default)]
        glow: bool,
    },
    PointLight {
        color: [f32; 3],
        intensity: f32,
        range: f32,
        mode: LightMobility,
        /// Metres along X, for light bars and neon tubes.
        #[serde(default)]
        length: f32,
        #[serde(default = "default_true")]
        shadows: bool,
    },
    /// Shines along the object's forward direction (-Z).
    SpotLight {
        color: [f32; 3],
        intensity: f32,
        range: f32,
        /// Degrees from the middle of the cone to its edge.
        angle: f32,
        mode: LightMobility,
        #[serde(default = "default_true")]
        shadows: bool,
    },
    /// A TV; `video` is a path relative to `assets/` or `None` for the test pattern.
    Tv { video: Option<String> },
    /// A sound that comes from here.
    Sound(SoundSource),
    /// The player (controller + capsule).
    Player,
    /// A stand-in person, to attach character classes to before there's a model.
    Mannequin,
    Empty,
}

impl ObjectKind {
    /// The file in `assets/` this is made from.
    pub fn asset_path_mut(&mut self) -> Option<&mut String> {
        match self {
            Self::Model { path, .. } => Some(path),
            Self::Primitive { texture, .. } => texture.as_mut(),
            Self::Tv { video } => video.as_mut(),
            Self::Sound(source) => Some(&mut source.sound),
            _ => None,
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlobShadowData {
    pub radius: f32,
    pub opacity: f32,
    pub max_distance: f32,
}

impl From<BlobShadowData> for BlobShadow {
    fn from(b: BlobShadowData) -> Self {
        Self {
            radius: b.radius,
            opacity: b.opacity,
            max_distance: b.max_distance,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrbitData {
    pub center: [f32; 3],
    pub radius: f32,
    pub speed: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelObjectData {
    pub name: String,
    /// Where it is in the editor's list: "Kitchen/Lights", or empty.
    #[serde(default)]
    pub folder: String,
    pub transform: TransformData,
    pub kind: ObjectKind,
    #[serde(default)]
    pub static_geometry: bool,
    #[serde(default)]
    pub blob_shadow: Option<BlobShadowData>,
    #[serde(default)]
    pub orbit: Option<OrbitData>,
    #[serde(default)]
    pub flicker: bool,
    /// Moves physically while playing.
    #[serde(default)]
    pub physics: Option<PhysicsProp>,
    /// Sound file or folder for steps on it; empty is silent.
    #[serde(default)]
    pub footsteps: String,
    /// Game code attached to it.
    #[serde(default)]
    pub actor: Option<ActorData>,
    /// Not shown in the editor. The game does show it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden_in_editor: bool,
    /// Can't be selected in the viewport, moved or deleted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

impl LevelObjectData {
    /// Every text in it that may be the path of an asset.
    pub fn asset_paths_mut(&mut self) -> Vec<&mut String> {
        let mut paths: Vec<_> = self.kind.asset_path_mut().into_iter().collect();
        paths.push(&mut self.footsteps);
        if let Some(actor) = &mut self.actor {
            paths.extend(actor.texts_mut());
        }
        paths
    }

    pub fn new(name: impl Into<String>, transform: Transform, kind: ObjectKind) -> Self {
        Self {
            name: name.into(),
            folder: String::new(),
            transform: (&transform).into(),
            kind,
            static_geometry: false,
            blob_shadow: None,
            orbit: None,
            flicker: false,
            physics: None,
            footsteps: String::new(),
            actor: None,
            hidden_in_editor: false,
            locked: false,
        }
    }

    pub fn in_folder(mut self, folder: &str) -> Self {
        self.folder = folder.into();
        self
    }

    pub fn with_actor(mut self, actor: ActorData) -> Self {
        self.actor = Some(actor);
        self
    }

    pub fn with_physics(mut self, mass: f32) -> Self {
        self.physics = Some(PhysicsProp { mass });
        self
    }

    pub fn with_static(mut self) -> Self {
        self.static_geometry = true;
        self
    }

    pub fn with_blob_shadow(mut self) -> Self {
        let b = BlobShadow::default();
        self.blob_shadow = Some(BlobShadowData {
            radius: b.radius,
            opacity: b.opacity,
            max_distance: b.max_distance,
        });
        self
    }
}

// ---------------------------------------------------------------------------
// Runtime
// ---------------------------------------------------------------------------

/// Marks a root entity that belongs to the level and how to rebuild it.
#[derive(Component, Clone, Debug)]
pub struct LevelObject(pub ObjectKind);

/// [`LevelObjectData::folder`] of an object that's in one.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct Folder(pub String);

/// [`LevelObjectData::hidden_in_editor`].
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct HiddenInEditor;

/// [`LevelObjectData::locked`].
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Locked;

/// [`Level::folders`] of the open level.
#[derive(Resource, Default, Clone, Debug, PartialEq, Eq)]
pub struct LevelFolders(pub Vec<String>);

/// Position in the level's list. Later objects get higher numbers.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ListOrder(pub u64);

#[derive(Resource, Default)]
struct NextListOrder(u64);

#[derive(Event, Clone, Debug)]
pub enum LevelCommand {
    Save(PathBuf),
    Load(PathBuf),
    /// Replace the world with an in-memory level (e.g. `Level::empty`, the demo).
    Replace(Level),
}

#[derive(Resource, Default, Clone, Debug)]
pub struct CurrentLevel {
    pub name: String,
    /// File the level was loaded from / saved to.
    pub path: Option<PathBuf>,
    /// Result of the last save / load, for the UI.
    pub message: Option<String>,
    /// Goes up every time the world is replaced (load / new level).
    pub generation: u32,
    /// Goes up every time it's saved.
    pub saves: u32,
}

/// `assets/levels/<name>.level.ron`
pub fn level_path(name: &str) -> PathBuf {
    asset_root()
        .join("levels")
        .join(format!("{name}.{LEVEL_EXTENSION}"))
}

/// Spawns one object (and its children) into the world.
pub fn spawn_object(world: &mut World, data: &LevelObjectData) -> Entity {
    let transform = Transform::from(&data.transform);
    let mut next = world.get_resource_or_init::<NextListOrder>();
    let order = ListOrder(next.0);
    next.0 += 1;
    let id = world
        .spawn((
            Name::new(data.name.clone()),
            transform,
            Visibility::default(),
            LevelObject(data.kind.clone()),
            order,
        ))
        .id();

    match &data.kind {
        ObjectKind::Model {
            path,
            animated,
            autoplay,
        } => {
            let server = world.resource::<AssetServer>().clone();
            if *animated {
                world.entity_mut(id).insert(AnimatedModel {
                    gltf: server.load(path.clone()),
                    autoplay: autoplay.clone(),
                });
            } else {
                world.entity_mut(id).insert(SceneRoot(
                    server.load(GltfAssetLabel::Scene(0).from_asset(path.clone())),
                ));
            }
        }
        ObjectKind::Primitive {
            shape,
            color,
            texture,
            vertex_color_is_lighting,
            glow,
        } => {
            let texture = match texture.as_deref() {
                None => None,
                Some(BUILTIN_CHECKER) => Some(world.resource_mut::<Assets<Image>>().add(
                    checker_image(256, 16, [150, 140, 120], [100, 94, 84]),
                )),
                Some(path) => Some(world.resource::<AssetServer>().load(path.to_owned())),
            };
            let mesh = world.resource_mut::<Assets<Mesh>>().add(shape.mesh());
            let material = world.resource_mut::<Assets<Ps2Material>>().add(Ps2Material {
                texture,
                base_color: Color::srgba(color[0], color[1], color[2], color[3]),
                vertex_color_is_lighting: *vertex_color_is_lighting,
                unlit: *glow,
                ..default()
            });
            world
                .entity_mut(id)
                .insert((Mesh3d(mesh), MeshMaterial3d(material)));
        }
        ObjectKind::PointLight { .. } | ObjectKind::SpotLight { .. } => {
            let light = light_from_kind(&data.kind).unwrap_or_default();
            if data.flicker {
                world.entity_mut(id).insert(DemoFlicker {
                    base_intensity: light.intensity,
                });
            }
            world.entity_mut(id).insert(light);
        }
        ObjectKind::Sound(source) => {
            world.entity_mut(id).insert(source.clone());
        }
        ObjectKind::Tv { video } => {
            let source = match video {
                Some(rel) => VideoSource::File(asset_root().join(rel)),
                None => VideoSource::TestPattern,
            };
            build_tv(world, id, source);
        }
        ObjectKind::Player => {
            build_mannequin(world, id, Color::srgb(0.85, 0.75, 0.3));
            world.entity_mut(id).insert(PlayerController::default());
        }
        ObjectKind::Mannequin => build_mannequin(world, id, Color::srgb(0.6, 0.6, 0.65)),
        ObjectKind::Empty => {}
    }

    let mut entity = world.entity_mut(id);
    if !data.folder.is_empty() {
        entity.insert(Folder(data.folder.clone()));
    }
    if data.static_geometry {
        entity.insert(StaticGeometry);
    }
    if let Some(b) = data.blob_shadow {
        entity.insert(BlobShadow::from(b));
    }
    if let Some(prop) = data.physics {
        entity.insert(prop);
    }
    if !data.footsteps.is_empty() {
        entity.insert(Footsteps(data.footsteps.clone()));
    }
    if let Some(actor) = &data.actor {
        entity.insert(actor.clone());
    }
    if data.hidden_in_editor {
        entity.insert(HiddenInEditor);
    }
    if data.locked {
        entity.insert(Locked);
    }
    if let Some(o) = data.orbit {
        entity.insert(DemoOrbit {
            center: Vec3::from_array(o.center),
            radius: o.radius,
            speed: o.speed,
        });
    }
    id
}

/// A person-sized capsule standing on the object's position.
fn build_mannequin(world: &mut World, id: Entity, color: Color) {
    let material = world.resource_mut::<Assets<Ps2Material>>().add(Ps2Material {
        base_color: color,
        vertex_color_is_lighting: false,
        ..default()
    });
    let capsule = world
        .resource_mut::<Assets<Mesh>>()
        .add(Capsule3d::new(0.4, 1.0));
    world.entity_mut(id).with_children(|p| {
        p.spawn((
            Name::new("Body"),
            Mesh3d(capsule),
            MeshMaterial3d(material),
            Transform::from_xyz(0.0, 0.9, 0.0),
        ));
    });
}

fn build_tv(world: &mut World, id: Entity, source: VideoSource) {
    let body = world.resource_mut::<Assets<Ps2Material>>().add(Ps2Material {
        base_color: Color::srgb(0.15, 0.14, 0.13),
        ..default()
    });
    let (stand, case, screen) = {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        (
            meshes.add(Cuboid::new(2.2, 0.8, 0.8)),
            meshes.add(Cuboid::new(1.8, 1.15, 0.6)),
            meshes.add(Rectangle::new(1.55, 0.95)),
        )
    };
    world.entity_mut(id).with_children(|tv| {
        tv.spawn((
            Name::new("TV Stand"),
            Mesh3d(stand),
            MeshMaterial3d(body.clone()),
            Transform::from_xyz(0.0, 0.4, 0.0),
        ));
        tv.spawn((
            Name::new("TV Body"),
            Mesh3d(case),
            MeshMaterial3d(body),
            Transform::from_xyz(0.0, 1.4, 0.0),
        ));
        tv.spawn((
            Name::new("TV Screen"),
            Mesh3d(screen),
            VideoScreen {
                source,
                brightness: 1.2,
                ..default()
            },
            Transform::from_xyz(0.0, 1.4, 0.305),
        ));
    });
}

/// Despawns the current level and spawns `level`.
pub fn replace_level(world: &mut World, level: &Level) {
    let existing: Vec<Entity> = world
        .query_filtered::<Entity, With<LevelObject>>()
        .iter(world)
        .collect();
    for e in existing {
        if let Ok(entity) = world.get_entity_mut(e) {
            entity.despawn();
        }
    }
    *world.resource_mut::<Ps2Environment>() = (&level.environment).into();
    world.insert_resource(LevelFolders(level.folders.clone()));
    for object in &level.objects {
        spawn_object(world, object);
    }
    world.resource_mut::<BakeCountdown>().0 = Some(3);
    world.resource_mut::<CurrentLevel>().generation += 1;
    // If this happens while playing, wait for the new level's collision.
    if let Some(mut ready) = world.get_resource_mut::<CollisionReady>() {
        *ready = default();
    }
}

fn light_from_kind(kind: &ObjectKind) -> Option<Ps2PointLight> {
    match *kind {
        ObjectKind::PointLight { color, intensity, range, mode, length, shadows } => {
            let color = from_srgb3(color);
            Some(Ps2PointLight { color, intensity, range, mode, length, angle: None, shadows })
        }
        ObjectKind::SpotLight { color, intensity, range, angle, mode, shadows } => {
            let (color, angle) = (from_srgb3(color), Some(angle));
            Some(Ps2PointLight { color, intensity, range, mode, length: 0.0, angle, shadows })
        }
        _ => None,
    }
}

fn light_to_kind(light: &Ps2PointLight, intensity: f32) -> ObjectKind {
    let Ps2PointLight { range, mode, length, shadows, .. } = *light;
    let color = srgb3(light.color);
    match light.angle {
        None => ObjectKind::PointLight { color, intensity, range, mode, length, shadows },
        Some(angle) => ObjectKind::SpotLight { color, intensity, range, angle, mode, shadows },
    }
}

/// Current state of one level object, or `None` if it isn't one.
pub fn object_data(entity: EntityRef) -> Option<LevelObjectData> {
    let mut kind = entity.get::<LevelObject>()?.0.clone();
    let mut transform = TransformData::from(entity.get::<Transform>()?);
    let orbit = entity.get::<DemoOrbit>();
    let flicker = entity.get::<DemoFlicker>();

    // Lights may have been edited in the Details panel.
    if let Some(light) = entity.get::<Ps2PointLight>() {
        // The flicker animates `intensity`; store the steady value.
        let intensity = flicker.map_or(light.intensity, |f| f.base_intensity);
        kind = light_to_kind(light, intensity);
    }
    if let Some(source) = entity.get::<SoundSource>() {
        kind = ObjectKind::Sound(source.clone());
    }
    // Same for orbiting objects: the position is animated.
    if let Some(o) = orbit {
        transform.translation = o.center.to_array();
    }

    Some(LevelObjectData {
        name: entity
            .get::<Name>()
            .map_or_else(|| "Object".into(), |n| n.as_str().to_owned()),
        folder: entity.get::<Folder>().map(|f| f.0.clone()).unwrap_or_default(),
        transform,
        kind,
        static_geometry: entity.contains::<StaticGeometry>(),
        blob_shadow: entity.get::<BlobShadow>().map(|b| BlobShadowData {
            radius: b.radius,
            opacity: b.opacity,
            max_distance: b.max_distance,
        }),
        orbit: orbit.map(|o| OrbitData {
            center: o.center.to_array(),
            radius: o.radius,
            speed: o.speed,
        }),
        flicker: flicker.is_some(),
        physics: entity.get::<PhysicsProp>().copied(),
        footsteps: entity.get::<Footsteps>().map(|f| f.0.clone()).unwrap_or_default(),
        actor: entity.get::<ActorData>().cloned(),
        hidden_in_editor: entity.contains::<HiddenInEditor>(),
        locked: entity.contains::<Locked>(),
    })
}

/// Puts an existing object back to `data` without respawning it, so baked
/// lighting and loaded models survive. Returns false (and does nothing) if
/// the object has to be rebuilt instead.
pub fn apply_object(world: &mut World, id: Entity, data: &LevelObjectData) -> bool {
    let Some(current) = world.get_entity(id).ok().and_then(object_data) else {
        return false;
    };
    let both_lights =
        light_from_kind(&current.kind).is_some() && light_from_kind(&data.kind).is_some();
    let both_sounds =
        matches!((&current.kind, &data.kind), (ObjectKind::Sound(_), ObjectKind::Sound(_)));
    if !(both_lights || both_sounds || current.kind == data.kind)
        || current.orbit != data.orbit
        || current.flicker != data.flicker
    {
        return false;
    }

    if current.static_geometry && !data.static_geometry {
        clear_static(world, id);
    }

    let mut entity = world.entity_mut(id);
    entity.insert((Name::new(data.name.clone()), Transform::from(&data.transform)));
    if data.static_geometry && !current.static_geometry {
        entity.insert(StaticGeometry);
    }
    if data.blob_shadow != current.blob_shadow {
        match data.blob_shadow {
            Some(b) => entity.insert(BlobShadow::from(b)),
            None => entity.remove::<BlobShadow>(),
        };
    }
    match data.physics {
        Some(prop) => entity.insert(prop),
        None => entity.remove::<PhysicsProp>(),
    };
    match &data.actor {
        Some(actor) => entity.insert(actor.clone()),
        None => entity.remove::<ActorData>(),
    };
    if let Some(light) = light_from_kind(&data.kind) {
        entity.insert(light);
    }
    if let ObjectKind::Sound(source) = &data.kind {
        entity.insert(source.clone());
    }
    if data.folder.is_empty() {
        entity.remove::<Folder>();
    } else {
        entity.insert(Folder(data.folder.clone()));
    }
    if data.footsteps.is_empty() {
        entity.remove::<Footsteps>();
    } else {
        entity.insert(Footsteps(data.footsteps.clone()));
    }
    if data.hidden_in_editor {
        entity.insert(HiddenInEditor);
    } else {
        entity.remove::<HiddenInEditor>();
    }
    if data.locked {
        entity.insert(Locked);
    } else {
        entity.remove::<Locked>();
    }
    true
}

/// Snapshot of the current world as a [`Level`].
pub fn collect_level(world: &mut World, name: &str) -> Level {
    let environment = EnvironmentData::from(world.resource::<Ps2Environment>());
    let mut ids: Vec<(Option<ListOrder>, Entity)> = world
        .query_filtered::<(Option<&ListOrder>, Entity), (With<LevelObject>, Without<ChildOf>)>()
        .iter(world)
        .map(|(order, id)| (order.copied(), id))
        .collect();
    ids.sort();
    Level {
        name: name.into(),
        environment,
        folders: world.get_resource::<LevelFolders>().cloned().unwrap_or_default().0,
        objects: ids
            .into_iter()
            .filter_map(|(_, id)| object_data(world.entity(id)))
            .collect(),
    }
}

fn level_name_from_path(path: &Path) -> String {
    let file = path.file_name().and_then(|f| f.to_str()).unwrap_or("Level");
    file.strip_suffix(&format!(".{LEVEL_EXTENSION}"))
        .unwrap_or(file)
        .to_owned()
}

fn handle_level_commands(world: &mut World) {
    let commands: Vec<LevelCommand> = world
        .resource_mut::<Events<LevelCommand>>()
        .drain()
        .collect();

    for command in commands {
        match command {
            LevelCommand::Save(path) => {
                let name = level_name_from_path(&path);
                let level = collect_level(world, &name);
                let count = level.objects.len();
                let result = level.save(&path);
                let mut current = world.resource_mut::<CurrentLevel>();
                current.message = Some(match result {
                    Ok(()) => {
                        current.name = name;
                        current.path = Some(path.clone());
                        current.saves += 1;
                        info!("Saved {count} objects to {}", path.display());
                        format!("Saved {count} objects")
                    }
                    Err(e) => {
                        error!("Save failed: {e}");
                        format!("Save failed: {e}")
                    }
                });
            }
            LevelCommand::Load(path) => match Level::load(&path) {
                Ok(level) => {
                    replace_level(world, &level);
                    let mut current = world.resource_mut::<CurrentLevel>();
                    current.name = level_name_from_path(&path);
                    current.path = Some(path.clone());
                    current.message = Some(format!("Loaded {} objects", level.objects.len()));
                    info!("Loaded {}", path.display());
                }
                Err(e) => {
                    error!("Load failed: {e}");
                    world.resource_mut::<CurrentLevel>().message = Some(format!("Load failed: {e}"));
                }
            },
            LevelCommand::Replace(level) => {
                replace_level(world, &level);
                let mut current = world.resource_mut::<CurrentLevel>();
                current.name = level.name.clone();
                current.path = None;
                current.message = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::demo_level;

    #[test]
    fn demo_level_round_trips_through_ron() {
        let level = demo_level();
        let text = ron::ser::to_string_pretty(&level, Default::default()).unwrap();
        let back: Level = ron::from_str(&text).unwrap();
        assert_eq!(back.objects.len(), level.objects.len());
        for (a, b) in level.objects.iter().zip(&back.objects) {
            assert_eq!(a.name, b.name);
            assert_eq!(a.kind, b.kind);
            assert_eq!(a.static_geometry, b.static_geometry);
            assert_eq!(a.transform.translation, b.transform.translation);
        }
    }

    #[test]
    fn lights_keep_their_settings() {
        // Written before lights had a length and a shadow switch.
        let old = "PointLight(color: (1.0, 1.0, 1.0), intensity: 1.0, range: 5.0, mode: Baked)";
        let mut kind: ObjectKind = ron::from_str(old).unwrap();
        let ObjectKind::PointLight { length, shadows, .. } = &mut kind else {
            panic!("{kind:?}");
        };
        assert_eq!((*length, *shadows), (0.0, true));
        (*length, *shadows) = (2.0, false);

        let spot = "SpotLight(color: (0.0, 0.0, 1.0), intensity: 2.0, range: 5.0, angle: 30.0, mode: Dynamic)";
        for kind in [kind, ron::from_str(spot).unwrap()] {
            let mut world = World::new();
            let id = world.spawn(light_from_kind(&kind).unwrap()).id();
            let light = world.get::<Ps2PointLight>(id).unwrap();
            assert_eq!(light_to_kind(light, light.intensity), kind);
        }
    }
}
