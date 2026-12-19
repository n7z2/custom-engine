//! Detach while playing (F8; Unreal: Eject, and Possess to go back): the editor's
//! own camera looks at the game as it goes on, or while it's paused, and what's
//! playing is selected and looked at; the player does nothing meanwhile. Back to
//! Player, on the same button and key, gives them the view, the mouse and the keys
//! again.
//!
//! The engine's part is `nos_engine::detached_view`: a camera of its own, where the
//! player's was. [`EditorCamera`] goes to that one while detached, so everything
//! that works through it does as in editing: flying, the views from above and the
//! sides, focusing, picking, the shapes of lights. Only what changes the level
//! doesn't: no gizmo, no assets dropped in, no Delete. (Properties works as ever
//! while playing: what it changes goes on Stop.)

use bevy::prelude::*;
use bevy_egui::egui;
use nos_engine::{
    actor::StopSet,
    detached_view::{detach_view, is_view_detached, return_to_player, view_detached, ViewDetached},
    pause::is_held,
    player::set_mouse_captured,
    prelude::*,
};

use crate::{
    camera::{self, EditorCamera, FreedByEditor},
    menu::MenuCommand,
    play_pause,
    shortcuts::{Command, Keymap},
    theme::{self, icons},
    ui::{EditorHidden, EditorState},
    viewport::{ShownView, ViewType, ViewportSettings},
};

/// The camera the player's view came from and the editor's own view (from above,
/// say), to go back to.
#[derive(Resource)]
struct BeforeDetach {
    player_camera: Entity,
    view: ViewType,
    ortho_height: f32,
    shown: ShownView,
}

pub fn build(app: &mut App) {
    app.add_systems(
        OnExit(EngineMode::Playing),
        // Once a camera the game destroyed is there again, and before the
        // engine's goes and the editor's is put back.
        take_back_view.after(StopSet::Revive).before(StopSet::Cleanup).before(camera::restore_editor_camera).before(crate::viewport::after_play),
    );
}

/// A run condition: the view is the editor's, while editing or detached.
pub fn view_is_the_editors(mode: Res<State<EngineMode>>, detached: Option<Res<ViewDetached>>) -> bool {
    *mode.get() == EngineMode::Editing || view_detached(detached)
}

/// The Detach button: the view to the editor, or back to the player.
pub fn detach_or_return(world: &mut World) {
    if is_view_detached(world) {
        take_back_view(world);
        if is_held(world) {
            play_pause::free_mouse(world); // the editor's still, until Resume
        }
        camera::leave_the_panels(world);
        return;
    }
    // Whatever the editor has of the mouse (Pause, Shift+F1), the game has it
    // again once it's back.
    play_pause::give_mouse_back(world);
    if std::mem::take(&mut world.get_resource_or_init::<FreedByEditor>().0) {
        set_mouse_captured(world, true);
    }
    let mut cameras = world.query_filtered::<Entity, With<EditorCamera>>();
    let player_camera = cameras.single(world).ok();
    let (Some(player_camera), Some(view)) = (player_camera, detach_view(world)) else { return };
    world.entity_mut(player_camera).remove::<EditorCamera>();
    let camera = world.get::<Transform>(view).map(EditorCamera::from_transform);
    world.entity_mut(view).insert(EditorHidden);
    if let Some(camera) = camera {
        world.entity_mut(view).insert(camera);
    }
    // From the player's eyes, with the editor's lens.
    let shown = std::mem::take(&mut *world.get_resource_or_init::<ShownView>());
    let mut settings = world.get_resource_or_init::<ViewportSettings>();
    let before = BeforeDetach { player_camera, view: settings.view, ortho_height: settings.ortho_height, shown };
    settings.view = ViewType::Perspective;
    world.insert_resource(before);
}

/// The view is the player's again; the editor's camera and view are as before
/// Detach. Nothing if it isn't detached.
fn take_back_view(world: &mut World) {
    let Some(before) = world.remove_resource::<BeforeDetach>() else { return };
    let camera = world.get::<Transform>(before.player_camera).map(EditorCamera::from_transform);
    return_to_player(world);
    if let (Some(camera), Ok(mut entity)) = (camera, world.get_entity_mut(before.player_camera)) {
        entity.insert(camera);
    }
    world.insert_resource(before.shown);
    let mut settings = world.resource_mut::<ViewportSettings>();
    (settings.view, settings.ortho_height) = (before.view, before.ortho_height);
    if let Some(mut state) = world.get_resource_mut::<EditorState>() {
        (state.pending_pick, state.pending_box) = (None, None);
    }
}

