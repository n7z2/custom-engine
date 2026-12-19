//! In a New Window, the third of Play's options ([`PlayIn`](crate::own_program::PlayIn);
//! Unreal: New Editor Window): the editor plays the level itself, as in its viewport,
//! but the game's picture, mouse and keys have a window of their own.
//!
//! The window is the engine's (`nos_engine::game_window`). Here: how big it is and
//! where (as the person left the last one, [`KeptWindow`]), the sign in the viewport,
//! and what the editor gives up as it goes from the one window to the other. Mouse and
//! keys are the game's while its window has the focus and the editor's while the
//! editor's has; the keys the editor has while playing are in [`camera`], as for the
//! viewport.
//!
//! The viewport shows the same picture meanwhile, small enough to fit, to look at
//! beside the panels: nothing is drawn twice. (Unreal's goes on showing the level as
//! it's edited, another world than the game's; here there's the one.) Detached, the
//! editor's camera looks from the viewport as ever, and the game's window shows that.

use std::path::PathBuf;

use bevy::{
    ecs::system::SystemState,
    prelude::*,
    window::{PrimaryWindow, WindowFocused},
};
use bevy_egui::{egui, EguiManagedTextures};
use nos_engine::{
    game_window::{desktop_screens, own_window, DesktopScreen, GameWindow, GameWindowPlace, GameWindowSet, OpenGameWindow, OwnWindow},
    level::write_safely,
    project::ProjectSettings,
    settings::{clamp_resolution, fit_window, is_unattended, ScreenSettings, UserSettings},
    EngineMode,
};
use serde::{Deserialize, Serialize};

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
        .init_resource::<KeptWindow>()
        // While the window is there.
        .add_systems(OnExit(EngineMode::Playing), keep_place.before(GameWindowSet))
        .add_systems(PreUpdate, leave_the_panels.run_if(resource_exists::<OwnWindow>).after(GameWindowSet))
        .add_systems(Update, forget_egui);
}

/// How the person last left the game's window, so where its next one opens; kept in the
/// project's `.editor/`, as Preferences. A hidden run neither reads nor writes it.
#[derive(Resource, Default, Debug)]
pub struct KeptWindow {
    kept: Option<Kept>,
    /// Where the last one was opened: left so, there's nothing to keep.
    opened: GameWindowPlace,
    /// The file it's in; none: only as long as the editor runs.
    file: Option<PathBuf>,
}

/// A window as it was left.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Kept {
    place: GameWindowPlace,
    /// The game's own size then (Project Settings > Screen): with another since, the
    /// window has that one.
    game: UVec2,
}

impl KeptWindow {
    pub fn load() -> Self {
        if is_unattended() {
            return Self::default();
        }
        Self::from_file(crate::ui::editor_dir().join("GameWindow.ron"))
    }

    fn from_file(file: PathBuf) -> Self {
        let kept = std::fs::read_to_string(&file).ok().and_then(|text| match ron::from_str::<Kept>(&text) {
            Ok(kept) => Some(kept),
            Err(e) => {
                warn!("{}: {e}", file.display());
                None
            }
        });
        // Nothing that can't be counted with, whatever was typed into it.
        let kept = kept.map(|mut kept| {
            kept.place.size = clamp_resolution(kept.place.size);
            kept.place.position = kept.place.position.map(|at| at.clamp(IVec2::splat(-FARTHEST), IVec2::splat(FARTHEST)));
            kept
        });
        Self { kept, file: Some(file), ..default() }
    }

    /// Whether the next window opens as the person left the last.
    pub fn is_kept(&self) -> bool {
        self.kept.is_some()
    }

    fn keep(&mut self, kept: Option<Kept>) {
        self.kept = kept;
        let Some(file) = &self.file else { return };
        let written = match kept {
            Some(kept) => ron::ser::to_string_pretty(&kept, default()).map_err(|e| e.to_string()).and_then(|text| write_safely(file, &text)),
            None => match std::fs::remove_file(file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
                _ => Ok(()),
            },
        };
        if let Err(e) = written {
            warn!("Can't keep the game window's size and place: {e}");
        }
    }
}

/// Farther off than any desktop reaches, in pixels.
const FARTHEST: i32 = 100_000;

