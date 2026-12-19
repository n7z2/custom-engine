//! Detach while playing (F8; Unreal: Eject, and Possess to go back): the editor's
//! own camera looks at the game as it goes on, or while it's paused, and what's
//! playing is selected and looked at; the player does nothing meanwhile. Back to
//! Player, on the same button and key, gives them the view, the mouse and the keys
//! again.
//!
//! Simulate (Alt+S; Unreal: Simulate In Editor) is Play detached from the start:
//! the editor's camera stays where it was, in the view it was in, and no frame of
//! the game has the mouse or the keys ([`play`]). The player is there, as placed in
//! the level, and gets no input. Control Player, where Detach is else (F8; Unreal:
//! Possess), goes into them; from then on it's as if Play had been pressed. Stop
//! leaves the editor's camera where it was flown while simulating.
//!
//! The engine's part is `nos_engine::detached_view`: a camera of its own, where the
//! player's was. [`EditorCamera`] goes to that one while detached, so everything
//! that works through it does as in editing: flying, the views from above and the
//! sides, focusing, picking, the shapes of lights, the move, rotate and scale tools
//! (`live_move`). Only what adds to the level or takes from it doesn't: no assets
//! dropped in, no Delete, no Duplicate. (What the tools and Properties change goes on
//! Stop, unless it's kept.)

use bevy::{prelude::*, state::state::StateTransitionSteps};
use bevy_egui::egui;
use nos_engine::{
    actor::StopSet,
    detached_view::{detach_view, is_view_detached, return_to_player, view_detached, ViewDetached},
    game_window::{focus_game_window, focus_main_window, OpenGameWindow},
    pause::is_held,
    player::set_mouse_captured,
    prelude::*,
};

use crate::{
    camera::{self, EditorCamera, FreedByEditor},
    live_move,
    menu::MenuCommand,
    play_pause,
    shortcuts::{Command, Keymap},
    start_here,
    theme::{self, icons},
    ui::{EditorHidden, EditorState},
    viewport::{ShownView, ViewType, ViewportSettings},
};

/// While detached: the camera the player's view came from, to go back to.
#[derive(Resource)]
pub struct BeforeDetach {
    player_camera: Entity,
    /// The editor's own view (from above, say), to go back to too; none while
    /// simulating, which goes on in it.
    edited: Option<EditedView>,
}

struct EditedView {
    view: ViewType,
    ortho_height: f32,
    shown: ShownView,
}

/// Simulate was pressed: the play about to start is detached from its start.
#[derive(Resource)]
struct StartDetached;

pub fn build(app: &mut App) {
    app.add_systems(
        OnExit(EngineMode::Playing),
        // Once a camera the game destroyed is there again, and before the
        // engine's goes and the editor's is put back.
        take_back_view.after(StopSet::Revive).before(StopSet::Cleanup).before(camera::restore_editor_camera).before(crate::viewport::after_play),
    );
    // Once all that Play starts is done (the mouse taken, too), before the game's
    // first frame.
    app.add_systems(
        StateTransition,
        start_detached.run_if(resource_exists::<StartDetached>).after(StateTransitionSteps::EnterSchedules),
    );
}

/// Play, or with `simulate` Simulate: starts playing, from the next frame. Nothing
/// if it's playing already.
pub fn play(world: &mut World, simulate: bool) {
    if world.get_resource::<State<EngineMode>>().is_some_and(|s| *s.get() == EngineMode::Playing) {
        return;
    }
    start_here::forget_place(world);
    world.remove_resource::<OpenGameWindow>();
    if simulate {
        world.insert_resource(StartDetached);
    } else {
        world.remove_resource::<StartDetached>(); // both in one frame: the last
    }
    world.resource_mut::<NextState<EngineMode>>().set(EngineMode::Playing);
}

fn start_detached(world: &mut World) {
    world.remove_resource::<StartDetached>();
    detach(world, true);
}

/// Whether the game plays by Simulate, its player not controlled yet.
pub fn is_simulating(before: Option<Res<BeforeDetach>>) -> bool {
    before.is_some_and(|b| b.edited.is_none())
}

/// A run condition: the view is the editor's, while editing or detached.
pub fn view_is_the_editors(mode: Res<State<EngineMode>>, detached: Option<Res<ViewDetached>>) -> bool {
    *mode.get() == EngineMode::Editing || view_detached(detached)
}

