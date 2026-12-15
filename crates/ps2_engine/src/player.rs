//! The player: its view (the camera on a boom from its eyes: first person at
//! length 0) and the mouse taken for the game. Put [`PlayerController`] on an
//! entity to control it; walking itself is done by its [`Character`], and where
//! it looks is turned by game code (`motion.add_yaw_input`, from an input action
//! bound to the mouse's movement): the engine reads no movement keys and doesn't
//! turn the view itself (rule 13).
//!
//! Who gets the mouse and keys, the game or widgets, is the [`PlayerInput`]'s
//! [`InputMode`] (Unreal: `APlayerController::SetInputMode`, `bShowMouseCursor`).

use std::collections::HashSet;

use bevy::{
    input::{
        common_conditions::input_just_pressed,
        keyboard::KeyboardInput,
        mouse::{AccumulatedMouseMotion, MouseButtonInput},
        ButtonState, InputSystem,
    },
    picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings, RayCastVisibility},
    prelude::*,
    window::{CursorGrabMode, CursorMoved, PrimaryWindow},
};

use crate::{
    actor::PlaySet,
    character::{Character, Pawn},
    shadows::Effect,
    widget::{text_box_has_keys, WidgetSet},
    EngineMode,
};

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<PlayerController>()
            .init_resource::<LookDelta>()
            .init_resource::<MouseCaptured>()
            .init_resource::<PlayerInput>()
            .init_resource::<HeldKeys>()
            .add_event::<KeyboardInput>()
            .add_event::<MouseButtonInput>()
            .add_systems(
                PreUpdate,
                (
                    // Keys held when typing ends or the mode changed stay up.
                    release_keys_when_typing_ends.run_if(in_state(EngineMode::Playing)),
                    keep_released_keys_up,
                    // Esc is the text box's while one has the keys (it ends the typing).
                    // Only the game's mode frees and takes the mouse by itself.
                    release_mouse.run_if(
                        in_state(EngineMode::Playing)
                            .and(game_only)
                            .and(input_just_pressed(KeyCode::Escape))
                            .and(not(text_box_has_keys)),
                    ),
                    capture_mouse.run_if(
                        in_state(EngineMode::Playing).and(game_only).and(input_just_pressed(MouseButton::Left)),
                    ),
                    use_input_mode.run_if(in_state(EngineMode::Playing)),
                    update_look_delta,
                )
                    .chain()
                    .in_set(PlayerKeysSet)
                    .after(InputSystem)
                    // The text box focus is right for this frame first.
                    .after(WidgetSet::Focus),
            )
            .add_systems(OnEnter(EngineMode::Playing), (reset_input_mode, capture_mouse).chain())
            .add_systems(OnExit(EngineMode::Playing), (reset_input_mode, release_mouse).chain())
            .add_systems(
                Update,
                player_camera.in_set(PlaySet::Camera),
            );
    }
}

/// Where the player's keys are made ready for the frame (keys let go of by code
/// kept up, the mouse taken or freed); what reads them for the game comes after.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlayerKeysSet;

/// Marks the character the player controls, and how they see it.
#[derive(Component, Clone, Debug, Reflect)]
#[require(Transform, Visibility, Character)]
pub struct PlayerController {
    /// How far behind the eyes the camera is, in metres, pulled in where
    /// something's in the way: 0 is first person, more is third person.
    /// `ctx.camera().set_arm_length`. Unreal: `USpringArmComponent::TargetArmLength`.
    pub arm_length: f32,
    /// How far down and up the player can look, in radians: what
    /// `motion.add_pitch_input` stops at. `ctx.camera().set_view_pitch_limits`.
    /// Unreal: `APlayerCameraManager::ViewPitchMin`, `ViewPitchMax`.
    pub view_pitch_min: f32,
    pub view_pitch_max: f32,
}

/// How far down and up a pawn can look unless told otherwise: just short of
/// straight, as Unreal's camera manager (-89.9° to 89.9°).
pub const VIEW_PITCH_LIMIT: f32 = 89.9 * std::f32::consts::PI / 180.0;

impl Default for PlayerController {
    fn default() -> Self {
        Self {
            arm_length: 0.0,
            view_pitch_min: -VIEW_PITCH_LIMIT,
            view_pitch_max: VIEW_PITCH_LIMIT,
        }
    }
}

