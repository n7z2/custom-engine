//! Editor viewport camera: hold right mouse in the viewport and use
//! WASD / Q E to fly (the wheel changes the speed), like Unreal. In an
//! orthographic view, right mouse drags the view along.

use bevy::{
    prelude::*,
    window::{CursorGrabMode, PrimaryWindow},
};
use bevy_egui::EguiContexts;
use ps2_engine::{
    player::LookDelta,
    prelude::*,
    widget::{text_box_has_keys, WidgetSet},
};

use crate::{
    selection,
    ui::EditorState,
    viewport::{ViewportSettings, ORTHO_BACK},
};

#[derive(Component, Clone, Debug)]
pub struct EditorCamera {
    pub yaw: f32,
    pub pitch: f32,
}

impl EditorCamera {
    pub fn from_transform(t: &Transform) -> Self {
        let (yaw, pitch, _) = t.rotation.to_euler(EulerRot::YXZ);
        Self { yaw, pitch }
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
    settings: Res<ViewportSettings>,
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

    if *flying && settings.view.is_ortho() {
        // Drags what's seen along with the mouse.
        let per_pixel = settings.ortho_height / 600.0;
        let (right, up) = (*transform.right(), *transform.up());
        transform.translation += (up * look.0.y - right * look.0.x) * per_pixel;
    } else if *flying {
        let delta = look.0;
        cam.yaw -= delta.x * 0.0025;
        cam.pitch = (cam.pitch - delta.y * 0.0025).clamp(-1.54, 1.54);
        transform.rotation = Quat::from_euler(EulerRot::YXZ, cam.yaw, cam.pitch, 0.0);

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
        transform.translation += dir.normalize_or_zero() * settings.fly_speed() * boost * time.delta_secs();
    }

    // Seen from afar, things are put near what's looked at.
    pose.0 = *transform;
    if settings.view.is_ortho() {
        pose.0.translation += transform.forward() * (ORTHO_BACK - 6.0);
    }
}

/// F = focus, Delete, Ctrl+D = duplicate, H = hide, Ctrl+H = show all, Ctrl+A = all.
pub fn editor_shortcuts(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<EditorState>,
    mut commands: Commands,
    targets: Query<&GlobalTransform, Without<EditorCamera>>,
    selectable: Query<Entity, (With<LevelObject>, Without<HiddenInEditor>, Without<Locked>)>,
    mut cameras: Query<(&mut Transform, &mut EditorCamera)>,
    mut settings: ResMut<ViewportSettings>,
) {
    if contexts.try_ctx_mut().is_none_or(|c| c.wants_keyboard_input()) {
        return;
    }
    if state.leaving.is_some() || state.designing || state.content.has_keys() {
        return; // the question about saving is open, or the keys are the designer's or the Content Browser's
    }
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let selected = state.selected.all().to_vec();

    if ctrl && keys.just_pressed(KeyCode::KeyH) {
        commands.queue(selection::show_all);
    }
    if ctrl && keys.just_pressed(KeyCode::KeyA) {
        state.selected.set(&selectable);
    }
    if selected.is_empty() {
        return;
    }
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if keys.just_pressed(KeyCode::KeyF) && !alt {
        let places: Vec<Vec3> =
            selected.iter().filter_map(|e| Some(targets.get(*e).ok()?.translation())).collect();
        if let (false, Ok((mut transform, mut cam))) = (places.is_empty(), cameras.single_mut()) {
            let focus = places.iter().sum::<Vec3>() / places.len() as f32;
            let spread = places.iter().map(|p| p.distance(focus)).fold(0.0, f32::max);
            if settings.view.is_ortho() {
                transform.translation = focus - transform.forward() * ORTHO_BACK;
                settings.ortho_height = (spread * 3.0).max(4.0);
            } else {
                let offset = transform.back() * (6.0 + spread * 1.5) + Vec3::Y * 1.0;
                *transform = Transform::from_translation(focus + offset).looking_at(focus, Vec3::Y);
                *cam = EditorCamera::from_transform(&transform);
            }
        }
    }
    if alt {
        return; // Alt+H, Alt+… are views
    }
    if keys.just_pressed(KeyCode::End) {
        state.drop_to_floor = true;
    }
    if keys.just_pressed(KeyCode::Delete) {
        commands.queue(move |world: &mut World| crate::outliner::delete(world, &selected));
    } else if ctrl && keys.just_pressed(KeyCode::KeyD) {
        commands.queue(move |world: &mut World| crate::outliner::duplicate(world, &selected));
    } else if !ctrl && keys.just_pressed(KeyCode::KeyH) {
        commands.queue(move |world: &mut World| selection::set_hidden(world, &selected, true));
    }
}

/// Esc in Play goes back to editing, as in Unreal's Play In Editor; not the Esc
/// that ends typing in a text box (the box's alone, as Slate gives it the key).
pub fn stop_play_on_escape(app: &mut App) {
    let stop = |keys: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<EngineMode>>| {
        if keys.just_pressed(KeyCode::Escape) {
            next.set(EngineMode::Editing);
        }
    };
    app.add_systems(
        Update,
        stop.run_if(in_state(EngineMode::Playing))
            .run_if(not(text_box_has_keys))
            // After the controls, so the Esc that ended the typing is seen as the box's.
            .after(WidgetSet::Controls),
    );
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
        *cam = EditorCamera::from_transform(&t);
    }
}

