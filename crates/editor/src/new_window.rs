//! In a New Window, the third of Play's options ([`PlayIn`](crate::own_program::PlayIn);
//! Unreal: New Editor Window): the editor plays the level itself, as in its viewport,
//! but the game's picture, mouse and keys have a window of their own.
//!
//! The window is the engine's (`nos_engine::game_window`). Here: how big it is and
//! where, the sign in the viewport, and what the editor gives up as it goes from the
//! one window to the other. Mouse and keys are the game's while its window has the
//! focus and the editor's while the editor's has; the keys the editor has while
//! playing are in [`camera`], as for the viewport.
//!
//! The viewport shows the same picture meanwhile, small enough to fit, to look at
//! beside the panels: nothing is drawn twice. (Unreal's goes on showing the level as
//! it's edited, another world than the game's; here there's the one.) Detached, the
//! editor's camera looks from the viewport as ever, and the game's window shows that.

use bevy::{
    ecs::system::SystemState,
    prelude::*,
    window::{Monitor, PrimaryMonitor, PrimaryWindow, WindowFocused},
};
use bevy_egui::{egui, EguiManagedTextures};
use nos_engine::{
    game_window::{GameWindow, GameWindowSet, OpenGameWindow, OwnWindow},
    project::ProjectSettings,
    settings::{fit_window, UserSettings},
};

use crate::{
    camera,
    menu::MenuCommand,
    play_pause,
    shortcuts::{Command, Keymap},
    theme::{self, icons},
    viewport::game_shape,
};

pub fn build(app: &mut App) {
    app.add_event::<WindowFocused>()
        .add_systems(PreUpdate, leave_the_panels.run_if(resource_exists::<OwnWindow>).after(GameWindowSet))
        .add_systems(Update, forget_egui);
}

/// The play that's about to start is in a window of the game's own.
pub fn open(world: &mut World) {
    let title = world.get_resource::<ProjectSettings>().map_or_else(|| "Game".to_owned(), ProjectSettings::name);
    let main = {
        let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
        windows.iter(world).next().and_then(|window| match window.position {
            WindowPosition::At(at) => Some(at + window.physical_size().as_ivec2() / 2),
            _ => None,
        })
    };
    let mut monitors = world.query::<(&Monitor, Has<PrimaryMonitor>)>();
    let monitors: Vec<(IRect, bool)> = monitors
        .iter(world)
        .map(|(m, main)| (IRect::from_corners(m.physical_position, m.physical_position + m.physical_size().as_ivec2()), main))
        .collect();
    let monitor = monitor_of(main, &monitors);
    let screen = world.get_resource::<UserSettings>().map(|s| s.applied().clone()).unwrap_or_default();
    let desktop = monitor.map_or(UVec2::ZERO, |monitor| monitor.size().as_uvec2());
    let (size, position) = place(game_shape(&screen, desktop), monitor);
    world.insert_resource(OpenGameWindow { title, size, position });
}

/// The monitor `point` (the middle of the editor's window) is on, else the main one.
fn monitor_of(point: Option<IVec2>, monitors: &[(IRect, bool)]) -> Option<IRect> {
    let on = point.and_then(|point| monitors.iter().find(|(area, _)| area.contains(point)));
    on.or_else(|| monitors.iter().find(|(_, main)| *main)).map(|(area, _)| *area)
}

/// How high a window's title bar is at most, in pixels.
const TITLE_BAR: i32 = 60;

/// A window for a game of `size` pixels: as big as it is, or smaller where it
/// wouldn't fit on the monitor with its title bar, in the middle of it.
fn place(size: UVec2, monitor: Option<IRect>) -> (UVec2, Option<IVec2>) {
    let Some(monitor) = monitor else { return (size, None) };
    let room = (monitor.size() - IVec2::new(0, TITLE_BAR)).max(IVec2::ONE).as_uvec2();
    let size = fit_window(size, room);
    let corner = monitor.min + ((monitor.size() - size.as_ivec2()) / 2 - IVec2::new(0, TITLE_BAR / 2)).max(IVec2::ZERO);
    (size, Some(corner))
}

/// The keyboard went to the game's window: what was being typed in a panel is done
/// with, as when another field is clicked, and no key typed into the game goes there.
fn leave_the_panels(world: &mut World, focus: &mut SystemState<EventReader<WindowFocused>>) {
    let Some(game) = world.get_resource::<OwnWindow>().map(OwnWindow::window) else { return };
    if focus.get_mut(world).read().any(|event| event.window == game && event.focused) {
        camera::leave_the_panels(world);
    }
}