/// The sign at the top of the viewport while detached, with the key that goes back.
pub fn detached_sign(ui: &egui::Ui, picture: egui::Rect, beside: &[egui::Rect], keymap: &Keymap) -> egui::Rect {
    let keys = keymap.text(Command::Menu(MenuCommand::Detach));
    let how = if keys.is_empty() { "from the player".to_owned() } else { format!("{keys}: back to the player") };
    play_pause::sign(ui, picture, beside, (icons::DRONE, "Detached", &how), theme::ACCENT)
}

#[cfg(test)]
mod tests {
    use bevy::{
        input::{
            keyboard::{Key, KeyboardInput},
            mouse::{MouseButtonInput, MouseMotion},
            ButtonState,
        },
        window::{CursorGrabMode, PrimaryWindow},
    };
    use nos_engine::{
        input_actions::InputActions,
        pause::{set_paused, step_frame},
        player::{is_mouse_captured, set_input_mode, InputMode, PlayerInput},
        testing::{floor, player_camera, run, test_app_with},
        widget::WidgetPlugin,
    };

    use super::*;
    use crate::{
        camera::{editor_fly_camera, restore_editor_camera, save_editor_camera, EditorCameraPose, SavedEditorCamera},
        preferences::Preferences,
        viewport::{after_play, apply_view},
    };

    const WHERE_EDITED: Vec3 = Vec3::new(5.0, 6.0, 7.0);

    /// The editor playing a level with a player, from where [`WHERE_EDITED`] was
    /// edited, and its window.
    fn editor() -> (App, Entity) {
        let mut app = test_app_with(60.0, (WidgetPlugin, camera::play_in_editor_keys, play_pause::build, build));
        app.init_resource::<EditorState>()
            .init_resource::<Preferences>()
            .init_resource::<ViewportSettings>()
            .init_resource::<EditorCameraPose>()
            .init_resource::<SavedEditorCamera>()
            .init_resource::<ShownView>()
            .add_systems(Update, (apply_view, editor_fly_camera).chain().run_if(view_is_the_editors))
            .add_systems(OnEnter(EngineMode::Playing), save_editor_camera)
            .add_systems(OnExit(EngineMode::Playing), (restore_editor_camera, after_play));
        let window = app.world_mut().spawn((Window::default(), PrimaryWindow)).id();
        app.world_mut().spawn((player_camera(), Transform::from_translation(WHERE_EDITED), EditorCamera { yaw: 0.0, pitch: 0.0 }, EditorHidden));
        spawn_object(app.world_mut(), &floor());
        spawn_object(app.world_mut(), &LevelObjectData::new("Player", Transform::IDENTITY, ObjectKind::Player));
        let mut actions = app.world_mut().resource_mut::<InputActions>();
        actions.bind_key("Game", "Walk", KeyCode::KeyW, Vec3::X);
        actions.bind_key("Game", "Help", KeyCode::F8, Vec3::X);
        actions.add_context("Game", 0, true);
        run(&mut app, 0.2);
        (app, window)
    }

    fn send(app: &mut App, key_code: KeyCode, state: ButtonState, repeat: bool) {
        let window = Entity::PLACEHOLDER;
        app.world_mut().send_event(KeyboardInput { key_code, logical_key: Key::Dead(None), state, text: None, repeat, window });
        app.update();
    }

    /// A key pressed, held long enough to repeat, and let go of.
    fn tap(app: &mut App, key: KeyCode) {
        send(app, key, ButtonState::Pressed, false);
        assert!(!app.world().resource::<InputActions>().state("Help").down, "F8 isn't the game's");
        send(app, key, ButtonState::Pressed, true);
        send(app, key, ButtonState::Released, false);
    }

    fn right_button(app: &mut App, state: ButtonState) {
        app.world_mut().send_event(MouseButtonInput { button: MouseButton::Right, state, window: Entity::PLACEHOLDER });
        app.update();
    }

    fn detached(app: &App) -> bool {
        is_view_detached(app.world())
    }

    /// Whether the mouse is taken, and its cursor shows.
    fn mouse(app: &App, window: Entity) -> (bool, bool) {
        let options = &app.world().get::<Window>(window).unwrap().cursor_options;
        (options.grab_mode != CursorGrabMode::None, options.visible)
    }

    /// Where the editor's camera is, and whether it's the one that draws.
    fn camera_at(app: &mut App) -> (Vec3, bool) {
        let mut cameras = app.world_mut().query_filtered::<(&Transform, &Camera), With<EditorCamera>>();
        let (at, camera) = cameras.single(app.world()).expect("one editor camera");
        (at.translation, camera.is_active)
    }

