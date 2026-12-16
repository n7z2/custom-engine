//! Collision volumes: a box, sphere or capsule on an object that blocks nothing
//! and notices what comes in and goes out (Unreal's Box, Sphere and Capsule
//! Collision components set to overlap; Unity's trigger colliders).
//!
//! A volume is set in Details or from code (`physics.set_volume`) and saved with
//! the object. While playing, the engine works out every frame what is in each
//! one and tells the object's class (`on_overlap_begin` / `on_overlap_end`, in
//! `actor::overlaps`); game code asks with `physics.overlapping`. Volumes are
//! drawn as lines in the editor and in the Collision view mode. Guide:
//! `docs/manual/ActorContext.md`, "physics".

use avian3d::prelude::Collider;
use bevy::{prelude::*, render::view::RenderLayers, transform::TransformSystem};
use serde::{Deserialize, Serialize};

use crate::render::{draw_mode::DrawMode, EDITOR_LAYER};

pub struct VolumePlugin;

impl Plugin for VolumePlugin {
    fn build(&self, app: &mut App) {
        app.init_gizmo_group::<VolumeLines>();
        let mut store = app.world_mut().resource_mut::<GizmoConfigStore>();
        let (config, _) = store.config_mut::<VolumeLines>();
        // Only the main view, not security cameras.
        config.render_layers = RenderLayers::layer(EDITOR_LAYER);
        config.depth_bias = -0.5;
        app.add_systems(PostUpdate, draw_in_collision_mode.after(TransformSystem::TransformPropagate));
    }
}

/// The shape of a [`CollisionVolume`], in metres, before the object's scale.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Reflect)]
pub enum VolumeShape {
    /// From the middle to a side along each axis: half the size (Unreal: Box Extent).
    Box { half_size: [f32; 3] },
    Sphere { radius: f32 },
    /// Standing up along Y; `half_height` from the middle to the top, the
    /// rounded end included (Unreal: Capsule Half Height and Radius).
    Capsule { radius: f32, half_height: f32 },
}

impl Default for VolumeShape {
    fn default() -> Self {
        // Unreal's Box Collision: 32 units (0.32 m) each way; a room-sized one is
        // more use here.
        VolumeShape::Box { half_size: [1.0; 3] }
    }
}

impl VolumeShape {
    /// The names Details shows, as Unreal's components.
    pub fn name(&self) -> &'static str {
        match self {
            VolumeShape::Box { .. } => "Box",
            VolumeShape::Sphere { .. } => "Sphere",
            VolumeShape::Capsule { .. } => "Capsule",
        }
    }
}

/// A space on an object that blocks nothing and notices what is in it; one per
/// object. Turns and sizes with the object. What counts: what its
/// `triggered_by` filter lets in (characters, physics objects, other movable
/// objects), never the object itself or Static ones (the level's walls and
/// floors don't generate overlaps, as Unreal's static meshes), and only those
/// with `only_tag` if it's set. Generate overlap events per object, and object
/// kinds of a game's own, come with the roadmap's collision presets item.
/// Unreal: `UBoxComponent`, `USphereComponent`, `UCapsuleComponent` with
/// Generate Overlap Events.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize, Reflect)]
#[serde(from = "SavedVolume")]
pub struct CollisionVolume {
    pub shape: VolumeShape,
    /// Where its middle is, from the object's position in its own directions
    /// (Unreal: the component's relative location).
    pub offset: [f32; 3],
    /// What sets it off: the name of a [`TriggerFilter`], built in
    /// ([`TriggerFilter::ANYTHING`], [`TriggerFilter::ONLY_CHARACTERS`]) or one
    /// of the project's (Project Settings > Collision). Empty, or a name there's
    /// no filter for, counts as Anything (the second said in the log). Unreal:
    /// the component's collision preset, `SetCollisionProfileName`.
    pub triggered_by: String,
    /// Only objects with this tag (or one under it: `Item` counts `Item.Key`)
    /// count; empty for any. Unreal has none (filter in the event).
    pub only_tag: String,
}