/// The play that's about to start is in a window of the game's own: as the person left
/// the last one, else as big as the game, in the middle of the editor's screen.
pub fn open(world: &mut World) {
    let title = world.get_resource::<ProjectSettings>().map_or_else(|| "Game".to_owned(), ProjectSettings::name);
    let editor = {
        let mut windows = world.query_filtered::<&Window, With<PrimaryWindow>>();
        windows.iter(world).next().and_then(|window| match window.position {
            WindowPosition::At(at) => Some(at + window.physical_size().as_ivec2() / 2),
            _ => None,
        })
    };
    let (screens, game) = (desktop_screens(world), games_screen(world));
    let mut kept = world.get_resource_or_init::<KeptWindow>();
    let place = opens_at(kept.kept, &game, editor, &screens);
    kept.opened = place;
    world.insert_resource(OpenGameWindow { title, place });
}

/// The game's screen settings, as the project has them.
fn games_screen(world: &World) -> ScreenSettings {
    world.get_resource::<UserSettings>().map(|s| s.applied().clone()).unwrap_or_default()
}

/// Play stops: how the window was left is kept, if the person did anything to it.
fn keep_place(world: &mut World) {
    let Some(place) = own_window(world).map(OwnWindow::place) else { return };
    if is_unattended() || place == world.resource::<KeptWindow>().opened {
        return;
    }
    let (screens, game) = (desktop_screens(world), games_screen(world));
    let desktop = screen_of(&place, &screens).map_or(UVec2::ZERO, |screen| screen.area.size().as_uvec2());
    let kept = Kept { place, game: game_shape(&game, desktop) };
    world.resource_mut::<KeptWindow>().keep(Some(kept));
}

/// Play's options > Reset Window Size and Place.
pub fn reset(world: &mut World) {
    world.resource_mut::<KeptWindow>().keep(None);
}

/// A window's title bar, the part of its frame on the other sides that can't be seen,
/// and the bar at the bottom of a screen, in points, as Windows has them.
const TITLE_BAR: f32 = 32.0;
const UNSEEN_EDGE: f32 = 8.0;
const TASKBAR: f32 = 48.0;

fn pixels(points: f32, screen: &DesktopScreen) -> i32 {
    (points * screen.scale).ceil() as i32
}

/// What's seen of a window of `size` at `position`, as big as it is on `screen`: its
/// title bar and the picture.
fn seen(position: IVec2, size: UVec2, screen: &DesktopScreen) -> IRect {
    let corner = position + IVec2::new(pixels(UNSEEN_EDGE, screen), 0);
    IRect::from_corners(corner, corner + size.as_ivec2() + IVec2::new(0, pixels(TITLE_BAR, screen)))
}

fn area(of: IRect) -> i64 {
    i64::from(of.width()) * i64::from(of.height())
}

/// The screen most of a window is on; none if it's on none.
fn screen_of<'a>(place: &GameWindowPlace, screens: &'a [DesktopScreen]) -> Option<&'a DesktopScreen> {
    let position = place.position?;
    let on = |screen: &DesktopScreen| area(seen(position, place.size, screen).intersect(screen.area));
    screens.iter().max_by_key(|screen| on(screen)).filter(|screen| on(screen) > 0)
}

/// Where the game's window opens. As it was left, if nothing of it is off the screens;
/// else it's made to fit and brought back onto the one it was mostly on, or the middle
/// of the editor's if that's gone. With nothing `kept`, or the game's size changed since,
/// as big as the game.
fn opens_at(kept: Option<Kept>, game: &ScreenSettings, editor: Option<IVec2>, screens: &[DesktopScreen]) -> GameWindowPlace {
    let left_on = kept.and_then(|kept| screen_of(&kept.place, screens));
    let editors = || editor.and_then(|point| screens.iter().find(|screen| screen.area.contains(point)));
    let Some(screen) = left_on.or_else(editors).or_else(|| screens.iter().find(|screen| screen.is_main)).or(screens.first()) else {
        return GameWindowPlace { size: game_shape(game, UVec2::ZERO), ..default() }; // the system knows
    };
    let game = game_shape(game, screen.area.size().as_uvec2());
    let Some(Kept { place, .. }) = kept.filter(|kept| kept.game == game) else {
        return GameWindowPlace { maximized: false, ..fit_on(screen, game, None) };
    };
    let position = place.position.filter(|_| left_on.is_some());
    if let Some(position) = position {
        let seen = seen(position, place.size, screen);
        // On two screens side by side it's all there too.
        if screens.iter().map(|screen| area(seen.intersect(screen.area))).sum::<i64>() >= area(seen) {
            return place;
        }
    }
    GameWindowPlace { maximized: place.maximized, ..fit_on(screen, place.size, position) }
}