    fn players_eyes(app: &mut App) -> Vec3 {
        let mut cameras = app.world_mut().query_filtered::<&Transform, With<PlayerCamera>>();
        cameras.single(app.world()).unwrap().translation
    }

    const GAMES: (bool, bool) = (true, false);
    const EDITORS: (bool, bool) = (false, true);

    #[test]
    fn f8_flies_from_the_players_eyes_and_goes_back() {
        let (mut app, window) = editor();
        let eyes = players_eyes(&mut app);
        tap(&mut app, KeyCode::F8);
        assert!(detached(&app), "once, not at the key's repeat");
        assert_eq!(camera_at(&mut app), (eyes, true));
        assert_eq!(mouse(&app, window), EDITORS);

        // Flies with the editor's keys; the player stays.
        app.world_mut().resource_mut::<EditorState>().viewport_hovered = true;
        right_button(&mut app, ButtonState::Pressed);
        send(&mut app, KeyCode::KeyW, ButtonState::Pressed, false);
        app.world_mut().send_event(MouseMotion { delta: Vec2::X * 40.0 });
        run(&mut app, 0.5);
        std::thread::sleep(std::time::Duration::from_millis(5));
        app.update();
        let (flown, _) = camera_at(&mut app);
        assert!(flown.distance(eyes) > 0.01, "{flown}");
        assert!(!app.world().resource::<InputActions>().state("Walk").down);
        assert!(players_eyes(&mut app).distance(eyes) < 0.01);

        // Back while still flying: the player doesn't walk by it.
        send(&mut app, KeyCode::F8, ButtonState::Pressed, false);
        assert!(!detached(&app));
        run(&mut app, 0.1);
        assert!(!app.world().resource::<InputActions>().state("Walk").down);
        assert_eq!(mouse(&app, window), GAMES);
        assert!(camera_at(&mut app).0.distance(eyes) < 0.01);
    }

    #[test]
    fn it_flies_while_the_game_is_paused_or_stands_still() {
        for by_the_game in [false, true] {
            let (mut app, _) = editor();
            match by_the_game {
                true => set_paused(app.world_mut(), true),
                false => tap(&mut app, KeyCode::Pause),
            }
            tap(&mut app, KeyCode::F8);
            let (from, _) = camera_at(&mut app);
            let game_time = app.world().resource::<Time>().elapsed();
            app.world_mut().resource_mut::<EditorState>().viewport_hovered = true;
            right_button(&mut app, ButtonState::Pressed);
            send(&mut app, KeyCode::KeyW, ButtonState::Pressed, false);
            std::thread::sleep(std::time::Duration::from_millis(5));
            app.update();
            assert!(camera_at(&mut app).0.distance(from) > 0.001, "by the game: {by_the_game}");
            assert_eq!(app.world().resource::<Time>().elapsed(), game_time);
        }
    }

    /// Pause, Step, Resume and Detach in every order: the mouse is the game's only
    /// while it goes on with the player.
    #[test]
    fn pause_and_detach_in_any_order() {
        let (mut app, window) = editor();
        let (f8, pause) = (KeyCode::F8, KeyCode::Pause);
        for keys in [[f8, pause, pause, f8], [f8, pause, f8, pause], [pause, f8, pause, f8], [pause, f8, f8, pause]] {
            let (mut away, mut held) = (false, false);
            for key in keys {
                tap(&mut app, key);
                if key == f8 { away = !away } else { held = !held }
                assert_eq!((detached(&app), is_held(app.world())), (away, held), "{keys:?}");
                assert_eq!(mouse(&app, window), if away || held { EDITORS } else { GAMES }, "{keys:?} {away} {held}");
                if held {
                    step_frame(app.world_mut());
                    run(&mut app, 0.1);
                    assert_eq!(mouse(&app, window), EDITORS, "after a step");
                }
            }
            assert!(is_mouse_captured(app.world()));
        }
    }

