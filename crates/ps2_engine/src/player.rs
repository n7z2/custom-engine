//! First / third person controller (press V in play mode to toggle).
//!
//! A kinematic capsule moved with shape casts against the level's colliders
//! (see [`crate::physics`]): slides along walls, walks slopes up to
//! `max_slope_degrees`, climbs steps up to `step_height`, falls and jumps.
//! Dimensions and speeds are on [`PlayerController`].

use std::{cell::RefCell, collections::HashSet};

use avian3d::prelude::{
    Collider, ComputedCenterOfMass, ComputedMass, ExternalImpulse, LinearVelocity, RigidBody,
    ShapeCastConfig, SpatialQuery, SpatialQueryFilter,
};
use bevy::{
    input::mouse::AccumulatedMouseMotion,
    picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings},
    prelude::*,
    window::{CursorGrabMode, CursorMoved, PrimaryWindow},
};

use crate::{
    physics::{CollisionReady, PropBody, FALL_LIMIT},
    shadows::BlobShadowDecal,
    EngineMode,
};

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<PlayerController>()
            .init_resource::<LookDelta>()
            .add_systems(PreUpdate, update_look_delta)
            .add_systems(OnEnter(EngineMode::Playing), grab_cursor)
            .add_systems(OnExit(EngineMode::Playing), (release_cursor, end_motion))
            .add_systems(
                Update,
                (begin_motion, player_look, player_move, move_player_body, player_camera)
                    .chain()
                    .run_if(in_state(EngineMode::Playing)),
            );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Reflect)]
pub enum ViewMode {
    FirstPerson,
    #[default]
    ThirdPerson,
}

#[derive(Component, Clone, Debug, Reflect)]
#[require(Transform, Visibility)]
pub struct PlayerController {
    pub walk_speed: f32,
    pub run_speed: f32,
    pub view: ViewMode,
    pub yaw: f32,
    pub pitch: f32,
    /// Third person boom length.
    pub distance: f32,
    pub eye_height: f32,
    pub mouse_sensitivity: f32,
    pub turn_speed: f32,
    /// Capsule size in metres.
    pub radius: f32,
    pub height: f32,
    /// Tallest ledge walked up without jumping.
    pub step_height: f32,
    pub max_slope_degrees: f32,
    pub jump_height: f32,
    pub gravity: f32,
    /// How hard the player pushes physics props, in newtons.
    pub push_force: f32,
}

impl Default for PlayerController {
    fn default() -> Self {
        Self {
            walk_speed: 4.0,
            run_speed: 8.0,
            view: ViewMode::ThirdPerson,
            yaw: 0.0,
            pitch: -0.25,
            distance: 4.5,
            eye_height: 1.6,
            mouse_sensitivity: 0.0025,
            turn_speed: 12.0,
            radius: 0.4,
            height: 1.8,
            step_height: 0.35,
            max_slope_degrees: 46.0,
            jump_height: 1.2,
            // Stronger than real gravity: floaty jumps feel bad.
            gravity: 20.0,
            push_force: 600.0,
        }
    }
}

impl PlayerController {
    /// Collision shape. Thinner by [`SKIN`], so the visible body touches
    /// surfaces exactly.
    fn capsule(&self) -> Collider {
        Collider::capsule(self.radius - SKIN, (self.height - 2.0 * self.radius).max(0.01))
    }

    /// Middle of the capsule, from the feet.
    fn center(&self) -> Vec3 {
        Vec3::Y * self.height * 0.5
    }
}

/// Mouse look delta for this frame, made safe for WSL/X11.
///
/// Some X11 setups (notably WSLg/XWayland) report raw mouse motion as huge
/// absolute values, which snaps cameras to straight up/down. Real per-frame
/// movement is rarely over ~150 px, so anything bigger is treated as bogus.
pub fn sanitize_mouse_delta(delta: Vec2) -> Vec2 {
    const MAX: f32 = 150.0;
    if !delta.is_finite() || delta.length() > MAX * 4.0 {
        Vec2::ZERO
    } else {
        delta.clamp_length_max(MAX)
    }
}

/// This frame's mouse-look delta in pixels, from raw motion when the
/// platform provides it, otherwise from cursor movement (WSLg/Wayland
/// sends no raw motion). Read this instead of `AccumulatedMouseMotion`.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct LookDelta(pub Vec2);

fn update_look_delta(
    raw: Res<AccumulatedMouseMotion>,
    mut cursor: EventReader<CursorMoved>,
    mut look: ResMut<LookDelta>,
) {
    let from_cursor: Vec2 = cursor.read().filter_map(|e| e.delta).sum();
    let delta = if raw.delta != Vec2::ZERO { raw.delta } else { from_cursor };
    look.0 = sanitize_mouse_delta(delta);
}

