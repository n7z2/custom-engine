//! Editor viewport camera: hold right mouse in the viewport and use
//! WASD / Q E to fly (scroll to change speed), like Unreal.

use bevy::{
    input::mouse::AccumulatedMouseScroll,
    prelude::*,
    window::{CursorGrabMode, PrimaryWindow},
};
use bevy_egui::EguiContexts;
use ps2_engine::{player::LookDelta, prelude::*};

use crate::ui::EditorState;

#[derive(Component, Clone, Debug)]
pub struct EditorCamera {
    pub speed: f32,
    pub yaw: f32,
    pub pitch: f32,
}

impl EditorCamera {
    pub fn from_transform(t: &Transform) -> Self {
        let (yaw, pitch, _) = t.rotation.to_euler(EulerRot::YXZ);
        Self {
            speed: 8.0,
            yaw,
            pitch,
        }
    }
}

/// Last editor camera transform (used to place new assets in front of it).
#[derive(Resource, Default)]
pub struct EditorCameraPose(pub Transform);

/// Camera transform before pressing Play, restored on Stop.
#[derive(Resource, Default)]
pub struct SavedEditorCamera(pub Option<Transform>);

#[allow(clippy::too_many_arguments)]
pub fn editor_fly_camera(
    mut flying: Local<bool>,
    state: Res<EditorState>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    look: Res<LookDelta>,
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    mut cameras: Query<(&mut Transform, &mut EditorCamera)>,
    mut pose: ResMut<EditorCameraPose>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if mouse.just_pressed(MouseButton::Right) && state.viewport_hovered {
        *flying = true;
    }
    if mouse.just_released(MouseButton::Right) {
        *flying = false;
    }
    if let Ok(mut window) = windows.single_mut() {
        let grab = if *flying {
            CursorGrabMode::Confined
        } else {
            CursorGrabMode::None
        };
        if window.cursor_options.grab_mode != grab {
            window.cursor_options.grab_mode = grab;
            window.cursor_options.visible = !*flying;
        }
    }

    let Ok((mut transform, mut cam)) = cameras.single_mut() else {
        return;
    };

    if *flying {
        let delta = look.0;
        cam.yaw -= delta.x * 0.0025;
        cam.pitch = (cam.pitch - delta.y * 0.0025).clamp(-1.54, 1.54);
        transform.rotation = Quat::from_euler(EulerRot::YXZ, cam.yaw, cam.pitch, 0.0);

        if scroll.delta.y != 0.0 {
            cam.speed = (cam.speed * (1.0 + scroll.delta.y * 0.1)).clamp(0.5, 200.0);
        }

        let mut dir = Vec3::ZERO;
        let (f, r) = (*transform.forward(), *transform.right());
        if keys.pressed(KeyCode::KeyW) {
            dir += f;
        }
        if keys.pressed(KeyCode::KeyS) {
            dir -= f;
        }
        if keys.pressed(KeyCode::KeyD) {
            dir += r;
        }
        if keys.pressed(KeyCode::KeyA) {
            dir -= r;
        }
        if keys.pressed(KeyCode::KeyE) {
            dir += Vec3::Y;
        }
        if keys.pressed(KeyCode::KeyQ) {
            dir -= Vec3::Y;
        }
        let boost = if keys.pressed(KeyCode::ShiftLeft) { 3.0 } else { 1.0 };
        transform.translation += dir.normalize_or_zero() * cam.speed * boost * time.delta_secs();
    }

    pose.0 = *transform;
}

/// F = focus selected, Delete = delete selected.
pub fn editor_shortcuts(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<EditorState>,
    mut commands: Commands,
    targets: Query<&GlobalTransform, Without<EditorCamera>>,
    mut cameras: Query<(&mut Transform, &mut EditorCamera)>,
) {
    if contexts.try_ctx_mut().is_none_or(|c| c.wants_keyboard_input()) {
        return;
    }
    let Some(selected) = state.selected else { return };

    if keys.just_pressed(KeyCode::KeyF) {
        if let (Ok(target), Ok((mut transform, mut cam))) = (targets.get(selected), cameras.single_mut()) {
            let focus = target.translation();
            let offset = transform.back() * 6.0 + Vec3::Y * 1.0;
            *transform = Transform::from_translation(focus + offset).looking_at(focus, Vec3::Y);
            *cam = EditorCamera {
                speed: cam.speed,
                ..EditorCamera::from_transform(&transform)
            };
        }
    }
    if keys.just_pressed(KeyCode::KeyD) && keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]) {
        commands.queue(move |world: &mut World| crate::outliner::duplicate(world, selected));
    }
    if keys.just_pressed(KeyCode::Delete) {
        commands.entity(selected).despawn();
        state.selected = None;
    }
}

pub fn stop_play_on_escape(keys: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<EngineMode>>) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(EngineMode::Editing);
    }
}

pub fn save_editor_camera(
    mut saved: ResMut<SavedEditorCamera>,
    cameras: Query<&Transform, With<EditorCamera>>,
) {
    saved.0 = cameras.single().ok().copied();
}

pub fn restore_editor_camera(
    saved: Res<SavedEditorCamera>,
    mut cameras: Query<(&mut Transform, &mut EditorCamera)>,
) {
    if let (Some(t), Ok((mut transform, mut cam))) = (saved.0, cameras.single_mut()) {
        *transform = t;
        *cam = EditorCamera {
            speed: cam.speed,
            ..EditorCamera::from_transform(&t)
        };
    }
}