    /// The Apartment's options menu: the game paused by itself, its keys the
    /// widgets'. Opened and closed on either side of Detach.
    #[test]
    fn with_a_menu_of_the_game_open() {
        let (mut app, window) = editor();
        let menu = |app: &mut App, open: bool| {
            set_paused(app.world_mut(), open);
            set_input_mode(app.world_mut(), if open { InputMode::Widgets } else { InputMode::Game });
            app.world_mut().resource_mut::<PlayerInput>().show_mouse_cursor = open;
            run(app, 0.1);
        };
        menu(&mut app, true);
        tap(&mut app, KeyCode::F8);
        assert_eq!(mouse(&app, window), EDITORS);
        tap(&mut app, KeyCode::F8);
        assert_eq!(mouse(&app, window), (false, true), "the menu's, its cursor shown");
        tap(&mut app, KeyCode::F8);
        menu(&mut app, false);
        assert_eq!(mouse(&app, window), EDITORS);
        tap(&mut app, KeyCode::F8);
        assert_eq!(mouse(&app, window), GAMES);
        tap(&mut app, KeyCode::F8);
        menu(&mut app, true);
        tap(&mut app, KeyCode::F8);
        assert_eq!(mouse(&app, window), (false, true));
    }

    #[test]
    fn freed_with_shift_f1_then_detached_the_mouse_goes_back_to_the_game() {
        let (mut app, window) = editor();
        send(&mut app, KeyCode::ShiftLeft, ButtonState::Pressed, false);
        tap(&mut app, KeyCode::F1);
        send(&mut app, KeyCode::ShiftLeft, ButtonState::Released, false);
        assert_eq!(mouse(&app, window), EDITORS);
        // The top bar's button, what the mouse was freed for.
        crate::menu::run(app.world_mut(), MenuCommand::Detach);
        app.update();
        assert!(detached(&app));
        crate::menu::run(app.world_mut(), MenuCommand::Detach);
        app.update();
        assert_eq!(mouse(&app, window), GAMES);
    }

    /// The game destroys the player's camera, the editor's only one, in every order
    /// with Detach: Stop gives the editor its picture again.
    #[test]
    fn a_camera_the_game_destroyed_is_the_editors_again_after_stop() {
        use bevy::ecs::entity_disabling::Disabled;
        for keys in [vec![], vec![KeyCode::F8], vec![KeyCode::F8, KeyCode::F8]] {
            let (mut app, _) = editor();
            let mut cameras = app.world_mut().query_filtered::<Entity, With<PlayerCamera>>();
            let camera = cameras.single(app.world()).unwrap();
            let mut keys = keys.into_iter();
            if let Some(key) = keys.next() {
                tap(&mut app, key);
            }
            app.world_mut().entity_mut(camera).insert(Disabled); // what `world.despawn` does
            app.update();
            let back = keys.next();
            if let Some(key) = back {
                tap(&mut app, key);
                assert!(!detached(&app));
            }
            nos_engine::testing::stop(&mut app);
            assert_eq!(camera_at(&mut app), (WHERE_EDITED, true), "back first: {back:?}");
            let mut cameras = app.world_mut().query::<&Camera>();
            assert_eq!(cameras.iter(app.world()).count(), 1);
        }
    }

    #[test]
    fn stopped_while_detached_the_editor_is_as_before_play() {
        let (mut app, window) = editor();
        // Edited from above.
        let pose = Transform::from_xyz(1.0, 2.0, 3.0);
        app.world_mut().resource_mut::<ViewportSettings>().view = ViewType::Top;
        app.insert_resource(ShownView { view: ViewType::Top, perspective_pose: Some(pose) });
        for held in [false, true] {
            if held {
                tap(&mut app, KeyCode::Pause);
            }
            tap(&mut app, KeyCode::F8);
            assert_eq!(app.world().resource::<ViewportSettings>().view, ViewType::Perspective);
            app.world_mut().resource_mut::<ViewportSettings>().view = ViewType::Front;
            app.update();
            send(&mut app, KeyCode::Escape, ButtonState::Pressed, false);
            send(&mut app, KeyCode::Escape, ButtonState::Released, false);
            assert_eq!(*app.world().resource::<State<EngineMode>>().get(), EngineMode::Editing, "Esc stops");
            assert!(!detached(&app));
            assert_eq!(camera_at(&mut app), (WHERE_EDITED, true));
            assert_eq!(app.world().resource::<ViewportSettings>().view, ViewType::Top);
            assert_eq!(*app.world().resource::<ShownView>(), ShownView { view: ViewType::Top, perspective_pose: Some(pose) });
            let mut cameras = app.world_mut().query::<&Camera>();
            assert_eq!(cameras.iter(app.world()).count(), 1);
            assert_eq!(mouse(&app, window), EDITORS);
            app.world_mut().resource_mut::<NextState<EngineMode>>().set(EngineMode::Playing);
            run(&mut app, 0.1);
            assert!(!detached(&app) && !is_held(app.world()));
            assert_eq!(mouse(&app, window), GAMES);
        }
    }
}