/// The Detach button: the view to the editor, or back to the player (into them,
/// while simulating).
pub fn detach_or_return(world: &mut World) {
    if is_view_detached(world) {
        take_back_view(world);
        if is_held(world) {
            play_pause::free_mouse(world); // the editor's still, until Resume
        }
        camera::leave_the_panels(world);
        // Where the game plays in a window of its own, the keyboard goes with the view.
        focus_game_window(world);
        return;
    }
    detach(world, false);
    if is_view_detached(world) {
        focus_main_window(world);
    }
}

/// The view to the editor: from the player's eyes, or with `simulate`, as play
/// starts, from where the editor's camera is, in the view it's in.
fn detach(world: &mut World, simulate: bool) {
    // Whatever the editor has of the mouse (Pause, Shift+F1), the game has it
    // again once it's back.
    play_pause::give_mouse_back(world);
    if std::mem::take(&mut world.get_resource_or_init::<FreedByEditor>().0) {
        set_mouse_captured(world, true);
    }
    let mut cameras = world.query_filtered::<Entity, With<EditorCamera>>();
    let player_camera = cameras.single(world).ok();
    let (Some(player_camera), Some(view)) = (player_camera, detach_view(world)) else { return };
    let editors = world.entity_mut(player_camera).take::<EditorCamera>();
    world.entity_mut(view).insert(EditorHidden);
    if simulate {
        // As play starts the player's camera is still where the editor left it:
        // exactly there, and with its own lens again (the game's was put on).
        if let (Some(editors), Some(at)) = (editors, world.get::<Transform>(player_camera).copied()) {
            world.entity_mut(view).insert((editors, at));
        }
        world.get_resource_or_init::<ViewportSettings>().set_changed();
        world.insert_resource(BeforeDetach { player_camera, edited: None });
        return;
    }
    let camera = world.get::<Transform>(view).map(EditorCamera::from_transform);
    if let Some(camera) = camera {
        world.entity_mut(view).insert(camera);
    }
    // From the player's eyes, with the editor's lens.
    let shown = std::mem::take(&mut *world.get_resource_or_init::<ShownView>());
    let mut settings = world.get_resource_or_init::<ViewportSettings>();
    let edited = EditedView { view: settings.view, ortho_height: settings.ortho_height, shown };
    settings.view = ViewType::Perspective;
    world.insert_resource(BeforeDetach { player_camera, edited: Some(edited) });
}

/// The view is the player's again; the editor's camera and view are as before
/// Detach, or where they were left while simulating. Nothing if it isn't detached.
fn take_back_view(world: &mut World) {
    let Some(before) = world.remove_resource::<BeforeDetach>() else { return };
    live_move::end_drag(world);
    if before.edited.is_none() {
        // It's the editor's own camera that flew: Stop puts it there.
        camera::save_pose(world);
    }
    let camera = world.get::<Transform>(before.player_camera).map(EditorCamera::from_transform);
    return_to_player(world);
    if let (Some(camera), Ok(mut entity)) = (camera, world.get_entity_mut(before.player_camera)) {
        entity.insert(camera);
    }
    if let Some(edited) = before.edited {
        world.insert_resource(edited.shown);
        let mut settings = world.resource_mut::<ViewportSettings>();
        (settings.view, settings.ortho_height) = (edited.view, edited.ortho_height);
    }
    if let Some(mut state) = world.get_resource_mut::<EditorState>() {
        (state.pending_pick, state.pending_box) = (None, None);
    }
}

/// The sign at the top of the viewport while detached or simulating, with the key
/// that goes to the player.
pub fn detached_sign(ui: &egui::Ui, picture: egui::Rect, beside: &[egui::Rect], keymap: &Keymap, simulating: bool) -> egui::Rect {
    let keys = keymap.text(Command::Menu(MenuCommand::Detach));
    let (icon, what, without_keys, does) = match simulating {
        true => (icons::FLASK, "Simulating", "without the player", "control the player"),
        false => (icons::DRONE, "Detached", "from the player", "back to the player"),
    };
    let how = if keys.is_empty() { without_keys.to_owned() } else { format!("{keys}: {does}") };
    play_pause::sign(ui, picture, beside, (icon, what, &how), theme::ACCENT)
}

#[cfg(test)]
mod tests {
    use bevy::{
        input::{
            keyboard::{Key, KeyboardInput},
            mouse::{MouseButtonInput, MouseMotion},
            ButtonState,
        },
        render::camera::CameraProjection,
        window::{CursorGrabMode, PrimaryWindow},
    };
    use nos_engine::{
        actor::PlaySet,
        bake::BakeCountdown,
        input_actions::InputActions,
        level::LevelPlugin,
        pause::{set_paused, step_frame},
        player::{is_mouse_captured, set_input_mode, InputMode, PlayerInput},
        testing::{floor, player_camera, run, test_app_with},
        widget::WidgetPlugin,
    };