impl PlayerController {
    /// The view is at the eyes: no arm.
    pub fn first_person(&self) -> bool {
        self.arm_length <= 0.0
    }

    /// Sets the pitch limits: kept within straight down and up, the lower
    /// first; NaN is left out.
    pub fn set_view_pitch_limits(&mut self, min: f32, max: f32) {
        if min.is_nan() || max.is_nan() {
            return;
        }
        let straight = std::f32::consts::FRAC_PI_2;
        let (min, max) = (min.min(max), min.max(max));
        self.view_pitch_min = min.clamp(-straight, straight);
        self.view_pitch_max = max.clamp(-straight, straight);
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

/// Whether the mouse's movement is the game's while playing (its mouse axes,
/// that turn the view). In [`InputMode::Game`] Esc frees it and a click takes it
/// back; the other modes free it.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseCaptured(pub bool);

/// Who gets the player's mouse and keys. Unreal: the input mode structs given to
/// `APlayerController::SetInputMode`. In C: `PS2_INPUT_MODE_*`, the same order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect)]
pub enum InputMode {
    /// The game: the mouse is taken (hidden, kept in the window), its movement
    /// is the game's mouse axes, to turn the view with, and the keys are the game's. Esc frees the mouse and a click
    /// takes it back, so you can get out of the window. The mode play starts in.
    /// Unreal: `FInputModeGameOnly`.
    #[default]
    Game,
    /// Both: the mouse is free to work widgets (its axes are still) and the
    /// keys are still the game's. Unreal: `FInputModeGameAndUI`.
    GameAndWidgets,
    /// Widgets only: the mouse is free to work widgets, and the game reads no
    /// keys (`input.is_down` is false, no input action is down: the player
    /// doesn't walk or look). Unreal: `FInputModeUIOnly`.
    Widgets,
}

impl InputMode {
    pub const ALL: [InputMode; 3] = [InputMode::Game, InputMode::GameAndWidgets, InputMode::Widgets];

    /// Its number in C (`PS2_INPUT_MODE_*`).
    pub fn index(self) -> u32 {
        Self::ALL.iter().position(|m| *m == self).unwrap_or(0) as u32
    }

    pub fn from_index(index: u32) -> Option<Self> {
        Self::ALL.get(index as usize).copied()
    }
}

/// The player's input mode and whether the mouse cursor shows while it's free;
/// set from game code with `input.set_mode` and `input.set_mouse_cursor_visible`.
/// Back to [`InputMode::Game`], cursor hidden, when play starts and stops.
/// Unreal: `APlayerController::SetInputMode`, `bShowMouseCursor`.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerInput {
    pub mode: InputMode,
    /// While the mouse is free in [`InputMode::GameAndWidgets`] or
    /// [`InputMode::Widgets`]. (Freed with Esc in [`InputMode::Game`] it always
    /// shows; taken, never.)
    pub show_mouse_cursor: bool,
}

/// Run condition: the player's input mode is [`InputMode::Game`].
pub fn game_only(input: Option<Res<PlayerInput>>) -> bool {
    input.is_none_or(|i| i.mode == InputMode::Game)
}

/// Run condition: the player's input mode is [`InputMode::Widgets`], when the
/// game reads no keys. A system reading keys for the game runs with
/// `.run_if(not(widgets_only))`.
pub fn widgets_only(input: Option<Res<PlayerInput>>) -> bool {
    input.is_some_and(|i| i.mode == InputMode::Widgets)
}

/// Keys and mouse buttons held when they were let go of by code
/// ([`release_held_keys`]): they count as up until the player lets go of them
/// and presses them again, as Unreal's `FlushPressedKeys`.
#[derive(Resource, Default, Debug)]
pub struct HeldKeys {
    keys: HashSet<KeyCode>,
    buttons: HashSet<MouseButton>,
}

/// Every key and mouse button held now counts as up until it's let go of and
/// pressed again (not even the keyboard's repeat brings it back). Done when the
/// input mode changes and when typing in a text box ends. Unreal:
/// `APlayerController::FlushPressedKeys`.
pub fn release_held_keys(world: &mut World) {
    release_keys(world, false);
}

/// Lets go of the keys and buttons held; with `held_before`, only those held
/// since an earlier frame (one pressed this frame is new, for what comes next).
fn release_keys(world: &mut World, held_before: bool) {
    fn held<T: Copy + Eq + std::hash::Hash + Send + Sync + 'static>(world: &World, held_before: bool) -> Vec<T> {
        let Some(input) = world.get_resource::<ButtonInput<T>>() else { return Vec::new() };
        input.get_pressed().filter(|k| !(held_before && input.just_pressed(**k))).copied().collect()
    }
    let keys: Vec<KeyCode> = held(world, held_before);
    let buttons: Vec<MouseButton> = held(world, held_before);
    if let Some(mut input) = world.get_resource_mut::<ButtonInput<KeyCode>>() {
        keys.iter().for_each(|k| input.reset(*k));
    }
    if let Some(mut input) = world.get_resource_mut::<ButtonInput<MouseButton>>() {
        buttons.iter().for_each(|b| input.reset(*b));
    }
    let mut held = world.get_resource_or_init::<HeldKeys>();
    held.keys.extend(keys);
    held.buttons.extend(buttons);
}