#[cfg(test)]
mod tests {
    use bevy::{
        asset::RenderAssetUsages,
        input::{
            keyboard::{Key, KeyboardInput},
            ButtonState,
        },
        render::{
            camera::RenderTarget,
            render_resource::{Extent3d, TextureDimension, TextureFormat},
        },
    };
    use ps2_engine::{
        testing::test_app_with,
        widget::{Element, ElementKind, ShownWidget, TextBoxLook, Widget, WidgetFocus, WidgetPart, WidgetPlugin},
    };

    use super::*;

    fn escape(app: &mut App, state: ButtonState) {
        let key = KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: Key::Escape,
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        };
        app.world_mut().send_event(key);
        app.update();
        app.update();
    }

    #[test]
    fn esc_ending_typing_in_play_doesnt_stop_play() {
        let mut app = test_app_with(60.0, (WidgetPlugin, stop_play_on_escape));
        let size = Extent3d { width: 640, height: 480, depth_or_array_layers: 1 };
        let picture = Image::new_fill(size, TextureDimension::D2, &[0; 4], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
        let picture = app.world_mut().resource_mut::<Assets<Image>>().add(picture);
        let camera = app.world_mut().spawn(Camera { target: RenderTarget::Image(picture.into()), ..default() }).id();
        let root = Element::new("Root", ElementKind::Canvas)
            .with_children([Element::new("Name", ElementKind::TextBox(TextBoxLook::default()))]);
        app.world_mut().spawn(ShownWidget { widget: Widget { root, ..default() }, camera });
        app.update();
        let mut parts = app.world_mut().query::<(Entity, &WidgetPart)>();
        let name = parts.iter(app.world()).find(|(_, p)| p.name == "Name").map(|(e, _)| e).unwrap();
        app.world_mut().resource_mut::<WidgetFocus>().0 = Some(name);
        let mode = |app: &App| *app.world().resource::<State<EngineMode>>().get();

        // The Esc that ends the typing is the box's: still playing.
        escape(&mut app, ButtonState::Pressed);
        assert_eq!(app.world().resource::<WidgetFocus>().0, None, "the typing ended");
        assert_eq!(mode(&app), EngineMode::Playing);

        // The next one stops Play.
        escape(&mut app, ButtonState::Released);
        escape(&mut app, ButtonState::Pressed);
        assert_eq!(mode(&app), EngineMode::Editing);
    }
}