/// egui draws in every window and keeps a closed one's fonts for good.
fn forget_egui(mut closed: RemovedComponents<GameWindow>, textures: Option<ResMut<EguiManagedTextures>>) {
    let Some(mut textures) = textures else { return };
    for closed in closed.read() {
        textures.retain(|(window, _), _| *window != closed);
    }
}

/// The sign at the top of the viewport while the game plays in its own window, with
/// the key that has the viewport look around in it.
pub fn window_sign(ui: &egui::Ui, picture: egui::Rect, beside: &[egui::Rect], keymap: &Keymap) -> egui::Rect {
    let keys = keymap.text(Command::Menu(MenuCommand::Detach));
    let how = if keys.is_empty() { "of its own".to_owned() } else { format!("{keys}: detach from the player") };
    play_pause::sign(ui, picture, beside, (icons::APP_WINDOW, "Playing in a window", &how), theme::ACCENT)
}

#[cfg(test)]
mod tests {
    use bevy::{
        input::{
            keyboard::{Key, KeyboardInput},
            mouse::MouseButtonInput,
            ButtonState,
        },
        window::{CursorGrabMode, WindowCloseRequested, WindowCreated},
    };
    use nos_engine::{
        detached_view::is_view_detached,
        game_window::own_window,
        input_actions::InputActions,
        pause::is_held,
        player::is_mouse_captured,
        prelude::*,
        testing::run,
    };

    use super::*;
    use crate::{
        keep::tests::{editor, find, select, x},
        menu,
        own_program::{self, PlayIn},
        preferences::Preferences,
        ui::{leave_level, EditorState},
    };

    /// The editor with Play's options at In a New Window, its game walking on W and
    /// asking for help with F1, F8, K and Esc.
    struct Editor {
        app: App,
        main: Entity,
    }

    impl Editor {
        fn new() -> Self {
            let mut app = editor();
            build(&mut app);
            app.add_systems(Update, leave_level);
            app.world_mut().resource_mut::<Preferences>().play_in = PlayIn::NewWindow;
            let mut actions = app.world_mut().resource_mut::<InputActions>();
            actions.bind_key("Game", "Walk", KeyCode::KeyW, Vec3::X);
            for key in [KeyCode::F1, KeyCode::F8, KeyCode::KeyK, KeyCode::Escape] {
                actions.bind_key("Game", "Help", key, Vec3::X);
            }
            actions.bind_key("Game", "Fire", MouseButton::Left, Vec3::X);
            actions.add_context("Game", 0, true);
            let main = app.world_mut().query_filtered::<Entity, With<PrimaryWindow>>().single(app.world()).unwrap();
            Self { app, main }
        }

        fn playing(&self) -> bool {
            *self.app.world().resource::<State<EngineMode>>().get() == EngineMode::Playing
        }

        fn window(&self) -> Option<Entity> {
            own_window(self.app.world()).map(OwnWindow::window)
        }

        /// The Play button, and the window made.
        fn play(&mut self) -> Entity {
            own_program::play(self.app.world_mut(), None);
            self.app.update();
            let window = self.window().expect("a window");
            self.app.world_mut().send_event(WindowCreated { window });
            self.app.update();
            assert!(!self.taken(window), "not before it has the focus");
            self.focus(window);
            window
        }

        fn focus(&mut self, window: Entity) {
            let other = if window == self.main { self.window().unwrap() } else { self.main };
            for (window, focused) in [(other, false), (window, true)] {
                self.app.world_mut().get_mut::<Window>(window).unwrap().focused = focused;
                self.app.world_mut().send_event(WindowFocused { window, focused });
            }
            self.app.update();
        }

        fn key(&mut self, key_code: KeyCode, state: ButtonState) {
            let window = Entity::PLACEHOLDER;
            self.app.world_mut().send_event(KeyboardInput { key_code, logical_key: Key::Dead(None), state, text: None, repeat: false, window });
            self.app.update();
        }

        /// A key pressed and let go of; gives whether the game saw it.
        fn tap(&mut self, key: KeyCode) -> bool {
            self.key(key, ButtonState::Pressed);
            let seen = self.app.world().resource::<InputActions>().state("Help").down;
            self.key(key, ButtonState::Released);
            seen
        }

        fn click(&mut self, window: Entity) -> bool {
            let send = |app: &mut App, state| {
                app.world_mut().send_event(MouseButtonInput { button: MouseButton::Left, state, window });
                app.update();
                app.world().resource::<InputActions>().state("Fire").down
            };
            let seen = send(&mut self.app, ButtonState::Pressed);
            send(&mut self.app, ButtonState::Released);
            seen
        }