/// Changes the player's input mode; keys held now count as up
/// ([`release_held_keys`]) if it's another. The mouse follows next frame.
pub fn set_input_mode(world: &mut World, mode: InputMode) {
    let mut input = world.get_resource_or_init::<PlayerInput>();
    if input.mode == mode {
        return;
    }
    input.mode = mode;
    release_held_keys(world);
}

/// Keys let go of by code stay up until the player lets go of them: neither
/// held, nor pressed by the keyboard's repeat, nor let go of this frame.
fn keep_released_keys_up(
    mut held: ResMut<HeldKeys>,
    mut key_events: EventReader<KeyboardInput>,
    mut button_events: EventReader<MouseButtonInput>,
    keys: Option<ResMut<ButtonInput<KeyCode>>>,
    buttons: Option<ResMut<ButtonInput<MouseButton>>>,
) {
    let held = &mut *held;
    let let_go: Vec<KeyCode> = key_events.read().filter(|e| e.state == ButtonState::Released).map(|e| e.key_code).collect();
    let buttons_let_go: Vec<MouseButton> =
        button_events.read().filter(|e| e.state == ButtonState::Released).map(|e| e.button).collect();
    if held.keys.is_empty() && held.buttons.is_empty() {
        return;
    }
    if let Some(mut keys) = keys {
        for key in &held.keys {
            keys.reset(*key);
        }
    }
    if let Some(mut buttons) = buttons {
        for button in &held.buttons {
            buttons.reset(*button);
        }
    }
    for key in let_go {
        held.keys.remove(&key);
    }
    for button in buttons_let_go {
        held.buttons.remove(&button);
    }
}

/// The text box that had the keys is done: what's still held of what was typed
/// doesn't go on to the game (the W of a name doesn't walk).
fn release_keys_when_typing_ends(world: &mut World, mut was: Local<bool>) {
    let typing = crate::widget::input::typing(world);
    if *was && !typing {
        // What's pressed in this frame is already for the game.
        release_keys(world, true);
    }
    *was = typing;
}

/// Frees or takes the mouse, and shows or hides its cursor, as the input mode
/// and cursor setting ask, when they change.
fn use_input_mode(
    input: Res<PlayerInput>,
    mut last: Local<Option<PlayerInput>>,
    mut captured: ResMut<MouseCaptured>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if *last == Some(*input) {
        return;
    }
    let mode_changed = last.is_none_or(|l| l.mode != input.mode);
    *last = Some(*input);
    match input.mode {
        // Taken again when the game gets its mode back; a change of the cursor
        // alone leaves a mouse freed with Esc free.
        InputMode::Game if mode_changed => {
            captured.0 = true;
            set_cursor(&mut windows, true, false);
        }
        InputMode::Game => {}
        _ => {
            captured.0 = false;
            set_cursor(&mut windows, false, input.show_mouse_cursor);
        }
    }
}

/// Play starts and stops in the game's mode, the cursor hidden.
fn reset_input_mode(mut input: ResMut<PlayerInput>, mut held: ResMut<HeldKeys>) {
    *input = PlayerInput::default();
    *held = HeldKeys::default();
}

