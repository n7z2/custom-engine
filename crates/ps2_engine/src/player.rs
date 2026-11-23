//! First / third person controller (press V in play mode to toggle).
//!
//! Deliberately simple kinematic movement on a flat plane, so the starter has
//! no physics dependency. For real collision / slopes / stairs add
//! `avian3d` and its character controller (see docs/ROADMAP.md).

use std::collections::HashSet;

use bevy::{
    input::mouse::AccumulatedMouseMotion,
    picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings},
    prelude::*,
    window::{CursorGrabMode, CursorMoved, PrimaryWindow},
};

use crate::{shadows::BlobShadowDecal, EngineMode};

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<PlayerController>()
            .init_resource::<LookDelta>()
            .add_systems(PreUpdate, update_look_delta)
            .add_systems(OnEnter(EngineMode::Playing), grab_cursor)
            .add_systems(OnExit(EngineMode::Playing), release_cursor)
            .add_systems(
                Update,
                (player_look, player_move, player_camera)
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

fn player_move(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut players: Query<(&mut Transform, &PlayerController)>,
) {
    let dt = time.delta_secs();
    for (mut transform, p) in &mut players {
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
        transform.translation += dir * speed * dt;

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