        fn taken(&self, window: Entity) -> bool {
            self.app.world().get::<Window>(window).unwrap().cursor_options.grab_mode != CursorGrabMode::None
        }
    }

    #[test]
    fn play_and_start_here_open_it_and_simulate_doesnt() {
        let mut e = Editor::new();
        let window = e.play();
        assert!(e.playing() && e.taken(window) && !e.taken(e.main));
        menu::run(e.app.world_mut(), MenuCommand::Stop);
        run(&mut e.app, 0.1);
        assert!(e.window().is_none() && e.app.world().get_entity(window).is_err());

        menu::run(e.app.world_mut(), MenuCommand::Simulate);
        e.app.update();
        assert!(e.playing() && e.window().is_none(), "in the viewport");
        menu::run(e.app.world_mut(), MenuCommand::Stop);
        e.app.update();

        // Play and, in the same frame, Simulate: the last.
        own_program::play(e.app.world_mut(), None);
        menu::run(e.app.world_mut(), MenuCommand::Simulate);
        e.app.update();
        assert!(e.playing() && e.window().is_none());
        menu::run(e.app.world_mut(), MenuCommand::Stop);
        e.app.update();

        own_program::play(e.app.world_mut(), Some(Transform::from_xyz(1.0, 0.0, 1.0)));
        e.app.update();
        assert!(e.playing() && e.window().is_some());
    }

    #[test]
    fn the_editors_keys_work_in_either_window_and_the_rest_in_one() {
        let mut e = Editor::new();
        let game = e.play();
        for window in [game, e.main] {
            e.focus(window);
            assert!(!e.tap(KeyCode::Pause) && is_held(e.app.world()));
            e.tap(KeyCode::Pause);
            assert!(!is_held(e.app.world()));
            assert!(!e.tap(KeyCode::F8) && is_view_detached(e.app.world()));
            e.tap(KeyCode::F8);
            assert!(!is_view_detached(e.app.world()));
        }
        // In the editor's window no key and no click is the game's, and K keeps.
        e.focus(e.main);
        select(&mut e.app, &["Wall"]);
        assert!(!e.tap(KeyCode::KeyK) && !e.tap(KeyCode::F1) && !e.click(e.main));
        let wall = find(&mut e.app, "Wall");
        e.app.world_mut().get_mut::<Transform>(wall).unwrap().translation.x = 7.0;
        e.tap(KeyCode::KeyK);
        // In the game's, K is the game's.
        e.focus(game);
        e.app.world_mut().get_mut::<Transform>(wall).unwrap().translation.x = 20.0;
        assert!(e.tap(KeyCode::KeyK) && e.tap(KeyCode::F1));
        assert!(!e.tap(KeyCode::Escape), "Stop's");
        e.app.update();
        assert!(!e.playing());
        assert_eq!(x(&mut e.app, "Wall"), 7.0, "as it was kept in the editor's window");
    }

    /// A field of a panel is typed in, or a menu is open: keys pressed in the game's
    /// window aren't theirs, nor the other way round.
    #[test]
    fn typing_in_a_panel_stays_in_the_editors_window() {
        let mut e = Editor::new();
        let game = e.play();
        e.focus(e.main);
        e.app.world_mut().resource_mut::<EditorState>().typing = true;
        assert!(!e.tap(KeyCode::Escape) && e.playing(), "it ends the typing");
        e.key(KeyCode::KeyW, ButtonState::Pressed);
        assert!(!e.app.world().resource::<InputActions>().state("Walk").down);
        e.key(KeyCode::KeyW, ButtonState::Released);
        // Still said to be, as the game's window is clicked.
        e.focus(game);
        e.tap(KeyCode::Escape);
        e.app.update();
        assert!(!e.playing());
    }

    #[test]
    fn the_mouse_is_freed_and_taken_in_the_games_window() {
        let mut e = Editor::new();
        let game = e.play();
        e.key(KeyCode::ShiftLeft, ButtonState::Pressed);
        assert!(!e.tap(KeyCode::F1));
        e.key(KeyCode::ShiftLeft, ButtonState::Released);
        assert!(!e.taken(game) && !is_mouse_captured(e.app.world()));
        // Over the copy in the viewport, a click isn't the game's.
        e.focus(e.main);
        e.app.world_mut().resource_mut::<EditorState>().viewport_hovered = true;
        assert!(!e.click(e.main) && !e.taken(game) && !e.taken(e.main));
        e.focus(game);
        assert!(e.click(game) && e.taken(game));

        // Paused in its window the mouse is free, as to click Step; Resume pressed in
        // the editor's leaves it so until the game's is clicked.
        e.tap(KeyCode::Pause);
        assert!(!e.taken(game));
        e.focus(e.main);
        menu::run(e.app.world_mut(), MenuCommand::Pause);
        e.app.update();
        assert!(!is_held(e.app.world()) && !e.taken(game) && !e.taken(e.main));
        e.focus(game);
        e.click(game);
        assert!(e.taken(game));
    }

