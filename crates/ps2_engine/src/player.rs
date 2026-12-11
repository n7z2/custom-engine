//! First / third person controller (press V in play mode to toggle).
//!
//! A kinematic capsule moved with shape casts against the level's colliders
//! (see [`crate::physics`]): slides along walls, walks slopes up to
//! `max_slope_degrees`, climbs steps up to `step_height`, falls and jumps.
//! Dimensions and speeds are on [`PlayerController`].

use std::collections::HashSet;

use avian3d::prelude::{Collider, ShapeCastConfig, SpatialQuery, SpatialQueryFilter};
use bevy::{
    input::mouse::AccumulatedMouseMotion,
    picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings},
    prelude::*,
    window::{CursorGrabMode, CursorMoved, PrimaryWindow},
};

use crate::{physics::CollisionReady, shadows::BlobShadowDecal, EngineMode};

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
                (begin_motion, player_look, player_move, player_camera)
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
        }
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
}

fn begin_motion(
    mut commands: Commands,
    players: Query<(Entity, &Transform), (With<PlayerController>, Without<PlayerMotion>)>,
) {
    for (entity, transform) in &players {
        commands.entity(entity).insert(PlayerMotion {
            start: *transform,
            velocity: Vec3::ZERO,
            grounded: false,
            placed: false,
        });
    }
}

fn end_motion(mut commands: Commands, mut players: Query<(Entity, &mut Transform, &PlayerMotion)>) {
    for (entity, mut transform, motion) in &mut players {
        *transform = motion.start;
        commands.entity(entity).remove::<PlayerMotion>();
    }
}

fn player_move(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    ready: Res<CollisionReady>,
    query: SpatialQuery,
    mut players: Query<(&mut Transform, &PlayerController, &mut PlayerMotion)>,
) {
    if !ready.is_ready() {
        return;
    }
    // A long hitch shouldn't turn into one huge step.
    let dt = time.delta_secs().min(0.05);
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

        let body = CapsuleMover::new(&query, p);
        if !motion.placed {
            transform.translation = body.unstick(transform.translation);
            motion.placed = true;
        }
        transform.translation = body.step(transform.translation, &mut motion, dt);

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
                let s = (p.turn_speed * dt).min(1.0);
                transform.rotation = transform.rotation.slerp(target, s);
            }
            _ => {}
        }
    }
}

/// Gap kept between the collision capsule and the world, so casts never start
/// inside it.
const SKIN: f32 = 0.015;
/// Falling this far below the start puts the player back there.
const FALL_LIMIT: f32 = 50.0;

struct Hit {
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
}

impl<'a, 'w, 's> CapsuleMover<'a, 'w, 's> {
    fn new(query: &'a SpatialQuery<'w, 's>, p: &PlayerController) -> Self {
        Self {
            query,
            // Thinner by the gap, so the visible body touches surfaces exactly.
            shape: Collider::capsule(p.radius - SKIN, (p.height - 2.0 * p.radius).max(0.01)),
            center: Vec3::Y * p.height * 0.5,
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
            &SpatialQueryFilter::default(),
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
                        &SpatialQueryFilter::default(),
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
            .cast_ray(origin, Dir3::NEG_Y, 0.15, true, &SpatialQueryFilter::default())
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
        level::{spawn_object, LevelObjectData, ObjectKind, Shape},
        physics::{PhysicsPlugin, WorldCollider},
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