fn update_look_delta(
    raw: Res<AccumulatedMouseMotion>,
    mut cursor: EventReader<CursorMoved>,
    mut look: ResMut<LookDelta>,
    captured: Res<MouseCaptured>,
    mode: Res<State<EngineMode>>,
) {
    let from_cursor: Vec2 = cursor.read().filter_map(|e| e.delta).sum();
    let delta = if raw.delta != Vec2::ZERO { raw.delta } else { from_cursor };
    look.0 = sanitize_mouse_delta(delta);
    if *mode.get() == EngineMode::Playing && !captured.0 {
        look.0 = Vec2::ZERO;
    }
}

/// The camera the player controller drives while playing.
#[derive(Component, Default, Clone, Copy)]
pub struct PlayerCamera;

/// The root of the arm the player's view is on: at the player's eyes, turned
/// where they look, whether the view is there (first person) or on the arm
/// behind (third person). Made the first time game code asks for it
/// (`camera.arm_object`), moved with the view each frame. Unreal: the
/// character's `USpringArmComponent` (the camera boom) itself, not its end.
#[derive(Component, Default, Clone, Copy)]
pub struct PlayerViewArm;

fn set_cursor(windows: &mut Query<&mut Window, With<PrimaryWindow>>, grab: bool, visible: bool) {
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    window.cursor_options.grab_mode = match (grab, cfg!(target_os = "linux")) {
        (false, _) => CursorGrabMode::None,
        // X11 can't lock the cursor; confine it instead.
        (true, true) => CursorGrabMode::Confined,
        (true, false) => CursorGrabMode::Locked,
    };
    window.cursor_options.visible = visible && !grab;
}

fn capture_mouse(
    mut captured: ResMut<MouseCaptured>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    captured.0 = true;
    set_cursor(&mut windows, true, false);
}

fn release_mouse(
    mut captured: ResMut<MouseCaptured>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    captured.0 = false;
    set_cursor(&mut windows, false, true);
}

/// Where the player's eyes are and the way they look: in first person, the
/// view of [`CameraGroup::view_point`](crate::actor::group::CameraGroup::view_point).
pub(crate) fn eye_ray(transform: &Transform, character: &Character, pawn: &Pawn) -> (Vec3, Dir3) {
    let eye = transform.translation + Vec3::Y * character.eye_height;
    let look = Quat::from_euler(EulerRot::YXZ, pawn.yaw, pawn.pitch, 0.0);
    (eye, Dir3::new(look * Vec3::NEG_Z).unwrap_or(Dir3::NEG_Z))
}

fn player_camera(
    mut ray_cast: MeshRayCast,
    players: Query<(Entity, &Transform, &PlayerController, &Character, &Pawn), Without<PlayerCamera>>,
    mut cameras: Query<&mut Transform, (With<PlayerCamera>, Without<PlayerViewArm>)>,
    mut arms: Query<&mut Transform, (With<PlayerViewArm>, Without<PlayerController>, Without<PlayerCamera>)>,
    children: Query<&Children>,
    decals: Query<(), With<Effect>>,
) {
    let Some((player_entity, player, p, character, pawn)) = players.iter().next() else {
        return;
    };
    let pivot = player.translation + Vec3::Y * character.eye_height;
    let look = Quat::from_euler(EulerRot::YXZ, pawn.yaw, pawn.pitch, 0.0);
    for mut arm in &mut arms {
        *arm = Transform::from_translation(pivot).with_rotation(look);
    }

    let camera_transform = if p.first_person() {
        Transform::from_translation(pivot).with_rotation(look)
    } else {
        // Pull the camera in if level geometry is in the way.
        let back = look * Vec3::Z;
        let mut distance = p.arm_length;
        let mut excluded: HashSet<Entity> = children.iter_descendants(player_entity).collect();
        excluded.insert(player_entity);
        let filter = |e: Entity| !excluded.contains(&e) && !decals.contains(e);
        // Every mesh that's shown, not only those in view: once the view is
        // pulled in front of a wall the wall is behind it, and it must still
        // hold the view in. Hidden ones never do.
        let settings = MeshRayCastSettings::default().with_filter(&filter).with_visibility(RayCastVisibility::Visible);
        if let Ok(dir) = Dir3::new(back) {
            if let Some((_, hit)) = ray_cast.cast_ray(Ray3d::new(pivot, dir), &settings).first() {
                distance = distance.min((hit.distance - 0.2).max(0.3));
            }
        }
        Transform::from_translation(pivot + back * distance).looking_at(pivot, Vec3::Y)
    };

    for mut cam in &mut cameras {
        *cam = camera_transform;
    }
}