/// The camera the player controller drives while playing.
#[derive(Component, Default, Clone, Copy)]
pub struct PlayerCamera;

fn set_cursor(windows: &mut Query<&mut Window, With<PrimaryWindow>>, grab: bool) {
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    window.cursor_options.grab_mode = match (grab, cfg!(target_os = "linux")) {
        (false, _) => CursorGrabMode::None,
        // X11 can't lock the cursor; confine it instead.
        (true, true) => CursorGrabMode::Confined,
        (true, false) => CursorGrabMode::Locked,
    };
    window.cursor_options.visible = !grab;
}

fn grab_cursor(mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    set_cursor(&mut windows, true);
}

fn release_cursor(mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    set_cursor(&mut windows, false);
}

fn player_look(
    look: Res<LookDelta>,
    keys: Res<ButtonInput<KeyCode>>,
    mut players: Query<&mut PlayerController>,
) {
    let delta = look.0;
    for mut p in &mut players {
        let sens = p.mouse_sensitivity;
        p.yaw -= delta.x * sens;
        p.pitch = (p.pitch - delta.y * sens).clamp(-1.45, 1.45);
        if keys.just_pressed(KeyCode::KeyV) {
            p.view = match p.view {
                ViewMode::FirstPerson => ViewMode::ThirdPerson,
                ViewMode::ThirdPerson => ViewMode::FirstPerson,
            };
        }
    }
}

/// Per-play state of the player. Added when play starts; on Stop the player
/// goes back to `start`.
#[derive(Component, Clone, Debug)]
pub struct PlayerMotion {
    pub start: Transform,
    pub velocity: Vec3,
    pub grounded: bool,
    /// False until the starting spot was checked for overlaps.
    placed: bool,
    body: Entity,
}

/// What physics props bump into: a capsule that follows the player. Separate
/// from the player, like the level's colliders.
#[derive(Component)]
struct PlayerBody {
    player: Entity,
}

fn begin_motion(
    mut commands: Commands,
    players: Query<(Entity, &Transform, &PlayerController), Without<PlayerMotion>>,
) {
    for (entity, transform, p) in &players {
        let body = commands
            .spawn((
                PlayerBody { player: entity },
                RigidBody::Kinematic,
                p.capsule(),
                Transform::from_translation(transform.translation + p.center()),
            ))
            .id();
        commands.entity(entity).insert(PlayerMotion {
            start: *transform,
            velocity: Vec3::ZERO,
            grounded: false,
            placed: false,
            body,
        });
    }
}

fn end_motion(
    mut commands: Commands,
    mut players: Query<(Entity, &mut Transform, &PlayerMotion)>,
    bodies: Query<Entity, With<PlayerBody>>,
) {
    for body in &bodies {
        commands.entity(body).despawn();
    }
    for (entity, mut transform, motion) in &mut players {
        *transform = motion.start;
        commands.entity(entity).remove::<PlayerMotion>();
    }
}

/// Moves the capsule props collide with to where the player is now.
fn move_player_body(
    mut commands: Commands,
    mut bodies: Query<(Entity, &PlayerBody, &mut Transform)>,
    players: Query<(&Transform, &PlayerController), Without<PlayerBody>>,
) {
    for (entity, body, mut transform) in &mut bodies {
        match players.get(body.player) {
            Ok((player, p)) => transform.translation = player.translation + p.center(),
            Err(_) => commands.entity(entity).despawn(),
        }
    }
}

type PropQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Transform,
        &'static LinearVelocity,
        &'static ComputedMass,
        &'static ComputedCenterOfMass,
        &'static mut ExternalImpulse,
    ),
    (With<PropBody>, Without<PlayerController>),
>;

/// Pushes the props the player walked into, up to the player's speed.
fn push_props(props: &mut PropQuery, touched: &[Hit], velocity: Vec3, force: f32, dt: f32) {
    let mut done = Vec::new();
    for hit in touched {
        let Ok((transform, prop_velocity, mass, center, mut impulse)) = props.get_mut(hit.entity)
        else {
            continue;
        };
        // Not what the player stands on; and each prop once.
        if hit.normal.y > 0.7 || done.contains(&hit.entity) {
            continue;
        }
        done.push(hit.entity);
        let into = -Vec3::new(hit.normal.x, 0.0, hit.normal.z).normalize_or_zero();
        // Several frames can pass before physics uses the impulse.
        let pending = impulse.impulse().dot(into);
        let missing = (velocity.dot(into) - prop_velocity.dot(into)) * mass.value() - pending;
        let push = missing.min(force * dt);
        if push > 0.0 {
            // Level with the centre, so tall things slide rather than topple.
            let center_of_mass = transform.transform_point(center.0);
            let point = hit.point.with_y(center_of_mass.y);
            impulse.apply_impulse_at_point(into * push, point, center_of_mass);
        }
    }
}