impl Default for CollisionVolume {
    fn default() -> Self {
        Self {
            shape: VolumeShape::default(),
            offset: [0.0; 3],
            triggered_by: TriggerFilter::ANYTHING.to_owned(),
            only_tag: String::new(),
        }
    }
}

/// A [`CollisionVolume`] as levels save it, also as they did before Triggered
/// By named a filter (`only_pawns: true` is Only Characters).
#[derive(Default, Deserialize)]
#[serde(default)]
struct SavedVolume {
    shape: VolumeShape,
    offset: [f32; 3],
    triggered_by: String,
    /// Before: true for Only Characters (when there's no `triggered_by`).
    only_pawns: bool,
    only_tag: String,
}

impl From<SavedVolume> for CollisionVolume {
    fn from(saved: SavedVolume) -> Self {
        let old = if saved.only_pawns { TriggerFilter::ONLY_CHARACTERS } else { TriggerFilter::ANYTHING };
        let triggered_by = if saved.triggered_by.is_empty() { old.to_owned() } else { saved.triggered_by };
        Self { shape: saved.shape, offset: saved.offset, triggered_by, only_tag: saved.only_tag }
    }
}

/// What kind of object something in a volume is, for a [`TriggerFilter`]: the
/// kinds the engine tells apart. Static objects (the level's walls and floors)
/// never count. Unreal: the object channels `Pawn`, `PhysicsBody` and
/// `WorldDynamic` (`WorldStatic` doesn't generate overlaps).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollisionKind {
    /// The player and other characters.
    Character,
    /// An object with Simulate Physics on (`PhysicsProp`).
    PhysicsObject,
    /// Any other object that isn't Static: a door, a lift, a prop moved by code.
    Movable,
}

impl CollisionKind {
    /// Every kind, in the order Project Settings lists them.
    pub const ALL: [Self; 3] = [Self::Character, Self::PhysicsObject, Self::Movable];
}

/// What a [`CollisionVolume`]'s Triggered By can name: which kinds of object set
/// it off (each counts or is ignored). Anything and Only Characters are built
/// in ([`TriggerFilter::built_in`]); a game adds its own in Project Settings >
/// Collision (`project.ron`'s `collision`). Unreal: a collision preset (profile)
/// with Overlap or Ignore per object channel, `FCollisionResponseTemplate`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TriggerFilter {
    /// What volumes call it by (Unreal: the preset's Name).
    pub name: String,
    /// The player and other characters count (Unreal: Overlap on `Pawn`).
    pub characters: bool,
    /// Objects with Simulate Physics on count (Overlap on `PhysicsBody`).
    pub physics_objects: bool,
    /// Other objects that aren't Static count (Overlap on `WorldDynamic`).
    pub movable_objects: bool,
}

impl Default for TriggerFilter {
    /// Everything counts, as a new filter starts.
    fn default() -> Self {
        Self { name: String::new(), characters: true, physics_objects: true, movable_objects: true }
    }
}

impl TriggerFilter {
    /// Every kind counts: characters, physics objects and other movable
    /// objects. Static ones never make overlaps here (Unreal's static meshes
    /// with Generate Overlap Events off; turning that on per object is
    /// [Object settings](../../../docs/roadmap/OBJECTS.md) 2). Unreal: close
    /// to the preset `OverlapAllDynamic`.
    pub const ANYTHING: &'static str = "Anything";
    /// Only the player and other characters count. Unreal: `OverlapOnlyPawn`.
    pub const ONLY_CHARACTERS: &'static str = "Only Characters";

    /// The filters every game has: Anything and Only Characters.
    pub fn built_in() -> [TriggerFilter; 2] {
        let anything = TriggerFilter { name: Self::ANYTHING.to_owned(), ..default() };
        let characters = TriggerFilter {
            name: Self::ONLY_CHARACTERS.to_owned(),
            characters: true,
            physics_objects: false,
            movable_objects: false,
        };
        [anything, characters]
    }

    /// Whether an object of `kind` sets it off. Unreal: its response to the
    /// object's channel is Overlap.
    pub fn counts(&self, kind: CollisionKind) -> bool {
        match kind {
            CollisionKind::Character => self.characters,
            CollisionKind::PhysicsObject => self.physics_objects,
            CollisionKind::Movable => self.movable_objects,
        }
    }

