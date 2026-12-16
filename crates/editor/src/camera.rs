//! Editor viewport camera: hold right mouse in the viewport and use
//! WASD / Q E to fly (the wheel changes the speed), like Unreal. In an
//! orthographic view, right mouse drags the view along.

use bevy::{
    prelude::*,
    window::{CursorGrabMode, PrimaryWindow},
};
use bevy_egui::EguiContexts;
use bevy::input::InputSystem;
use nos_engine::{
    player::{is_mouse_captured, release_held_keys, set_mouse_captured, LookDelta, PlayerKeysSet},
    prelude::*,
    widget::{text_box_has_keys, WidgetSet},
};

use crate::{
    menu::{self, MenuCommand, MenuContext},
    preferences::Preferences,
    shortcuts::{Command, Fly},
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
    preferences: Res<Preferences>,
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
        // As far as Preferences > Camera and Mouse says.
        let turn = look.0 * preferences.camera.look_per_pixel();
        cam.yaw -= turn.x;
        cam.pitch = (cam.pitch - turn.y).clamp(-1.54, 1.54);
        transform.rotation = Quat::from_euler(EulerRot::YXZ, cam.yaw, cam.pitch, 0.0);

        // The person's keys (Preferences > Shortcuts > Flying), held.
        let (f, r) = (*transform.forward(), *transform.right());
        let ways = [(Fly::Forward, f), (Fly::Back, -f), (Fly::Right, r), (Fly::Left, -r), (Fly::Up, Vec3::Y), (Fly::Down, Vec3::NEG_Y)];
        let dir: Vec3 = ways.into_iter().filter(|(way, _)| preferences.shortcuts.held(Command::Fly(*way), &keys)).map(|(_, dir)| dir).sum();
        let boost = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) { 3.0 } else { 1.0 };
        transform.translation += dir.normalize_or_zero() * preferences.camera.fly_speed() * boost * time.delta_secs();
    }

    // Seen from afar, things are put near what's looked at.
    pose.0 = *transform;
    if settings.view.is_ortho() {
        pose.0.translation += transform.forward() * (ORTHO_BACK - 6.0);
    }
}