fn player_move(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    ready: Res<CollisionReady>,
    query: SpatialQuery,
    mut players: Query<(&mut Transform, &PlayerController, &mut PlayerMotion)>,
    mut props: PropQuery,
) {
    if !ready.is_ready() {
        return;
    }
    // At low frame rates, move in several small steps instead of a huge one.
    let frame = time.delta_secs();
    let steps = (frame / MAX_STEP).ceil().max(1.0);
    let dt = frame / steps;
    for (mut transform, p, mut motion) in &mut players {
        let yaw_rot = Quat::from_rotation_y(p.yaw);
        let forward = yaw_rot * Vec3::NEG_Z;
        let right = yaw_rot * Vec3::X;
        let mut input = Vec3::ZERO;
        if keys.pressed(KeyCode::KeyW) {
            input += forward;
        }
        if keys.pressed(KeyCode::KeyS) {
            input -= forward;
        }
        if keys.pressed(KeyCode::KeyD) {
            input += right;
        }
        if keys.pressed(KeyCode::KeyA) {
            input -= right;
        }
        let speed = if keys.pressed(KeyCode::ShiftLeft) {
            p.run_speed
        } else {
            p.walk_speed
        };
        let dir = input.normalize_or_zero();

        motion.velocity.x = dir.x * speed;
        motion.velocity.z = dir.z * speed;
        if motion.grounded && keys.just_pressed(KeyCode::Space) {
            motion.velocity.y = (2.0 * p.gravity * p.jump_height).sqrt();
            motion.grounded = false;
        }

        let body = CapsuleMover::new(&query, p, motion.body);
        if !motion.placed {
            transform.translation = body.unstick(transform.translation);
            motion.placed = true;
        }
        let walking = Vec3::new(motion.velocity.x, 0.0, motion.velocity.z);
        for _ in 0..steps as u32 {
            transform.translation = body.step(transform.translation, &mut motion, dt);
            push_props(&mut props, &body.touched.take(), walking, p.push_force, dt);
        }

        // Fell out of the level.
        if transform.translation.y < motion.start.translation.y - FALL_LIMIT {
            transform.translation = motion.start.translation;
            motion.velocity = Vec3::ZERO;
            motion.placed = false;
        }

        match p.view {
            ViewMode::FirstPerson => transform.rotation = yaw_rot,
            ViewMode::ThirdPerson if dir != Vec3::ZERO => {
                // Face the direction of travel.
                let target = Transform::IDENTITY.looking_to(dir, Vec3::Y).rotation;
                let s = (p.turn_speed * frame).min(1.0);
                transform.rotation = transform.rotation.slerp(target, s);
            }
            _ => {}
        }
    }
}

/// Gap kept between the collision capsule and the world, so casts never start
/// inside it.
const SKIN: f32 = 0.015;

/// Longest time, in seconds, the player moves in one go.
const MAX_STEP: f32 = 0.05;

struct Hit {
    entity: Entity,
    /// How far to move to rest just clear of the surface. Slightly negative
    /// when already too close.
    distance: f32,
    point: Vec3,
    normal: Vec3,
}

/// Collide-and-slide for an upright capsule. Positions are the feet.
struct CapsuleMover<'a, 'w, 's> {
    query: &'a SpatialQuery<'w, 's>,
    shape: Collider,
    center: Vec3,
    step_height: f32,
    gravity: f32,
    min_ground_y: f32,
    filter: SpatialQueryFilter,
    /// What got in the way, for pushing.
    touched: RefCell<Vec<Hit>>,
}

impl<'a, 'w, 's> CapsuleMover<'a, 'w, 's> {
    fn new(query: &'a SpatialQuery<'w, 's>, p: &PlayerController, own_body: Entity) -> Self {
        Self {
            query,
            shape: p.capsule(),
            center: p.center(),
            filter: SpatialQueryFilter::from_excluded_entities([own_body]),
            touched: default(),
            step_height: p.step_height,
            gravity: p.gravity,
            min_ground_y: p.max_slope_degrees.to_radians().cos(),
        }
    }

    fn cast(&self, feet: Vec3, motion: Vec3) -> Option<Hit> {
        let (dir, length) = Dir3::new_and_length(motion).ok()?;
        let config = ShapeCastConfig {
            max_distance: length + SKIN * 4.0,
            ignore_origin_penetration: true,
            ..ShapeCastConfig::DEFAULT
        };
        let hit = self.query.cast_shape(
            &self.shape,
            feet + self.center,
            Quat::IDENTITY,
            dir,
            &config,
            &self.filter,
        )?;
        // Triangles are two-sided: make the normal face the capsule.
        let normal = hit.normal1.try_normalize()?;
        let normal = if normal.dot(*dir) > 0.0 { -normal } else { normal };
        // Stop early enough to keep the gap. (`ShapeCastConfig::target_distance`
        // should do this, but avian 0.3's `cast_shape` ignores it.)
        let towards = -normal.dot(*dir);
        if towards < 1e-4 {
            return None;
        }
        let distance = (hit.distance - SKIN / towards).max(-SKIN);
        (distance < length).then_some(Hit {
            entity: hit.entity,
            distance,
            point: hit.point1,
            normal,
        })
    }