#[cfg(test)]
mod tests {
    use bevy::input::{mouse::MouseMotion, ButtonState};

    use super::*;
    use crate::{
        level::{spawn_object, LevelObjectData, ObjectKind},
        testing::{floor, key, run, stop, test_app},
    };

    fn app() -> (App, Entity, Entity) {
        let mut app = test_app(60.0);
        let window = app.world_mut().spawn((Window::default(), PrimaryWindow)).id();
        spawn_object(app.world_mut(), &floor());
        let player = LevelObjectData::new("Player", Transform::IDENTITY, ObjectKind::Player);
        let player = spawn_object(app.world_mut(), &player);
        run(&mut app, 0.2);
        (app, window, player)
    }

    /// The game's "Look", bound to the mouse's movement, as a game would.
    fn bind_look(app: &mut App) {
        let mut actions = app.world_mut().resource_mut::<crate::input_actions::InputActions>();
        actions.bind_key("Game", "Look", crate::input_actions::MouseAxis::XY, Vec3::new(1.0, 1.0, 0.0));
        actions.add_context("Game", 0, true);
    }

    fn look(app: &App) -> Vec3 {
        app.world().resource::<crate::input_actions::InputActions>().state("Look").value
    }

    fn grab(app: &App, window: Entity) -> CursorGrabMode {
        app.world().get::<Window>(window).unwrap().cursor_options.grab_mode
    }

    #[test]
    fn esc_is_the_text_boxs_while_one_has_the_keys() {
        use crate::widget::{input::ControlKind, WidgetControl, WidgetFocus};
        let (mut app, window, _) = app();
        let kind = ControlKind::TextBox { look: default(), typed: Entity::PLACEHOLDER, hint: Entity::PLACEHOLDER };
        let control = WidgetControl { widget: Entity::PLACEHOLDER, hovered: false, held: false, kind };
        let text_box = app.world_mut().spawn(control).id();
        app.world_mut().insert_resource(WidgetFocus(Some(text_box)));
        key(&mut app, KeyCode::Escape, ButtonState::Pressed);
        app.update();
        assert_ne!(grab(&app, window), CursorGrabMode::None);
        key(&mut app, KeyCode::Escape, ButtonState::Released);
        app.update();
        app.world_mut().resource_mut::<WidgetFocus>().0 = None;
        key(&mut app, KeyCode::Escape, ButtonState::Pressed);
        app.update();
        assert_eq!(grab(&app, window), CursorGrabMode::None);
    }