    /// Detach gives the editor's window the focus, if it could; Back to Player takes
    /// the mouse in the middle of the game's window, not over the button pressed.
    #[test]
    fn the_focus_goes_with_the_view() {
        let mut e = Editor::new();
        let game = e.play();
        let focused = |e: &Editor| e.app.world().get::<Window>(e.main).unwrap().focused;
        menu::run(e.app.world_mut(), MenuCommand::Detach);
        run(&mut e.app, 0.1);
        assert!(is_view_detached(e.app.world()) && focused(&e) && !e.taken(game));
        e.focus(e.main);
        e.app.world_mut().get_mut::<Window>(game).unwrap().set_physical_cursor_position(None);
        menu::run(e.app.world_mut(), MenuCommand::Detach);
        assert!(!e.taken(game), "once it has the focus");
        e.focus(game);
        let window = e.app.world().get::<Window>(game).unwrap();
        assert_eq!(window.physical_cursor_position(), Some(window.physical_size().as_vec2() / 2.0));
        assert!(e.taken(game));

        // Nothing to detach from: the game keeps the keys.
        let camera = e.app.world_mut().query_filtered::<Entity, With<PlayerCamera>>().single(e.app.world()).unwrap();
        e.app.world_mut().get_mut::<Camera>(camera).unwrap().is_active = false;
        menu::run(e.app.world_mut(), MenuCommand::Detach);
        run(&mut e.app, 0.1);
        assert!(!is_view_detached(e.app.world()) && !focused(&e));
    }

    #[test]
    fn its_x_is_stop_and_the_editors_closes_both() {
        let mut e = Editor::new();
        for how in ["as it is", "paused", "detached"] {
            let game = e.play();
            match how {
                "paused" => menu::run(e.app.world_mut(), MenuCommand::Pause),
                "detached" => menu::run(e.app.world_mut(), MenuCommand::Detach),
                _ => {}
            }
            e.app.update();
            e.app.world_mut().send_event(WindowCloseRequested { window: game });
            run(&mut e.app, 0.1);
            assert!(!e.playing() && e.window().is_none(), "{how}");
            assert!(e.app.world().get_entity(game).is_err(), "{how}");
            let world = e.app.world();
            assert!(!is_held(world) && !is_view_detached(world) && !e.taken(e.main), "{how}");
            assert!(world.resource::<EditorState>().leaving.is_none(), "{how}: the editor stays");
        }
        e.play();
        e.app.world_mut().send_event(WindowCloseRequested { window: e.main });
        e.app.update();
        e.app.update();
        assert!(!e.playing() && e.window().is_none());
        assert!(e.app.world().resource::<EditorState>().leaving.is_some(), "it closes, asking about what's unsaved");
    }

    #[test]
    fn it_opens_in_the_middle_of_the_editors_monitor_and_fits_on_it() {
        let (left, right) = (IRect::new(-2560, 0, 0, 1440), IRect::new(0, 0, 1920, 1080));
        let monitors = [(right, true), (left, false)];
        assert_eq!(monitor_of(Some(IVec2::new(-500, 700)), &monitors), Some(left));
        assert_eq!(monitor_of(Some(IVec2::new(9000, 0)), &monitors), Some(right), "off them all: the main one");
        assert_eq!(monitor_of(None, &[]), None);

        let (size, at) = place(UVec2::new(1280, 720), Some(left));
        assert_eq!((size, at), (UVec2::new(1280, 720), Some(IVec2::new(-1920, 330))));
        for size in [UVec2::new(1920, 1080), UVec2::new(3840, 2160), UVec2::new(1024, 4000)] {
            let (fits, at) = place(size, Some(right));
            let (at, shape) = (at.unwrap(), |s: UVec2| s.x as f32 / s.y as f32);
            assert!(at.cmpge(IVec2::ZERO).all() && (at + fits.as_ivec2()).cmple(IVec2::new(1920, 1080 - TITLE_BAR / 2)).all(), "{size}: {fits} at {at}");
            assert!((shape(fits) - shape(size)).abs() < 0.01, "{size}: {fits}");
        }
        assert_eq!(place(UVec2::new(1280, 720), None), (UVec2::new(1280, 720), None));
    }
}