    /// If the player was placed partly inside something (usually the floor),
    /// the nearest free spot above.
    fn unstick(&self, feet: Vec3) -> Vec3 {
        (0..=40)
            .map(|i| feet + Vec3::Y * 0.05 * i as f32)
            .find(|feet| {
                self.query
                    .shape_intersections(
                        &self.shape,
                        *feet + self.center,
                        Quat::IDENTITY,
                        &self.filter,
                    )
                    .is_empty()
            })
            .unwrap_or(feet)
    }

    /// Moves up to `motion`, stopping at the first hit.
    fn sweep(&self, feet: Vec3, motion: Vec3) -> (Vec3, Option<Hit>) {
        match self.cast(feet, motion) {
            Some(hit) => (feet + motion.normalize() * hit.distance.max(0.0), Some(hit)),
            None => (feet + motion, None),
        }
    }

    /// Can we stand on this? On the edge of a step the capsule reports a
    /// tilted normal, so ask the surface just behind the edge instead.
    fn walkable(&self, hit: &Hit) -> bool {
        if hit.normal.y >= self.min_ground_y {
            return true;
        }
        if hit.normal.y <= 0.01 {
            return false;
        }
        let inwards = -Vec3::new(hit.normal.x, 0.0, hit.normal.z).normalize_or_zero();
        let origin = hit.point + inwards * 0.02 + Vec3::Y * 0.1;
        self.query
            .cast_ray(origin, Dir3::NEG_Y, 0.15, true, &self.filter)
            .is_some_and(|ray| ray.normal.y.abs() >= self.min_ground_y)
    }

    /// Moves along surfaces. On the ground, anything too steep to walk on is
    /// treated as a vertical wall so it can't be climbed.
    fn slide(&self, mut feet: Vec3, motion: Vec3, velocity: &mut Vec3, grounded: bool) -> Vec3 {
        let mut left = motion;
        let mut previous: Option<Vec3> = None;
        for _ in 0..4 {
            if left.length_squared() < 1e-10 {
                break;
            }
            let (to, hit) = self.sweep(feet, left);
            let Some(hit) = hit else {
                return to;
            };
            left -= to - feet;
            feet = to;

            let mut normal = hit.normal;
            if grounded && normal.y < self.min_ground_y {
                normal = Vec3::new(normal.x, 0.0, normal.z).try_normalize().unwrap_or(normal);
            }
            left = left.reject_from_normalized(normal);
            // Between two different surfaces: only move along the crease.
            if let Some(crease) = previous
                .filter(|previous| left.dot(*previous) < 0.0)
                .and_then(|previous| previous.cross(normal).try_normalize())
            {
                left = left.project_onto_normalized(crease);
            }
            previous = Some(normal);
            self.touched.borrow_mut().push(hit);
            // Back off a hair, or moving along the surface hits it again.
            feet += normal * SKIN * 0.1;
            if velocity.y > 0.0 && normal.y < -0.1 {
                velocity.y = 0.0; // bumped the ceiling
            }
        }
        feet
    }

    fn step(&self, feet: Vec3, motion: &mut PlayerMotion, dt: f32) -> Vec3 {
        if !motion.grounded {
            motion.velocity.y -= self.gravity * dt;
            let wanted = motion.velocity * dt;
            let mut feet = self.slide(feet, wanted, &mut motion.velocity, false);
            if motion.velocity.y <= 0.0 {
                if let Some(hit) = self.cast(feet, Vec3::NEG_Y * SKIN * 2.0) {
                    if self.walkable(&hit) {
                        feet.y -= hit.distance;
                        motion.velocity.y = 0.0;
                        motion.grounded = true;
                    }
                }
            }
            return feet;
        }

        motion.velocity.y = 0.0;
        let wanted = motion.velocity * dt;
        let mut to = self.slide(feet, wanted, &mut motion.velocity, true);

        // Blocked: try the same move from one step higher.
        let progress = |to: Vec3| (to - feet).dot(wanted.normalize_or_zero());
        if progress(to) < wanted.length() * 0.95 {
            let (raised, _) = self.sweep(feet, Vec3::Y * self.step_height);
            let over = self.slide(raised, wanted, &mut motion.velocity, true);
            let drop = Vec3::NEG_Y * (raised.y - feet.y + SKIN);
            let (landed, hit) = self.sweep(over, drop);
            // The round base touches an edge before the feet reach it, so check
            // the edge's height, not just how far the feet went up.
            let low_enough = |h: &Hit| h.point.y <= feet.y + self.step_height;
            if progress(landed) > progress(to) + 1e-4
                && hit.is_some_and(|h| low_enough(&h) && self.walkable(&h))
            {
                to = landed;
            }
        }

        // Stay on the ground going down slopes and steps.
        match self.cast(to, Vec3::NEG_Y * self.step_height) {
            Some(hit) if self.walkable(&hit) => to.y -= hit.distance,
            _ => motion.grounded = false,
        }
        to
    }
}