    /// Whether `kind` counts: a setting of the filter as a switch, for the
    /// editor's rows.
    pub fn counts_mut(&mut self, kind: CollisionKind) -> &mut bool {
        match kind {
            CollisionKind::Character => &mut self.characters,
            CollisionKind::PhysicsObject => &mut self.physics_objects,
            CollisionKind::Movable => &mut self.movable_objects,
        }
    }
}

impl CollisionVolume {
    /// A box, `half_size` from its middle to each side. Unreal: `SetBoxExtent`.
    pub fn cuboid(half_size: Vec3) -> Self {
        Self { shape: VolumeShape::Box { half_size: half_size.abs().to_array() }, ..default() }
    }

    /// Unreal: `SetSphereRadius`.
    pub fn sphere(radius: f32) -> Self {
        Self { shape: VolumeShape::Sphere { radius: radius.abs() }, ..default() }
    }

    /// Standing up; `half_height` from the middle to the top, its rounded end
    /// included. Unreal: `SetCapsuleSize(Radius, HalfHeight)`.
    pub fn capsule(radius: f32, half_height: f32) -> Self {
        Self { shape: VolumeShape::Capsule { radius: radius.abs(), half_height: half_height.abs() }, ..default() }
    }

    /// Its middle this far from the object's position, in the object's own
    /// directions. Unreal: `SetRelativeLocation`.
    pub fn at(mut self, offset: Vec3) -> Self {
        self.offset = offset.to_array();
        self
    }

    /// Where it is in the world on an object placed at `at`.
    pub fn placed(&self, at: &Transform) -> PlacedVolume {
        let scale = at.scale.abs();
        let across = scale.x.min(scale.z);
        let shape = match self.shape {
            VolumeShape::Box { half_size } => VolumeShape::Box { half_size: (Vec3::from(half_size).abs() * scale).to_array() },
            VolumeShape::Sphere { radius } => VolumeShape::Sphere { radius: radius.abs() * scale.min_element() },
            VolumeShape::Capsule { radius, half_height } => {
                VolumeShape::Capsule { radius: radius.abs() * across, half_height: half_height.abs() * scale.y }
            }
        };
        PlacedVolume { center: at.transform_point(Vec3::from(self.offset)), rotation: at.rotation, shape }
    }
}

/// A [`CollisionVolume`] in the world: its middle, how it's turned, and its
/// shape with the object's scale in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedVolume {
    pub center: Vec3,
    pub rotation: Quat,
    pub shape: VolumeShape,
}

impl PlacedVolume {
    /// The same shape for physics queries.
    pub(crate) fn collider(&self) -> Collider {
        let small = 0.001;
        match self.shape {
            VolumeShape::Box { half_size } => {
                let size = (Vec3::from(half_size) * 2.0).max(Vec3::splat(small));
                Collider::cuboid(size.x, size.y, size.z)
            }
            VolumeShape::Sphere { radius } => Collider::sphere(radius.max(small)),
            VolumeShape::Capsule { radius, half_height } => {
                let radius = radius.max(small);
                Collider::capsule(radius, (2.0 * (half_height - radius)).max(small))
            }
        }
    }

    /// Draws its edges.
    pub fn draw<G: GizmoConfigGroup>(&self, gizmos: &mut Gizmos<G>, color: Color) {
        let place = Isometry3d::new(self.center, self.rotation);
        match self.shape {
            VolumeShape::Box { half_size } => {
                let size = (Vec3::from(half_size) * 2.0).max(Vec3::splat(0.001));
                let box_ = Transform::from_translation(self.center).with_rotation(self.rotation).with_scale(size);
                gizmos.cuboid(box_, color);
            }
            VolumeShape::Sphere { radius } => {
                gizmos.sphere(place, radius, color);
            }
            VolumeShape::Capsule { radius, half_height } => {
                let length = (2.0 * (half_height - radius)).max(0.0);
                gizmos.primitive_3d(&Capsule3d::new(radius, length), place, color);
            }
        }
    }
}