    #[test]
    fn esc_ending_typing_in_a_box_just_drawn_again_keeps_the_mouse() {
        use crate::{
            render::Ps2ScreenCamera,
            testing::test_app_with,
            widget::{element, WidgetFocus, WidgetPart, WidgetPlugin, WidgetType},
        };
        use bevy::{
            asset::RenderAssetUsages,
            input::keyboard::{Key, KeyboardInput},
            render::{
                camera::RenderTarget,
                render_resource::{Extent3d, TextureDimension, TextureFormat},
            },
        };
        let mut app = test_app_with(60.0, WidgetPlugin);
        let window = app.world_mut().spawn((Window::default(), PrimaryWindow)).id();
        let size = Extent3d { width: 640, height: 480, depth_or_array_layers: 1 };
        let picture = Image::new_fill(size, TextureDimension::D2, &[0; 4], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
        let picture = app.world_mut().resource_mut::<Assets<Image>>().add(picture);
        app.world_mut().spawn((Ps2ScreenCamera, Camera { target: RenderTarget::Image(picture.into()), ..default() }));
        spawn_object(app.world_mut(), &floor());
        spawn_object(app.world_mut(), &LevelObjectData::new("Player", Transform::IDENTITY, ObjectKind::Player));
        let root = element::create_on_screen(app.world_mut(), 0);
        let name = element::add(app.world_mut(), root, WidgetType::TextBox, "Name").unwrap();
        run(&mut app, 0.2);
        let node = |app: &mut App| {
            let mut parts = app.world_mut().query::<(Entity, &WidgetPart)>();
            parts.iter(app.world()).find(|(_, p)| p.element == Some(name)).map(|(e, _)| e).unwrap()
        };
        let old = node(&mut app);
        app.world_mut().resource_mut::<WidgetFocus>().0 = Some(old);
        app.update();
        assert_ne!(grab(&app, window), CursorGrabMode::None);

        // Drawn again; the next frame Esc ends the typing and is the box's alone.
        element::set_colour(app.world_mut(), name, Color::srgb(1.0, 0.0, 0.0));
        app.update();
        assert_ne!(node(&mut app), old, "drawn again");
        app.world_mut().send_event(KeyboardInput {
            key_code: KeyCode::Escape,
            logical_key: Key::Escape,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();
        assert_eq!(app.world().resource::<WidgetFocus>().0, None, "the typing ended");
        assert_ne!(grab(&app, window), CursorGrabMode::None, "the mouse kept");
    }

    #[test]
    fn esc_frees_the_mouse_and_a_click_takes_it_back() {
        let (mut app, window, _) = app();
        bind_look(&mut app);
        assert_ne!(grab(&app, window), CursorGrabMode::None);
        key(&mut app, KeyCode::Escape, ButtonState::Pressed);
        app.update();
        assert_eq!(grab(&app, window), CursorGrabMode::None);
        app.world_mut().send_event(MouseMotion { delta: Vec2::X * 50.0 });
        app.update();
        assert_eq!(look(&app), Vec3::ZERO);

        let click = bevy::input::mouse::MouseButtonInput {
            button: MouseButton::Left,
            state: ButtonState::Pressed,
            window,
        };
        app.world_mut().send_event(click);
        app.update();
        assert_ne!(grab(&app, window), CursorGrabMode::None);
        app.world_mut().send_event(MouseMotion { delta: Vec2::X * 50.0 });
        app.update();
        assert_eq!(look(&app), Vec3::X * 50.0, "the mouse's movement is the game's again");

        stop(&mut app);
        assert!(app.world().get::<Window>(window).unwrap().cursor_options.visible);
    }

    fn cursor(app: &App, window: Entity) -> (CursorGrabMode, bool) {
        let options = &app.world().get::<Window>(window).unwrap().cursor_options;
        (options.grab_mode, options.visible)
    }

    fn click(app: &mut App, window: Entity) {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            app.world_mut().send_event(MouseButtonInput { button: MouseButton::Left, state, window });
            app.update();
        }
    }

    fn keys(app: &App) -> &ButtonInput<KeyCode> {
        app.world().resource::<ButtonInput<KeyCode>>()
    }

    #[test]
    fn input_modes_share_the_mouse_and_keys() {
        let (mut app, window, _) = app();
        bind_look(&mut app);
        assert_eq!(app.world().resource::<PlayerInput>().mode, InputMode::Game);
        assert_eq!(cursor(&app, window).1, false);

        // Widgets only: the mouse free (its cursor as asked), clicks and Esc
        // don't take it, the player doesn't look and the game reads no keys.
        set_input_mode(app.world_mut(), InputMode::Widgets);
        app.world_mut().resource_mut::<PlayerInput>().show_mouse_cursor = true;
        app.update();
        assert_eq!(cursor(&app, window), (CursorGrabMode::None, true));
        click(&mut app, window);
        key(&mut app, KeyCode::Escape, ButtonState::Pressed);
        app.update();
        key(&mut app, KeyCode::Escape, ButtonState::Released);
        assert_eq!(cursor(&app, window), (CursorGrabMode::None, true));
        key(&mut app, KeyCode::KeyW, ButtonState::Pressed);
        app.world_mut().send_event(MouseMotion { delta: Vec2::X * 50.0 });
        app.update();
        assert_eq!(look(&app), Vec3::ZERO, "the mouse turns nothing");
        run(&mut app, 0.3);
        assert!(!crate::input_actions::game_reads_keys(app.world()), "the game reads no keys");
        app.world_mut().resource_mut::<PlayerInput>().show_mouse_cursor = false;
        app.update();
        assert_eq!(cursor(&app, window), (CursorGrabMode::None, false), "the cursor hidden, the mouse still free");

        // The game and widgets: the keys are the game's again, but a W held
        // through the change stays up, the keyboard's repeat too, until pressed again.
        set_input_mode(app.world_mut(), InputMode::GameAndWidgets);
        assert!(!keys(&app).pressed(KeyCode::KeyW));
        app.world_mut().send_event(KeyboardInput {
            key_code: KeyCode::KeyW,
            logical_key: bevy::input::keyboard::Key::Character("w".into()),
            state: ButtonState::Pressed,
            text: None,
            repeat: true,
            window,
        });
        app.update();
        assert!(!keys(&app).pressed(KeyCode::KeyW), "repeating doesn't bring it back");
        key(&mut app, KeyCode::KeyW, ButtonState::Released);
        app.update();
        assert!(!keys(&app).just_released(KeyCode::KeyW));
        key(&mut app, KeyCode::KeyW, ButtonState::Pressed);
        run(&mut app, 0.3);
        assert!(keys(&app).pressed(KeyCode::KeyW), "held");
        assert!(crate::input_actions::game_reads_keys(app.world()));
        assert_eq!(cursor(&app, window).0, CursorGrabMode::None, "the mouse still free");
        click(&mut app, window);
        assert_eq!(cursor(&app, window).0, CursorGrabMode::None, "and a click doesn't take it");

        // The game's mode takes the mouse again; Stop goes back to it.
        set_input_mode(app.world_mut(), InputMode::Widgets);
        stop(&mut app);
        assert_eq!(*app.world().resource::<PlayerInput>(), PlayerInput::default());
    }

    #[test]
    fn game_mode_takes_the_mouse_back() {
        let (mut app, window, _) = app();
        set_input_mode(app.world_mut(), InputMode::GameAndWidgets);
        app.update();
        assert_eq!(cursor(&app, window).0, CursorGrabMode::None);
        set_input_mode(app.world_mut(), InputMode::Game);
        app.update();
        assert_ne!(cursor(&app, window).0, CursorGrabMode::None);
        assert!(app.world().resource::<MouseCaptured>().0);
    }

    #[test]
    fn keys_held_when_typing_ends_stay_up_and_typing_turns_nothing() {
        use crate::widget::{input::ControlKind, WidgetControl, WidgetFocus};
        let (mut app, _, _) = app();
        bind_look(&mut app);
        let kind = ControlKind::TextBox { look: default(), typed: Entity::PLACEHOLDER, hint: Entity::PLACEHOLDER };
        let control = WidgetControl { widget: Entity::PLACEHOLDER, hovered: false, held: false, kind };
        let text_box = app.world_mut().spawn(control).id();
        app.world_mut().insert_resource(WidgetFocus(Some(text_box)));
        app.update();
        app.world_mut().send_event(MouseMotion { delta: Vec2::X * 50.0 });
        app.update();
        assert_eq!(look(&app), Vec3::ZERO, "the view stays still while typing");
        // The W of a word, still held as the typing ends.
        key(&mut app, KeyCode::KeyW, ButtonState::Pressed);
        app.update();
        app.world_mut().resource_mut::<WidgetFocus>().0 = None;
        run(&mut app, 0.3);
        assert!(!keys(&app).pressed(KeyCode::KeyW), "doesn't walk on");
    }

    #[test]
    fn the_view_is_at_the_eyes_or_on_its_arm_behind_them() {
        let (mut app, _, player) = app();
        let camera = app.world_mut().spawn(crate::testing::player_camera()).id();
        app.update();
        let view = |app: &App| *app.world().get::<Transform>(camera).unwrap();
        let eyes = Vec3::Y * app.world().get::<Character>(player).unwrap().eye_height;
        assert!(view(&app).translation.abs_diff_eq(eyes, 0.01), "first person: {}", view(&app).translation);

        app.world_mut().get_mut::<PlayerController>(player).unwrap().arm_length = 3.0;
        app.update();
        assert!(view(&app).translation.abs_diff_eq(eyes + Vec3::Z * 3.0, 0.01), "behind: {}", view(&app).translation);
        assert!(view(&app).forward().abs_diff_eq(Vec3::NEG_Z, 0.01), "looking the same way");
    }
}