fn player_camera(
    mut ray_cast: MeshRayCast,
    players: Query<(Entity, &Transform, &PlayerController), Without<PlayerCamera>>,
    mut cameras: Query<&mut Transform, With<PlayerCamera>>,
    children: Query<&Children>,
    decals: Query<(), With<BlobShadowDecal>>,
) {
    let Some((player_entity, player, p)) = players.iter().next() else {
        return;
    };
    let pivot = player.translation + Vec3::Y * p.eye_height;
    let look = Quat::from_euler(EulerRot::YXZ, p.yaw, p.pitch, 0.0);

    let camera_transform = match p.view {
        ViewMode::FirstPerson => Transform::from_translation(pivot).with_rotation(look),
        ViewMode::ThirdPerson => {
            // Pull the camera in if level geometry is in the way.
            let back = look * Vec3::Z;
            let mut distance = p.distance;
            let mut excluded: HashSet<Entity> = children.iter_descendants(player_entity).collect();
            excluded.insert(player_entity);
            let filter = |e: Entity| !excluded.contains(&e) && !decals.contains(e);
            let settings = MeshRayCastSettings::default().with_filter(&filter);
            if let Ok(dir) = Dir3::new(back) {
                if let Some((_, hit)) = ray_cast.cast_ray(Ray3d::new(pivot, dir), &settings).first() {
                    distance = distance.min((hit.distance - 0.2).max(0.3));
                }
            }
            Transform::from_translation(pivot + back * distance).looking_at(pivot, Vec3::Y)
        }
    };

    for mut cam in &mut cameras {
        *cam = camera_transform;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::{
        input::{
            keyboard::{Key, KeyboardInput},
            ButtonState, InputPlugin,
        },
        state::app::StatesPlugin,
        time::TimeUpdateStrategy,
    };

    use super::*;
    use crate::{
        level::{spawn_object, LevelObject, LevelObjectData, ObjectKind, Shape},
        physics::{PhysicsPlugin, PhysicsProp, WorldCollider},
        render::Ps2Material,
    };

    /// A 40 m floor, the given boxes (size, transform) and a player at the
    /// origin facing -Z, running the real physics and player plugins.
    fn play(boxes: &[([f32; 3], Transform)]) -> (App, Entity) {
        play_from(0.0, boxes)
    }

    fn play_from(height: f32, boxes: &[([f32; 3], Transform)]) -> (App, Entity) {
        let (mut app, player) = build(60.0, height, boxes);
        run(&mut app, 0.5);
        (app, player)
    }

    fn build(fps: f64, height: f32, boxes: &[([f32; 3], Transform)]) -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            AssetPlugin::default(),
            StatesPlugin,
            InputPlugin,
        ))
        .init_asset::<Mesh>()
        .init_asset::<Image>()
        .init_asset::<Scene>()
        .init_asset::<Ps2Material>()
        .add_event::<CursorMoved>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / fps)))
        .insert_state(EngineMode::Playing)
        .add_plugins((PhysicsPlugin, PlayerPlugin));

        let mut add = |shape, transform| {
            let kind = ObjectKind::Primitive {
                shape,
                color: [1.0; 4],
                texture: None,
                vertex_color_is_lighting: true,
            };
            spawn_object(app.world_mut(), &LevelObjectData::new("Solid", transform, kind));
        };
        add(Shape::Plane { size: [40.0; 2], subdivisions: 9 }, Transform::IDENTITY);
        for (size, transform) in boxes {
            add(Shape::Cuboid { size: *size }, *transform);
        }
        let player = Transform::from_xyz(0.0, height, 0.0);
        let player = LevelObjectData::new("Player", player, ObjectKind::Player);
        let player = spawn_object(app.world_mut(), &player);
        app.finish();
        app.cleanup();
        (app, player)
    }

    fn run(app: &mut App, seconds: f32) {
        for _ in 0..(seconds * 60.0) as u32 {
            app.update();
        }
    }

    fn key(app: &mut App, key_code: KeyCode, state: ButtonState) {
        app.world_mut().send_event(KeyboardInput {
            key_code,
            logical_key: Key::Dead(None),
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
    }

    fn walk(app: &mut App, seconds: f32) {
        key(app, KeyCode::KeyW, ButtonState::Pressed);
        run(app, seconds);
        key(app, KeyCode::KeyW, ButtonState::Released);
    }

    fn feet(app: &App, player: Entity) -> Vec3 {
        app.world().get::<Transform>(player).unwrap().translation
    }

    fn grounded(app: &App, player: Entity) -> bool {
        app.world().get::<PlayerMotion>(player).unwrap().grounded
    }

    #[test]
    fn walks_on_the_floor_at_walk_speed() {
        let (mut app, player) = play(&[]);
        assert!(grounded(&app, player));
        walk(&mut app, 1.0);
        let at = feet(&app, player);
        assert!((at.z + 4.0).abs() < 0.2 && at.y.abs() < 0.05, "{at}");
    }

    #[test]
    fn starting_near_the_floor_ends_up_standing_on_it() {
        for start in [-0.3, -0.1, -0.02, 0.0, 0.005, 0.02, 0.5] {
            let (mut app, player) = play_from(start, &[]);
            run(&mut app, 1.0);
            let at = feet(&app, player);
            assert!(grounded(&app, player) && at.y.abs() < 0.005, "from {start}: {at}");
            walk(&mut app, 0.5);
            let at = feet(&app, player);
            assert!(at.y.abs() < 0.005 && at.z < -1.5, "from {start}: {at}");
        }
    }

    #[test]
    fn never_sinks_into_the_floor_at_any_frame_rate() {
        for fps in [10.0, 20.0, 27.0, 38.0, 60.0, 144.0, 400.0] {
            let (mut app, player) = build(fps, 0.0, &[]);
            // Stop, then press Play like in the editor.
            for mode in [EngineMode::Editing, EngineMode::Playing] {
                app.world_mut().resource_mut::<NextState<EngineMode>>().set(mode);
                if mode == EngineMode::Editing {
                    run(&mut app, 0.1);
                }
            }
            for frame in 0..(fps as u32) {
                app.update();
                let at = feet(&app, player);
                assert!(at.y.abs() < 0.005, "{fps} fps, frame {frame}: {at}");
            }
            assert!(grounded(&app, player), "{fps} fps");
        }
    }

    #[test]
    fn walls_stop_and_deflect() {
        // Front face at z = -2.
        let wall = ([8.0, 3.0, 1.0], Transform::from_xyz(0.0, 1.5, -2.5));
        let (mut app, player) = play(&[wall]);
        walk(&mut app, 2.0);
        let at = feet(&app, player);
        assert!((at.z + 1.6).abs() < 0.05 && at.x.abs() < 0.05, "{at}");

        // Walking into it at 45 degrees slides along it.
        app.world_mut().get_mut::<PlayerController>(player).unwrap().yaw =
            std::f32::consts::FRAC_PI_4;
        walk(&mut app, 0.5);
        let at = feet(&app, player);
        assert!(at.x < -1.0 && (at.z + 1.6).abs() < 0.05, "{at}");
    }

    #[test]
    fn corners_hold_without_jitter() {
        // Two walls meeting in a V straight ahead.
        let wall = |angle: f32| {
            let rotation = Quat::from_rotation_y(angle.to_radians());
            let x = if angle > 0.0 { -2.0 } else { 2.0 };
            ([6.0, 3.0, 0.5], Transform::from_xyz(x, 1.5, -2.5).with_rotation(rotation))
        };
        let (mut app, player) = play(&[wall(45.0), wall(-45.0)]);
        walk(&mut app, 2.0);
        let at = feet(&app, player);
        walk(&mut app, 1.0);
        let later = feet(&app, player);
        assert!(at.z > -4.5 && at.x.abs() < 0.1, "{at}");
        assert!(later.distance(at) < 0.02 && grounded(&app, player), "{at} -> {later}");
    }

    #[test]
    fn climbs_low_steps_but_not_high_ones() {
        let block = |height: f32| ([4.0, height, 4.0], Transform::from_xyz(0.0, height / 2.0, -4.0));
        let (mut app, player) = play(&[block(0.3)]);
        walk(&mut app, 1.0);
        let at = feet(&app, player);
        assert!((at.y - 0.3).abs() < 0.05 && at.z < -3.0, "{at}");
        // ...and back down the far side.
        walk(&mut app, 1.0);
        let at = feet(&app, player);
        assert!(at.y.abs() < 0.05 && at.z < -6.5 && grounded(&app, player), "{at}");

        let (mut app, player) = play(&[block(0.45)]);
        walk(&mut app, 2.0);
        let at = feet(&app, player);
        assert!(at.y < 0.05 && at.z > -1.7, "{at}");
    }

    #[test]
    fn walks_gentle_slopes_but_not_steep_ones() {
        // The ramp's top surface passes through (0, 0, -2) and rises towards -Z.
        let ramp = |degrees: f32| {
            let rotation = Quat::from_rotation_x(degrees.to_radians());
            let center = Vec3::new(0.0, 0.0, -2.0) + rotation * Vec3::new(0.0, -0.5, 0.0);
            ([4.0, 1.0, 16.0], Transform::from_translation(center).with_rotation(rotation))
        };
        let (mut app, player) = play(&[ramp(30.0)]);
        walk(&mut app, 1.5);
        let at = feet(&app, player);
        assert!(at.y > 1.5 && grounded(&app, player), "{at}");
        // Standing still doesn't slide back down.
        run(&mut app, 0.5);
        assert!(feet(&app, player).distance(at) < 0.1);

        let (mut app, player) = play(&[ramp(60.0)]);
        walk(&mut app, 1.5);
        let at = feet(&app, player);
        assert!(at.y < 0.1, "{at}");
    }

    #[test]
    fn jumps_to_jump_height_and_lands() {
        let (mut app, player) = play(&[]);
        key(&mut app, KeyCode::Space, ButtonState::Pressed);
        let mut top = 0.0_f32;
        for _ in 0..60 {
            app.update();
            top = top.max(feet(&app, player).y);
        }
        assert!((top - 1.2).abs() < 0.12, "{top}");
        assert!(grounded(&app, player) && feet(&app, player).y.abs() < 0.05);
    }

    fn add_crate(app: &mut App, size: f32, mass: f32, at: Vec3) -> Entity {
        let kind = ObjectKind::Primitive {
            shape: Shape::Cuboid { size: [1.0; 3] },
            color: [1.0; 4],
            texture: None,
            vertex_color_is_lighting: true,
        };
        // Sized by scale, to cover that too.
        let transform = Transform::from_translation(at).with_scale(Vec3::splat(size));
        let data = LevelObjectData::new("Crate", transform, kind).with_physics(mass);
        spawn_object(app.world_mut(), &data)
    }

    #[test]
    fn pushes_light_crates_but_not_heavy_ones() {
        let (mut app, player) = build(60.0, 0.0, &[]);
        let crate_ = add_crate(&mut app, 0.8, 30.0, Vec3::new(0.0, 0.4, -1.5));
        run(&mut app, 0.5);
        walk(&mut app, 2.0);
        let (at, pushed) = (feet(&app, player), feet(&app, crate_));
        assert!(pushed.z < -4.0 && (pushed.y - 0.4).abs() < 0.03, "crate {pushed}");
        assert!(at.z - pushed.z > 0.75 && at.y.abs() < 0.01, "player {at}, crate {pushed}");
        // Friction stops it.
        run(&mut app, 1.0);
        let rest = feet(&app, crate_);
        run(&mut app, 0.5);
        assert!(feet(&app, crate_).distance(rest) < 0.01);

        let (mut app, player) = build(60.0, 0.0, &[]);
        let crate_ = add_crate(&mut app, 0.8, 500.0, Vec3::new(0.0, 0.4, -1.5));
        run(&mut app, 0.5);
        walk(&mut app, 2.0);
        assert!((feet(&app, crate_).z + 1.5).abs() < 0.02);
        assert!((feet(&app, player).z + 0.7).abs() < 0.05);
    }

    #[test]
    fn crates_fall_stack_and_block_the_way_down() {
        let (mut app, player) = build(60.0, 0.0, &[]);
        let low = add_crate(&mut app, 0.8, 30.0, Vec3::new(5.0, 2.0, 0.0));
        let high = add_crate(&mut app, 0.8, 30.0, Vec3::new(5.1, 3.5, 0.0));
        // This one lands on the player's head.
        let on_head = add_crate(&mut app, 0.8, 30.0, Vec3::new(0.0, 3.5, 0.0));
        run(&mut app, 3.0);
        let (low, high) = (feet(&app, low), feet(&app, high));
        assert!((low.y - 0.4).abs() < 0.03 && (high.y - 1.2).abs() < 0.05, "{low} {high}");
        let (at, fallen) = (feet(&app, player), feet(&app, on_head));
        let beside = fallen.with_y(0.0).distance(at.with_y(0.0)) > 0.7;
        assert!(fallen.y > 2.1 || beside, "player {at}, crate {fallen}");
        assert!(at.length() < 0.01, "{at}");
    }

    #[test]
    fn barrels_stand_until_pushed() {
        for (x, height) in [(3.0, 0.5), (-4.4, 0.5), (6.1, 0.8)] {
            let (mut app, _) = build(60.0, 0.0, &[]);
            let kind = ObjectKind::Primitive {
                shape: Shape::Cylinder { radius: 0.35, height: 1.0 },
                color: [1.0; 4],
                texture: None,
                vertex_color_is_lighting: true,
            };
            let at = Transform::from_xyz(x, height, 3.5);
            let data = LevelObjectData::new("Barrel", at, kind).with_physics(40.0);
            let barrel = spawn_object(app.world_mut(), &data);
            run(&mut app, 4.0);
            let t = *app.world().get::<Transform>(barrel).unwrap();
            assert!(t.up().y > 0.999 && (t.translation.y - 0.5).abs() < 0.02, "{t:?}");
            assert!((t.translation.x - x).abs() < 0.02, "{t:?}");
        }
    }

    /// Swaps the floor for a glTF model that is still loading.
    fn floor_still_loading(app: &mut App) -> Entity {
        let world = app.world_mut();
        // A handle whose scene is never filled in.
        let scene = world.resource::<Assets<Scene>>().reserve_handle();
        let floor = world
            .query_filtered::<Entity, (With<Mesh3d>, With<LevelObject>)>()
            .single(world)
            .unwrap();
        world.despawn(floor);
        let kind = ObjectKind::Model {
            path: "floor.glb".into(),
            animated: false,
            autoplay: None,
        };
        world
            .spawn((Transform::default(), LevelObject(kind), SceneRoot(scene)))
            .id()
    }

    #[test]
    fn waits_for_models_that_are_still_loading() {
        let (mut app, player) = build(60.0, 0.0, &[]);
        let floor = floor_still_loading(&mut app);
        let start = Vec3::new(3.0, 0.4, 0.0);
        let crate_ = add_crate(&mut app, 0.8, 30.0, start);
        run(&mut app, 1.0);
        assert_eq!(feet(&app, player), Vec3::ZERO);
        assert_eq!(feet(&app, crate_), start);

        // The scene arrives.
        let world = app.world_mut();
        let mesh: Mesh = Shape::Plane { size: [40.0; 2], subdivisions: 9 }.mesh();
        let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        world.spawn((Mesh3d(mesh), ChildOf(floor)));
        run(&mut app, 1.0);
        assert!(grounded(&app, player) && feet(&app, player).y.abs() < 0.005);
        assert!(feet(&app, crate_).distance(start) < 0.02);
    }

    #[test]
    fn a_model_that_never_loads_does_not_block_play() {
        let (mut app, player) = build(60.0, 0.5, &[]);
        let kind = ObjectKind::Model {
            path: "does_not_exist.glb".into(),
            animated: false,
            autoplay: None,
        };
        let data = LevelObjectData::new("Missing", Transform::IDENTITY, kind);
        spawn_object(app.world_mut(), &data);
        // Loading happens on other threads, in real time.
        for _ in 0..200 {
            app.update();
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(grounded(&app, player));
    }

    #[test]
    fn flat_objects_with_physics_stay_solid() {
        let (mut app, player) = build(60.0, 0.0, &[]);
        let world = app.world_mut();
        let floor = world
            .query_filtered::<Entity, (With<Mesh3d>, With<LevelObject>)>()
            .single(world)
            .unwrap();
        world.entity_mut(floor).insert(PhysicsProp::default());
        run(&mut app, 1.0);
        assert!(grounded(&app, player) && feet(&app, player).y.abs() < 0.005);
    }

    #[test]
    fn low_frame_rates_do_not_slow_the_player_down() {
        for fps in [5.0, 10.0, 60.0] {
            let (mut app, player) = build(fps, 0.0, &[]);
            for _ in 0..(fps as u32) {
                app.update();
            }
            key(&mut app, KeyCode::KeyW, ButtonState::Pressed);
            for _ in 0..(fps as u32 * 2) {
                app.update();
            }
            let z = feet(&app, player).z;
            assert!((z + 8.0).abs() < 0.1, "{fps} fps: {z}");
        }
    }

    #[test]
    fn stopping_puts_props_back() {
        let (mut app, _) = build(60.0, 0.0, &[]);
        let start = Vec3::new(0.0, 2.0, -1.5);
        let crate_ = add_crate(&mut app, 0.8, 30.0, start);
        run(&mut app, 1.0);
        walk(&mut app, 1.0);
        assert!(feet(&app, crate_).distance(start) > 1.0);
        app.world_mut()
            .resource_mut::<NextState<EngineMode>>()
            .set(EngineMode::Editing);
        run(&mut app, 0.1);
        let back = *app.world().get::<Transform>(crate_).unwrap();
        assert_eq!(back, Transform::from_translation(start).with_scale(Vec3::splat(0.8)));
        let world = app.world_mut();
        assert_eq!(world.query::<&RigidBody>().iter(world).count(), 0);
    }

    #[test]
    fn stopping_restores_the_player_and_removes_colliders() {
        let (mut app, player) = play(&[]);
        walk(&mut app, 0.5);
        assert!(feet(&app, player).z < -1.0);
        app.world_mut()
            .resource_mut::<NextState<EngineMode>>()
            .set(EngineMode::Editing);
        run(&mut app, 0.1);
        assert_eq!(feet(&app, player), Vec3::ZERO);
        let world = app.world_mut();
        assert_eq!(world.query::<&WorldCollider>().iter(world).count(), 0);
    }
}