/// F = focus, the person's key (Preferences > Shortcuts). (The keys of menu
/// lines, as Delete or Ctrl+D, are `menu::menu_shortcuts`.)
pub fn editor_shortcuts(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    preferences: Res<Preferences>,
    state: Res<EditorState>,
    targets: Query<&GlobalTransform, Without<EditorCamera>>,
    mut cameras: Query<(&mut Transform, &mut EditorCamera)>,
    mut settings: ResMut<ViewportSettings>,
) {
    if contexts.try_ctx_mut().is_none_or(|c| crate::colour_picker::holds_keys(c)) {
        return;
    }
    if mouse.pressed(MouseButton::Right) {
        return; // flying: the keys are the camera's (Preferences > Shortcuts > Flying)
    }
    if state.leaving.is_some() || state.content.has_keys() {
        return; // the question about saving is open, or the keys are the Content Browser's
    }
    let selected = state.selected.all().to_vec();
    if selected.is_empty() {
        return;
    }
    if preferences.shortcuts.pressed(Command::FocusSelected, &keys) {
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
}

/// The editor's own keys while playing, read before the game's, as in Unreal's
/// Play In Editor:
/// - Esc stops Play, and the game never sees it (Unreal's PIE keeps Esc for
///   Stop too; a game that binds Esc gets it in the game built on its own). Not
///   the Esc that ends typing in a text box (the box's alone, as Slate gives it
///   the key), nor one that closes a menu or ends typing in an editor field: the
///   key is the toolbar's Stop's ([`MenuCommand::Stop`]), by the menus' rules.
/// - Shift+F1 (Preferences > Shortcuts' Free the Mouse) frees the mouse to use
///   the editor's panels, the game's input mode left as it is; a click in the
///   viewport takes it back (Unreal: Shift+F1, "show mouse cursor", during Play
///   In Editor).
/// - While the mouse is free, a click on the editor's panels is the editor's,
///   not the game's (Slate gives it to the panel, never to the game's viewport).
pub fn play_in_editor_keys(app: &mut App) {
    app.add_systems(
        PreUpdate,
        editor_keys_in_play
            .run_if(in_state(EngineMode::Playing))
            .run_if(not(text_box_has_keys))
            // After the text box focus is right for this frame, before the game
            // reads its keys (its input actions).
            .after(InputSystem)
            .after(WidgetSet::Focus)
            .before(PlayerKeysSet),
    );
}

fn editor_keys_in_play(world: &mut World, mut freed_by_editor: Local<bool>) {
    let Some(state) = world.get_resource::<EditorState>() else { return };
    let (typing, menu_open, over_viewport) = (state.typing, state.menu_open, state.viewport_hovered);
    let keymap = world.get_resource::<Preferences>().map(|p| p.shortcuts.clone()).unwrap_or_default();
    let Some(keys) = world.get_resource::<ButtonInput<KeyCode>>() else { return };
    let free_mouse = keymap.chords(Command::FreeMouse).into_iter().find(|c| c.pressed(keys));
    let now = MenuContext { playing: true, menu_open, keymap, ..default() };
    if !typing && menu::shortcut_command(keys, &now) == Some(MenuCommand::Stop) {
        // Let go of for the game, so it's never seen; Play stops before the
        // game's next frame.
        release_held_keys(world);
        menu::run(world, MenuCommand::Stop);
        return;
    }
    if let Some(chord) = free_mouse.filter(|_| is_mouse_captured(world)) {
        if let Some(mut keys) = world.get_resource_mut::<ButtonInput<KeyCode>>() {
            keys.reset(chord.key);
        }
        set_mouse_captured(world, false);
        *freed_by_editor = true;
    }
    if is_mouse_captured(world) {
        *freed_by_editor = false;
        return;
    }
    let Some(mut buttons) = world.get_resource_mut::<ButtonInput<MouseButton>>() else { return };
    if !over_viewport {
        let pressed: Vec<MouseButton> = buttons.get_just_pressed().copied().collect();
        for button in pressed {
            buttons.reset(button);
        }
    } else if *freed_by_editor && buttons.just_pressed(MouseButton::Left) {
        set_mouse_captured(world, true);
        *freed_by_editor = false;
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
    use nos_engine::{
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
        let mut app = test_app_with(60.0, (WidgetPlugin, play_in_editor_keys));
        app.init_resource::<EditorState>();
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

    #[test]
    fn esc_closing_a_menu_or_ending_typing_in_the_editor_doesnt_stop_play() {
        let mut app = test_app_with(60.0, (WidgetPlugin, play_in_editor_keys));
        app.init_resource::<EditorState>();
        app.update();
        let mode = |app: &App| *app.world().resource::<State<EngineMode>>().get();
        let press = |app: &mut App| {
            escape(app, ButtonState::Pressed);
            escape(app, ButtonState::Released);
        };
        assert_eq!(mode(&app), EngineMode::Playing);

        // A menu open (the Play options, a menu of the bar): its Esc closes it only.
        app.world_mut().resource_mut::<EditorState>().menu_open = true;
        press(&mut app);
        assert_eq!(mode(&app), EngineMode::Playing);
        app.world_mut().resource_mut::<EditorState>().menu_open = false;

        // Typing in the Outliner's search: its Esc ends the typing only.
        app.world_mut().resource_mut::<EditorState>().typing = true;
        press(&mut app);
        assert_eq!(mode(&app), EngineMode::Playing);
        app.world_mut().resource_mut::<EditorState>().typing = false;

        // Neither: Esc stops Play.
        press(&mut app);
        assert_eq!(mode(&app), EngineMode::Editing);
    }

    #[test]
    fn the_editors_esc_and_shift_f1_in_play_arent_the_games() {
        use bevy::{
            input::mouse::MouseButtonInput,
            window::{CursorGrabMode, PrimaryWindow},
        };
        use nos_engine::input_actions::InputActions;
        let mut app = test_app_with(60.0, (WidgetPlugin, play_in_editor_keys));
        app.init_resource::<EditorState>();
        let window = app.world_mut().spawn((Window::default(), PrimaryWindow)).id();
        // The game binds Esc, F1 and the left button, as a game would.
        let mut actions = app.world_mut().resource_mut::<InputActions>();
        actions.bind_key("Game", "Pause", KeyCode::Escape, Vec3::X);
        actions.bind_key("Game", "Help", KeyCode::F1, Vec3::X);
        actions.bind_key("Game", "Fire", MouseButton::Left, Vec3::X);
        actions.add_context("Game", 0, true);
        app.update();
        let seen = |app: &App, action: &str| {
            let state = app.world().resource::<InputActions>().state(action);
            state.down || state.started
        };
        let grabbed = |app: &App| app.world().get::<Window>(window).unwrap().cursor_options.grab_mode != CursorGrabMode::None;
        let send_key = |app: &mut App, key_code, state| {
            let logical_key = Key::Dead(None);
            app.world_mut().send_event(KeyboardInput { key_code, logical_key, state, text: None, repeat: false, window });
        };
        let click = |app: &mut App, state| {
            app.world_mut().send_event(MouseButtonInput { button: MouseButton::Left, state, window });
            app.update();
        };
        assert!(grabbed(&app));

        // Shift+F1 frees the mouse; the game sees no F1 and keeps its mode.
        send_key(&mut app, KeyCode::ShiftLeft, ButtonState::Pressed);
        send_key(&mut app, KeyCode::F1, ButtonState::Pressed);
        app.update();
        assert!(!grabbed(&app), "freed");
        assert!(!seen(&app, "Help"));
        assert_eq!(app.world().resource::<nos_engine::player::PlayerInput>().mode, nos_engine::player::InputMode::Game);
        send_key(&mut app, KeyCode::F1, ButtonState::Released);
        send_key(&mut app, KeyCode::ShiftLeft, ButtonState::Released);
        app.update();

        // A click on a panel is the editor's: the game doesn't fire, the mouse stays free.
        click(&mut app, ButtonState::Pressed);
        assert!(!seen(&app, "Fire") && !grabbed(&app));
        click(&mut app, ButtonState::Released);
        // One in the viewport takes it back (and is the game's).
        app.world_mut().resource_mut::<EditorState>().viewport_hovered = true;
        click(&mut app, ButtonState::Pressed);
        assert!(grabbed(&app), "taken back");
        click(&mut app, ButtonState::Released);

        // Esc stops Play, and the game never sees it.
        send_key(&mut app, KeyCode::Escape, ButtonState::Pressed);
        app.update();
        assert_eq!(*app.world().resource::<State<EngineMode>>().get(), EngineMode::Editing);
        assert!(!app.world().resource::<ButtonInput<KeyCode>>().just_pressed(KeyCode::Escape), "not Unselect All either");
    }
}