/// The colour volumes are drawn in: Unreal's shape components' pink.
pub const VOLUME_COLOR: Color = Color::srgb(0.87, 0.58, 0.62);

/// Lines of volumes in the Collision view mode.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct VolumeLines;

/// In the Collision view mode, every volume, also while playing.
fn draw_in_collision_mode(
    mode: Res<DrawMode>,
    mut gizmos: Gizmos<VolumeLines>,
    volumes: Query<(&CollisionVolume, &GlobalTransform)>,
) {
    if *mode != DrawMode::Collision {
        return;
    }
    for (volume, global) in &volumes {
        volume.placed(&global.compute_transform()).draw(&mut gizmos, VOLUME_COLOR);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volumes_turn_and_size_with_their_object() {
        let at = Transform::from_xyz(1.0, 2.0, 3.0)
            .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2))
            .with_scale(Vec3::new(2.0, 3.0, -4.0));
        let boxed = CollisionVolume::cuboid(Vec3::new(0.5, 1.0, -1.5)).at(Vec3::X).placed(&at);
        assert!(boxed.center.abs_diff_eq(Vec3::new(1.0, 2.0, 1.0), 1e-5), "{boxed:?}");
        assert_eq!(boxed.shape, VolumeShape::Box { half_size: [1.0, 3.0, 6.0] });
        assert_eq!(CollisionVolume::sphere(1.0).placed(&at).shape, VolumeShape::Sphere { radius: 2.0 });
        let capsule = CollisionVolume::capsule(0.5, 1.0).placed(&at).shape;
        assert_eq!(capsule, VolumeShape::Capsule { radius: 1.0, half_height: 3.0 });

        let tagged = CollisionVolume {
            triggered_by: TriggerFilter::ONLY_CHARACTERS.into(),
            only_tag: "Player".into(),
            ..CollisionVolume::sphere(1.0)
        };
        let text = ron::to_string(&tagged).unwrap();
        assert_eq!(ron::from_str::<CollisionVolume>(&text).unwrap(), tagged);
        assert_eq!(ron::from_str::<CollisionVolume>("()").unwrap(), CollisionVolume::default());
        assert_eq!(CollisionVolume::default().triggered_by, "Anything");
    }

    #[test]
    fn volumes_saved_before_trigger_filters_still_load() {
        let old = ron::from_str::<CollisionVolume>("(only_pawns: true, only_tag: \"Player\")").unwrap();
        assert_eq!((old.triggered_by.as_str(), old.only_tag.as_str()), ("Only Characters", "Player"));
        let old = ron::from_str::<CollisionVolume>("(only_pawns: false)").unwrap();
        assert_eq!(old.triggered_by, "Anything");
        let new = ron::from_str::<CollisionVolume>("(triggered_by: \"Pushable\", only_pawns: true)").unwrap();
        assert_eq!(new.triggered_by, "Pushable", "the filter's name comes first");
        assert!(!ron::to_string(&new).unwrap().contains("only_pawns"), "saved by the filter's name only");
    }

    #[test]
    fn built_in_filters_are_anything_and_only_characters() {
        let [anything, characters] = TriggerFilter::built_in();
        assert_eq!((anything.name.as_str(), characters.name.as_str()), ("Anything", "Only Characters"));
        assert!(CollisionKind::ALL.into_iter().all(|kind| anything.counts(kind)));
        assert!(characters.counts(CollisionKind::Character));
        assert!(!characters.counts(CollisionKind::PhysicsObject) && !characters.counts(CollisionKind::Movable));
        let mut props = TriggerFilter { name: "Props".into(), ..default() };
        *props.counts_mut(CollisionKind::Movable) = false;
        assert!(props.counts(CollisionKind::PhysicsObject) && !props.counts(CollisionKind::Movable));
        assert_eq!(ron::from_str::<TriggerFilter>("(name: \"New\")").unwrap().name, "New");
        assert!(ron::from_str::<TriggerFilter>("()").unwrap().counts(CollisionKind::Character), "a missing line counts");
    }
}