/// A window of `size` on `screen`, smaller in the same shape if it wouldn't fit above
/// the taskbar: as near to `position` as all of it is seen, or in the middle.
fn fit_on(screen: &DesktopScreen, size: UVec2, position: Option<IVec2>) -> GameWindowPlace {
    let room = IRect::from_corners(screen.area.min, screen.area.max - IVec2::new(0, pixels(TASKBAR, screen)));
    let size = fit_window(size, (room.size() - IVec2::new(0, pixels(TITLE_BAR, screen))).max(IVec2::ONE).as_uvec2());
    let takes = seen(IVec2::ZERO, size, screen);
    let last = (room.max - takes.size()).max(room.min);
    let corner = match position {
        Some(position) => (position + takes.min).clamp(room.min, last),
        None => (room.min + last) / 2,
    };
    GameWindowPlace { size, position: Some(corner - takes.min), maximized: false }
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
        window::{CursorGrabMode, Monitor, PrimaryMonitor, WindowCloseRequested, WindowCreated},
    };
    use nos_engine::{
        detached_view::is_view_detached,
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

    /// The editor's desktop: a screen on the left of the main one.
    const LEFT: DesktopScreen = DesktopScreen { area: IRect { min: IVec2::new(-2560, 0), max: IVec2::new(0, 1440) }, scale: 1.0, is_main: false };
    const RIGHT: DesktopScreen = DesktopScreen { area: IRect { min: IVec2::ZERO, max: IVec2::new(1920, 1080) }, scale: 1.0, is_main: true };
    const BOTH: [DesktopScreen; 2] = [RIGHT, LEFT];
    const HD: UVec2 = UVec2::new(1280, 720);

    fn game(resolution: UVec2) -> ScreenSettings {
        ScreenSettings { resolution, ..default() }
    }

    fn left_at(x: i32, y: i32, size: UVec2) -> Kept {
        Kept { place: GameWindowPlace { size, position: Some(IVec2::new(x, y)), maximized: false }, game: HD }
    }

    /// All of it is on `screen`, its title bar too, and above the taskbar.
    fn reachable(place: &GameWindowPlace, screen: &DesktopScreen) -> bool {
        let seen = seen(place.position.unwrap(), place.size, screen);
        let room = IRect::from_corners(screen.area.min, screen.area.max - IVec2::new(0, pixels(TASKBAR, screen)));
        room.contains(seen.min) && room.contains(seen.max)
    }

    #[test]
    fn it_opens_in_the_middle_of_the_editors_screen_and_fits_on_it() {
        let at = |size, editor| opens_at(None, &game(size), editor, &BOTH);
        let first = at(HD, Some(IVec2::new(-500, 700)));
        assert_eq!(first, GameWindowPlace { size: HD, position: Some(IVec2::new(-1928, 320)), maximized: false });
        assert!(reachable(&at(HD, Some(IVec2::new(9000, 0))), &RIGHT), "off them all: the main one");
        assert_eq!(opens_at(None, &game(HD), None, &[]), GameWindowPlace { size: HD, ..default() });

        for size in [UVec2::new(1920, 1080), UVec2::new(3840, 2160), UVec2::new(1024, 4000)] {
            for scale in [1.0, 1.5, 3.0] {
                let screen = DesktopScreen { scale, ..RIGHT };
                let place = opens_at(None, &game(size), None, &[screen]);
                let shape = |s: UVec2| s.x as f32 / s.y as f32;
                assert!(reachable(&place, &screen), "{size} at {scale}: {place:?}");
                assert!((shape(place.size) - shape(size)).abs() < 0.01, "{size}: {place:?}");
            }
        }
    }

    #[test]
    fn it_opens_as_it_was_left_if_all_of_it_can_be_seen() {
        let editor = Some(IVec2::new(500, 500));
        let opens = |kept: Kept, screens: &[DesktopScreen]| opens_at(Some(kept), &game(HD), editor, screens);
        // On the other screen, at the left edge (its frame is off it), across both.
        for (x, y) in [(-2000, 300), (-8, 0), (-700, 100)] {
            let left = left_at(x, y, UVec2::new(1000, 800));
            assert_eq!(opens(left, &BOTH), left.place, "{x}, {y}");
        }
        // Maximised too, as big as it was before that.
        let mut maximised = left_at(-2000, 300, UVec2::new(1000, 800));
        maximised.place.maximized = true;
        assert_eq!(opens(maximised, &BOTH), maximised.place);

        // Its screen is gone: the middle of the editor's, as big as it was.
        let gone = opens(maximised, &[RIGHT]);
        assert_eq!((gone.size, gone.maximized), (maximised.place.size, true));
        assert!(reachable(&gone, &RIGHT) && gone.position.unwrap().x > 400);
        let bigger = opens(left_at(-2500, 0, UVec2::new(2400, 1300)), &[RIGHT]);
        assert!(bigger.size.x < 1920 && reachable(&bigger, &RIGHT), "{bigger:?}");

        // Partly or nearly off the screens, its title bar over the top, below the
        // bottom: back on the one it was on, and no farther.
        for (x, y) in [(1500, 200), (-600, 1300), (300, -300), (300, 1070), (1900, 1070)] {
            let left = left_at(x, y, HD);
            let back = opens(left, &BOTH);
            let on = screen_of(&left.place, &BOTH).unwrap();
            assert!(back.size == HD && reachable(&back, on), "{x}, {y}: {back:?}");
        }
        assert_eq!(opens(left_at(1500, 200, HD), &BOTH).position, Some(IVec2::new(1920 - 1280 - 8, 200)));

        // Its screen has a smaller resolution now, or another display scale.
        let filled = left_at(-8, 0, UVec2::new(1920, 1040));
        assert_eq!(opens(filled, &[RIGHT]), filled.place);
        for now in [DesktopScreen { area: IRect::new(0, 0, 1366, 768), ..RIGHT }, DesktopScreen { scale: 2.0, ..RIGHT }] {
            let fits = opens(filled, &[now]);
            assert!(fits.size.x < 1920 && reachable(&fits, &now), "{fits:?}");
        }
        assert_eq!(opens(left_at(100, 100, HD), &[DesktopScreen { scale: 1.5, ..RIGHT }]).size, HD, "in pixels, as the picture is");
    }

    #[test]
    fn with_another_game_size_since_it_has_that_one_on_the_screen_it_was_on() {
        let mut left = left_at(-2000, 300, UVec2::new(900, 900));
        left.place.maximized = true;
        let opens = opens_at(Some(left), &game(UVec2::new(1600, 900)), Some(IVec2::new(500, 500)), &BOTH);
        assert_eq!((opens.size, opens.maximized), (UVec2::new(1600, 900), false));
        assert!(reachable(&opens, &LEFT), "{opens:?}");
    }

    /// The person moves and sizes it, as the system says.
    fn put(e: &mut Editor, at: IVec2, size: UVec2) {
        let window = e.window().unwrap();
        let mut window = e.app.world_mut().get_mut::<Window>(window).unwrap();
        window.position.set(at);
        window.resolution.set_physical_resolution(size.x, size.y);
        e.app.update();
    }

    fn opened(e: &Editor) -> GameWindowPlace {
        own_window(e.app.world()).unwrap().place()
    }

    #[test]
    fn its_size_and_place_are_kept_in_a_file_until_reset() {
        let folder = std::env::temp_dir().join(format!("nos_game_window_{}", std::process::id()));
        let file = folder.join(".editor").join("GameWindow.ron");
        let new = || {
            let mut e = Editor::new();
            e.app.insert_resource(KeptWindow::from_file(file.clone()));
            let monitor = |at: IVec2, size: UVec2| Monitor {
                name: None,
                physical_height: size.y,
                physical_width: size.x,
                physical_position: at,
                refresh_rate_millihertz: None,
                scale_factor: 1.0,
                video_modes: Vec::new(),
            };
            e.app.world_mut().spawn((monitor(IVec2::ZERO, UVec2::new(1920, 1080)), PrimaryMonitor));
            e.app.world_mut().spawn(monitor(IVec2::new(-2560, 0), UVec2::new(2560, 1440)));
            e
        };
        let stop = |e: &mut Editor| {
            menu::run(e.app.world_mut(), MenuCommand::Stop);
            run(&mut e.app, 0.1);
        };
        let mut e = new();
        e.play();
        e.app.update();
        let first = opened(&e);
        stop(&mut e);
        assert!(!file.exists() && !e.app.world().resource::<KeptWindow>().is_kept(), "left as it opened");

        // Moved and resized; minimised as play stops it's as it was before that.
        let (at, size) = (IVec2::new(-2000, 200), UVec2::new(1111, 777));
        e.play();
        put(&mut e, at, size);
        put(&mut e, IVec2::splat(-32000), UVec2::ZERO);
        let left = GameWindowPlace { size, position: Some(at), maximized: false };
        assert_eq!(opened(&e), left);
        stop(&mut e);
        let window = e.play();
        assert_eq!(e.app.world().get::<Window>(window).unwrap().physical_size(), size);
        assert_eq!(opened(&e), left);

        // The next editor, its X pressed while playing.
        let mut e = new();
        let window = e.play();
        assert_eq!(e.app.world().get::<Window>(window).unwrap().position, WindowPosition::At(at));
        put(&mut e, at + 10, size);
        e.app.world_mut().send_event(WindowCloseRequested { window: e.main });
        run(&mut e.app, 0.1);
        let mut e = new();
        e.play();
        assert_eq!(opened(&e).position, Some(at + 10));
        stop(&mut e);

        menu::run(e.app.world_mut(), MenuCommand::ResetGameWindow);
        assert!(!file.exists());
        e.play();
        assert_eq!(opened(&e), first);
        stop(&mut e);
        menu::run(e.app.world_mut(), MenuCommand::ResetGameWindow); // nothing to reset

        // A file somebody broke: as with none. Numbers no desktop has: no harm.
        for (text, kept) in [("(place: 3", false), ("(place: (size: (4000000000, 1), position: Some((2147483647, -2147483648)), maximized: true), game: (0, 0))", true)] {
            write_safely(&file, text).unwrap();
            let mut e = new();
            assert_eq!(e.app.world().resource::<KeptWindow>().is_kept(), kept, "{text}");
            e.play();
            assert!(reachable(&opened(&e), &RIGHT), "{text}");
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A step lends the game its mouse and takes it back in the same frame: the cursor
    /// stays over the button, or wherever it is.
    #[test]
    fn a_step_leaves_the_cursor_where_it_is() {
        let mut e = Editor::new();
        let game = e.play();
        e.tap(KeyCode::Pause);
        assert!(!e.taken(game));
        let at = Vec2::new(33.0, 44.0);
        e.app.world_mut().get_mut::<Window>(game).unwrap().set_physical_cursor_position(Some(at.as_dvec2()));
        for _ in 0..3 {
            menu::run(e.app.world_mut(), MenuCommand::Step);
            e.app.update();
            e.app.update();
            let window = e.app.world().get::<Window>(game).unwrap();
            assert_eq!((e.taken(game), window.physical_cursor_position()), (false, Some(at)));
        }
        e.tap(KeyCode::Pause);
        let window = e.app.world().get::<Window>(game).unwrap();
        assert!(e.taken(game) && window.physical_cursor_position() == Some(window.physical_size().as_vec2() / 2.0));
    }

    /// F8 twice, a frame apart: the editor's window was to have the focus, and hasn't
    /// got it yet. The game's keeps it, with the mouse.
    #[test]
    fn detached_and_back_in_the_next_frame_the_keys_are_the_players() {
        let mut e = Editor::new();
        let game = e.play();
        let press = |e: &mut Editor| {
            for state in [ButtonState::Released, ButtonState::Pressed] {
                let (key_code, window) = (KeyCode::F8, Entity::PLACEHOLDER);
                e.app.world_mut().send_event(KeyboardInput { key_code, logical_key: Key::Dead(None), state, text: None, repeat: false, window });
            }
            e.app.update();
        };
        press(&mut e);
        assert!(is_view_detached(e.app.world()));
        press(&mut e);
        assert!(!is_view_detached(e.app.world()));
        assert!(!e.app.world().get::<Window>(e.main).unwrap().focused, "not asked for any more");
        assert!(e.taken(game));
        run(&mut e.app, 0.1);
        assert!(!e.app.world().get::<Window>(e.main).unwrap().focused);
    }
}