    use super::*;
    use crate::{
        camera::{editor_fly_camera, restore_editor_camera, save_editor_camera, EditorCameraPose, SavedEditorCamera},
        preferences::Preferences,
        viewport::{after_play, apply_view, game_projection},
    };

    const WHERE_EDITED: Vec3 = Vec3::new(5.0, 6.0, 7.0);

    /// The editor playing a level with a player, from where [`WHERE_EDITED`] was
    /// edited, and its window.
    fn editor() -> (App, Entity) {
        let mut app = test_app_with(60.0, (WidgetPlugin, LevelPlugin, camera::play_in_editor_keys, play_pause::build, build));
        app.init_resource::<EditorState>()
            .init_resource::<BakeCountdown>()
            .init_resource::<Preferences>()
            .init_resource::<ViewportSettings>()
            .init_resource::<EditorCameraPose>()
            .init_resource::<SavedEditorCamera>()
            .init_resource::<ShownView>()
            .add_systems(Update, (apply_view, editor_fly_camera).chain().run_if(view_is_the_editors))
            .add_systems(OnEnter(EngineMode::Playing), (save_editor_camera, game_projection))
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

    /// What the window's mouse and the game's keys did in each frame, and where the
    /// picture was drawn from.
    #[derive(Resource, Default)]
    struct Frames {
        taken: bool,
        walked: bool,
        drawn_from: Vec<Mat4>,
    }

    /// What the game does of its own in its first frame.
    #[derive(Resource, Clone, Copy)]
    struct AtStart(fn(&mut World));

    /// [`editor`], editing, with a game that does `at_start` as it starts.
    fn editing(at_start: fn(&mut World)) -> (App, Entity) {
        let (mut app, window) = editor();
        nos_engine::testing::stop(&mut app);
        app.insert_resource(AtStart(at_start))
            .init_resource::<Frames>()
            .add_systems(OnEnter(EngineMode::Playing), |mut commands: Commands, start: Res<AtStart>| commands.insert_resource(Starting(start.0)))
            .add_systems(
                Update,
                (|world: &mut World| {
                    let start = world.remove_resource::<Starting>().unwrap();
                    (start.0)(world);
                })
                .in_set(PlaySet::Begin)
                .run_if(resource_exists::<Starting>),
            )
            .add_systems(Last, look.run_if(in_state(EngineMode::Playing)));
        (app, window)
    }

    #[derive(Resource)]
    struct Starting(fn(&mut World));

    fn look(
        mut frames: ResMut<Frames>,
        actions: Res<InputActions>,
        windows: Query<&Window>,
        cameras: Query<(&Camera, &GlobalTransform, &Projection)>,
    ) {
        let cursor = &windows.single().unwrap().cursor_options;
        frames.taken |= cursor.grab_mode != CursorGrabMode::None || !cursor.visible;
        frames.walked |= actions.state("Walk").down;
        let (_, at, lens) = cameras.iter().find(|(c, ..)| c.is_active).expect("a camera draws");
        frames.drawn_from.push(lens.get_clip_from_view() * at.compute_matrix().inverse());
    }

    fn press(app: &mut App, command: MenuCommand) {
        crate::menu::run(app.world_mut(), command);
        app.update();
    }

    fn simulating(app: &App) -> bool {
        app.world().get_resource::<BeforeDetach>().is_some_and(|b| b.edited.is_none())
    }

    fn playing(app: &App) -> bool {
        *app.world().resource::<State<EngineMode>>().get() == EngineMode::Playing
    }

    fn view(app: &App) -> ViewType {
        app.world().resource::<ViewportSettings>().view
    }

    fn fly_to(app: &mut App, to: Vec3) {
        let mut cameras = app.world_mut().query_filtered::<&mut Transform, With<EditorCamera>>();
        cameras.single_mut(app.world_mut()).unwrap().translation = to;
        app.update();
    }

    /// Simulate: every frame is drawn from where the editor's camera was, with its
    /// lens, and the W held as it starts doesn't walk.
    #[test]
    fn simulate_stays_where_the_editors_camera_is_in_its_view() {
        for (name, fov) in [(ViewType::Perspective, 90.0), (ViewType::Top, 60.0), (ViewType::Left, 60.0)] {
            let (mut app, window) = editing(|_| {});
            let mut settings = app.world_mut().resource_mut::<ViewportSettings>();
            (settings.view, settings.fov, settings.ortho_height) = (name, fov, 12.0);
            app.update();
            let mut cameras = app.world_mut().query_filtered::<(&Transform, &Projection), With<EditorCamera>>();
            let (at, lens) = cameras.single(app.world()).map(|(t, p)| (*t, p.get_clip_from_view())).unwrap();
            let drawn = lens * at.compute_matrix().inverse();
            send(&mut app, KeyCode::KeyW, ButtonState::Pressed, false);
            press(&mut app, MenuCommand::Simulate);
            assert!(playing(&app) && simulating(&app) && detached(&app));
            let eyes = players_eyes(&mut app);
            send(&mut app, KeyCode::KeyW, ButtonState::Pressed, true);
            run(&mut app, 0.5);
            let frames = app.world().resource::<Frames>();
            assert!(!frames.taken && !frames.walked, "{name:?}");
            assert!(frames.drawn_from.len() > 30);
            for (i, from) in frames.drawn_from.iter().enumerate() {
                assert!(from.abs_diff_eq(drawn, 1e-5), "{name:?}, frame {i}: {from} not {drawn}");
            }
            assert_eq!((camera_at(&mut app), view(&app)), ((at.translation, true), name));
            assert_eq!(mouse(&app, window), EDITORS);
            assert!(players_eyes(&mut app).distance(eyes) < 0.1 && eyes.distance(at.translation) > 1.0, "the player stands in the level");
        }
    }

    /// Whatever a game takes as it starts, the mouse and the keys stay the editor's
    /// from the first frame, and Control Player gives them as it asked.
    #[test]
    fn a_game_starting_takes_nothing_while_simulated() {
        use bevy::render::camera::RenderTarget;
        use nos_engine::widget::{Element, ElementKind, ShownWidget, TextBoxLook, Widget, WidgetFocus, WidgetPart};
        let starts: [(&str, fn(&mut World), (bool, bool)); 5] = [
            ("takes the mouse", |world| set_mouse_captured(world, true), GAMES),
            ("frees it", |world| set_mouse_captured(world, false), EDITORS),
            (
                "a menu, paused",
                |world| {
                    set_paused(world, true);
                    set_input_mode(world, InputMode::Widgets);
                    world.resource_mut::<PlayerInput>().show_mouse_cursor = true;
                },
                EDITORS,
            ),
            ("a hidden cursor", |world| set_input_mode(world, InputMode::GameAndWidgets), (false, false)),
            (
                "types a name",
                |world| {
                    let mut parts = world.query::<(Entity, &WidgetPart)>();
                    let name = parts.iter(world).find(|(_, p)| p.name == "Name").map(|(e, _)| e);
                    world.resource_mut::<WidgetFocus>().0 = Some(name.expect("the box"));
                },
                GAMES,
            ),
        ];
        for (what, start, asked) in starts {
            let (mut app, window) = editing(start);
            let picture = app.world_mut().resource_mut::<Assets<Image>>().add(Image::default());
            let camera = app.world_mut().spawn(Camera { target: RenderTarget::Image(picture.into()), is_active: false, ..default() }).id();
            let root = Element::new("Root", ElementKind::Canvas)
                .with_children([Element::new("Name", ElementKind::TextBox(TextBoxLook::default()))]);
            app.world_mut().spawn(ShownWidget { widget: Widget { root, ..default() }, camera });
            app.update();
            press(&mut app, MenuCommand::Simulate);
            app.update();
            assert_eq!(app.world().resource::<WidgetFocus>().0, None, "{what}");
            app.world_mut().resource_mut::<EditorState>().viewport_hovered = true;
            run(&mut app, 0.1);
            assert!(!app.world().resource::<Frames>().taken, "{what}");
            tap(&mut app, KeyCode::F8);
            assert!(!detached(&app), "{what}: F8 is read");
            assert_eq!(mouse(&app, window), asked, "{what}");
        }
    }

    /// F8, Pause and Stop in every order, beside the game's own pause: the mouse is
    /// the game's only while it goes on with the player, and Stop leaves the editor's
    /// camera where it was flown while simulating.
    #[test]
    fn simulate_in_any_order_with_f8_pause_and_stop() {
        const FLOWN: Vec3 = Vec3::new(-4.0, 9.0, 2.0);
        const LATER: Vec3 = Vec3::new(1.0, 20.0, 1.0);
        let (f8, pause) = (KeyCode::F8, KeyCode::Pause);
        let orders: [&[KeyCode]; 8] = [&[], &[f8], &[f8, f8], &[pause], &[pause, f8], &[f8, pause, f8], &[pause, f8, f8, pause], &[f8, f8, f8]];
        for by_the_game in [false, true] {
            let (mut app, window) = editing(if by_the_game { |world| set_paused(world, true) } else { |_| {} });
            for keys in orders {
                press(&mut app, MenuCommand::Simulate);
                fly_to(&mut app, FLOWN);
                app.world_mut().resource_mut::<ViewportSettings>().view = ViewType::Top;
                app.update();
                let (top, _) = camera_at(&mut app);
                let (mut away, mut held, mut first) = (true, false, true);
                for key in keys {
                    tap(&mut app, *key);
                    if *key == f8 { (away, first) = (!away, false) } else { held = !held }
                    let eyes = players_eyes(&mut app);
                    assert_eq!((detached(&app), is_held(app.world()), simulating(&app)), (away, held, first), "{keys:?}");
                    assert_eq!(mouse(&app, window), if away || held { EDITORS } else { GAMES }, "{keys:?}");
                    if !first && *key == f8 {
                        assert!(camera_at(&mut app).0.distance(eyes) < 0.01, "{keys:?}: at the player's eyes");
                    }
                    if away && !first {
                        fly_to(&mut app, LATER); // as Detach: not kept
                    }
                }
                press(&mut app, MenuCommand::Stop);
                assert!(!playing(&app) && !detached(&app) && !simulating(&app) && !is_held(app.world()));
                assert_eq!((camera_at(&mut app), view(&app)), ((top, true), ViewType::Top), "{keys:?}");
                assert_eq!(mouse(&app, window), EDITORS);
                let mut cameras = app.world_mut().query::<&Camera>();
                assert_eq!(cameras.iter(app.world()).count(), 1);
                // Back in perspective where it was flown before the view from above.
                app.world_mut().resource_mut::<ViewportSettings>().view = ViewType::Perspective;
                app.update();
                assert_eq!(camera_at(&mut app).0, FLOWN, "{keys:?}");
                // Play after it is Play.
                press(&mut app, MenuCommand::Play);
                assert!(playing(&app) && !detached(&app), "{keys:?}");
                assert_eq!(mouse(&app, window), GAMES);
                press(&mut app, MenuCommand::Stop);
                assert_eq!(camera_at(&mut app), (FLOWN, true), "Play leaves it");
            }
        }
    }

    #[test]
    fn simulate_while_playing_or_pressed_with_play() {
        let (mut app, window) = editing(|_| {});
        press(&mut app, MenuCommand::Play);
        press(&mut app, MenuCommand::Simulate);
        run(&mut app, 0.1);
        assert!(playing(&app) && !detached(&app), "nothing while playing");
        assert_eq!(mouse(&app, window), GAMES);
        press(&mut app, MenuCommand::Stop);
        press(&mut app, MenuCommand::Play);
        assert!(!detached(&app), "nor the next time");
        press(&mut app, MenuCommand::Stop);
        // Both in one frame: the last.
        crate::menu::run(app.world_mut(), MenuCommand::Simulate);
        press(&mut app, MenuCommand::Play);
        assert!(playing(&app) && !detached(&app));
        press(&mut app, MenuCommand::Stop);
        crate::menu::run(app.world_mut(), MenuCommand::Play);
        press(&mut app, MenuCommand::Simulate);
        assert!(simulating(&app));
        press(&mut app, MenuCommand::Simulate);
        assert!(simulating(&app) && playing(&app));
    }

    /// A level opened as Simulate is pressed, and another while it simulates (the
    /// game's next level): the view stays the editor's.
    #[test]
    fn a_level_opened_meanwhile_keeps_the_view() {
        let (mut app, window) = editing(|_| {});
        let level = |name: &str| {
            let mut level = Level::empty(name);
            level.objects = vec![floor(), LevelObjectData::new("Player", Transform::from_xyz(3.0, 0.0, 0.0), ObjectKind::Player)];
            level
        };
        app.world_mut().send_event(LevelCommand::Replace(level("One").into()));
        press(&mut app, MenuCommand::Simulate);
        for next in ["One", "Two"] {
            run(&mut app, 0.2);
            assert_eq!(app.world().resource::<CurrentLevel>().name, next);
            assert!(simulating(&app) && !app.world().resource::<Frames>().taken);
            assert_eq!(camera_at(&mut app), (WHERE_EDITED, true));
            app.world_mut().send_event(LevelCommand::Replace(level("Two").into()));
        }
        tap(&mut app, KeyCode::F8);
        assert_eq!(mouse(&app, window), GAMES);
        assert!((camera_at(&mut app).0.x - 3.0).abs() < 0.1, "the new level's player");
        press(&mut app, MenuCommand::Stop);
        assert_eq!(camera_at(&mut app), (WHERE_EDITED, true));
    }
}
