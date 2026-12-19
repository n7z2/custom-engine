//! A window of its own for the game, beside the tool's that plays it, in the same
//! program. For tools around the game (the editor's In a New Window): a game by
//! itself has the main window, and game code can't ask for another nor see that it
//! has one. Unreal: Play In Editor's New Editor Window (`SWindow` and
//! `FSceneViewport` made by `UEditorEngine::CreateInnerProcessPIEGameInstance`).
//!
//! Asked for with [`OpenGameWindow`] before play starts. While it's there:
//! - it shows the screen the player sees ([`NosRenderTarget::screen`]) over all of
//!   it, at its own size in real pixels and the game's render scale. The tool may
//!   show the same picture too: it's drawn once. While the view is detached from
//!   the player the picture has the tool's size, and is fitted in, with bars.
//! - The mouse is taken, freed and hidden in it, not in the main window, and widgets
//!   are pointed at in it.
//! - Mouse and keys are the game's only while it has the focus ([`is_input_away`]).
//!   What's held goes up as the focus moves, either way. The game isn't told, so
//!   what it asks of the mouse holds once the window has the focus again; a mouse it
//!   has taken then waits for a click in the window, so its title bar can be dragged.
//!   As play starts, and called back by the tool ([`focus_game_window`]), it has the
//!   mouse with the focus. Never before: Windows takes it only for the window that has it.
//! - Its X stops play, and stopping play closes it.
//!
//! In an [unattended](crate::settings::is_unattended) run it stays hidden, without
//! the focus, and is played as if it had it.

use bevy::{
    ecs::system::{SystemParam, SystemState},
    input::{mouse::MouseButtonInput, ButtonState, InputSystem},
    prelude::*,
    render::{camera::RenderTarget, view::RenderLayers},
    window::{ClosingWindow, PresentMode, PrimaryWindow, WindowCloseRequested, WindowCreated, WindowFocused, WindowRef},
};

use crate::{
    detached_view::{is_view_detached, view_detached, ViewDetached},
    player::{is_mouse_captured, release_keys, set_window_cursor, use_games_mouse, MouseAtStart, PlayerKeysSet},
    render::NosRenderTarget,
    settings::{is_unattended, shows_window, UserSettings},
    widget::WidgetSet,
    EngineMode,
};

pub struct GameWindowPlugin;

impl Plugin for GameWindowPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<WindowFocused>()
            .add_event::<WindowCreated>()
            .add_event::<WindowCloseRequested>()
            .add_event::<MouseButtonInput>()
            .add_systems(OnEnter(EngineMode::Playing), open.run_if(resource_exists::<OpenGameWindow>).before(MouseAtStart))
            .add_systems(OnExit(EngineMode::Playing), close)
            .add_systems(First, hand_focus_over.run_if(resource_exists::<FocusGoesToMain>))
            .add_systems(
                PreUpdate,
                (
                    despawn_closed,
                    (follow_focus, show_once_made, stop_as_its_closed, fill).chain().run_if(resource_exists::<OwnWindow>),
                )
                    .in_set(GameWindowSet)
                    .after(InputSystem)
                    .before(WidgetSet::Focus)
                    .before(WidgetSet::Pointer)
                    .before(PlayerKeysSet),
            );
    }
}

/// Where a frame finds out which window has the keys and the mouse.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GameWindowSet;

/// Asks for a window of the game's own for the play that's about to start: put in
/// before [`EngineMode::Playing`] is entered, gone once it's made.
#[derive(Resource, Clone, Debug)]
pub struct OpenGameWindow {
    pub title: String,
    /// In real pixels, without its frame.
    pub size: UVec2,
    /// Its top left corner on the desktop, in real pixels; none: where the system
    /// puts it.
    pub position: Option<IVec2>,
}

/// Marks the game's own window.
#[derive(Component, Default, Clone, Copy, Debug)]
pub struct GameWindow;

/// The game's own window, there while it plays in one.
#[derive(Resource, Debug)]
pub struct OwnWindow {
    window: Entity,
    camera: Entity,
    picture: Entity,
    size: UVec2,
    focused: bool,
    /// The mouse the game has taken is free until a click in the window.
    waits_for_click: bool,
    /// The focus was given by code: the mouse is taken with it.
    called: bool,
}

impl OwnWindow {
    /// Its entity, with the [`Window`].
    pub fn window(&self) -> Entity {
        self.window
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    /// Whether the mouse can be the game's in it now.
    pub(crate) fn takes_mouse(&self) -> bool {
        self.focused && !self.waits_for_click
    }
}

/// The game's own window, if it plays in one.
pub fn own_window(world: &World) -> Option<&OwnWindow> {
    world.get_resource()
}

/// Whether the player's keys and mouse are a tool's now: the view is detached from
/// the player, or the game's own window doesn't have the focus.
pub fn is_input_away(world: &World) -> bool {
    is_view_detached(world) || own_window(world).is_some_and(|own| !own.focused)
}

/// [`is_input_away`] as a system parameter.
#[derive(SystemParam)]
pub struct InputAway<'w> {
    detached: Option<Res<'w, ViewDetached>>,
    own: Option<Res<'w, OwnWindow>>,
}

impl InputAway<'_> {
    pub fn get(self) -> bool {
        view_detached(self.detached) || self.own.is_some_and(|own| !own.focused)
    }
}

/// [`is_input_away`] as a run condition.
pub fn input_away(away: InputAway) -> bool {
    away.get()
}

/// The window the game is played in: its own, else the main one.
#[derive(SystemParam)]
pub(crate) struct GamesWindow<'w, 's> {
    pub own: Option<Res<'w, OwnWindow>>,
    windows: Query<'w, 's, (Entity, &'static mut Window, Has<PrimaryWindow>)>,
}

impl GamesWindow<'_, '_> {
    fn entity(&self) -> Option<Entity> {
        let main = || self.windows.iter().find(|(_, _, main)| *main).map(|(entity, ..)| entity);
        self.own.as_ref().map(|own| own.window).or_else(main)
    }

    pub fn get(&self) -> Option<&Window> {
        self.windows.get(self.entity()?).ok().map(|(_, window, _)| window)
    }

    pub fn get_mut(&mut self) -> Option<Mut<'_, Window>> {
        self.windows.get_mut(self.entity()?).ok().map(|(_, window, _)| window)
    }
}

/// The window the game is played in: its own, else the main one.
pub fn games_window(world: &mut World) -> Option<Mut<'_, Window>> {
    let entity = match own_window(world) {
        Some(own) => own.window,
        None => main_window(world)?,
    };
    world.get_mut::<Window>(entity)
}

fn main_window(world: &mut World) -> Option<Entity> {
    world.query_filtered::<Entity, (With<Window>, With<PrimaryWindow>)>().iter(world).next()
}

/// The keyboard to the game's own window, which has the mouse at once if the game
/// has taken it. Nothing if it plays in the main one.
pub fn focus_game_window(world: &mut World) {
    world.remove_resource::<FocusGoesToMain>();
    let Some(mut own) = world.get_resource_mut::<OwnWindow>() else { return };
    if own.focused {
        own.waits_for_click = false;
        use_games_mouse(world);
        return;
    }
    own.called = true;
    let window = own.window;
    if let Some(mut window) = world.get_mut::<Window>(window).filter(|_| !is_unattended()) {
        window.set_minimized(false); // minimised it can't have the focus
    }
    give_focus(world, window);
}

/// The keyboard to the main window, from the game's own, in the next frame: the mouse
/// is to be free by then. Nothing if it plays in the main one, or another has the
/// focus already.
pub fn focus_main_window(world: &mut World) {
    if own_window(world).is_some_and(|own| own.focused) {
        world.insert_resource(FocusGoesToMain);
    }
}

/// The main window has the focus next frame. The mouse is freed first: Windows lets go
/// of it only for the window that has the focus.
#[derive(Resource)]
struct FocusGoesToMain;

fn hand_focus_over(world: &mut World) {
    world.remove_resource::<FocusGoesToMain>();
    // Not if another program has got it meanwhile.
    let mut games = world.query_filtered::<&Window, With<GameWindow>>();
    if !games.iter(world).any(|window| window.focused) {
        return;
    }
    if let Some(main) = main_window(world) {
        give_focus(world, main);
    }
}

fn give_focus(world: &mut World, window: Entity) {
    if is_unattended() {
        return;
    }
    if let Some(mut window) = world.get_mut::<Window>(window) {
        window.focused = true;
    }
}

/// After the main window's, whatever draws there.
const WINDOW_ORDER: isize = 11;

fn open(world: &mut World) {
    let Some(asked) = world.remove_resource::<OpenGameWindow>() else { return };
    let window = Window {
        title: asked.title,
        // In the system's points; its size in pixels is set once it's there.
        resolution: asked.size.as_vec2().into(),
        position: asked.position.map_or(WindowPosition::Automatic, WindowPosition::At),
        // Two windows that each wait for the monitor would halve the frame rate:
        // the main one does.
        present_mode: PresentMode::AutoNoVsync,
        visible: false,
        focused: !is_unattended(),
        ..default()
    };
    let window = world.spawn((GameWindow, window)).id();
    let camera = (
        Camera2d,
        Camera {
            order: WINDOW_ORDER,
            target: RenderTarget::Window(WindowRef::Entity(window)),
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        Msaa::Off,
        // Only the picture: nothing of the level is looked through for it.
        RenderLayers::none(),
    );
    let camera = world.spawn(camera).id();
    // A hidden run's never gets the focus, and is played as if it had it.
    let focused = is_unattended();
    let screen = world.get_resource::<NosRenderTarget>().map(|target| target.screen.clone()).unwrap_or_default();
    let picture = (
        ImageNode::new(screen),
        fitted(asked.size, asked.size),
        UiTargetCamera(camera),
        Pickable::IGNORE,
    );
    let picture = world.spawn(picture).id();
    world.insert_resource(OwnWindow { window, camera, picture, size: asked.size, focused, waits_for_click: false, called: !focused });
}

/// Its size is only right in pixels once the system has made it, on a monitor with a
/// display scale: then it's shown.
fn show_once_made(own: Res<OwnWindow>, mut created: EventReader<WindowCreated>, mut windows: Query<&mut Window>) {
    if !created.read().any(|event| event.window == own.window) {
        return;
    }
    if let Ok(mut window) = windows.get_mut(own.window) {
        window.resolution.set_physical_resolution(own.size.x, own.size.y);
        window.visible = !is_unattended() || shows_window(&std::env::args().collect::<Vec<_>>());
    }
}

fn follow_focus(world: &mut World, events: &mut SystemState<(EventReader<WindowFocused>, EventReader<MouseButtonInput>)>) {
    let Some(window) = own_window(world).map(OwnWindow::window) else { return };
    let (mut focus, mut buttons) = events.get_mut(world);
    let focus: Vec<bool> = focus.read().filter(|event| event.window == window).map(|event| event.focused).collect();
    let clicked = buttons
        .read()
        .filter(|event| event.window == window && event.button == MouseButton::Left && event.state == ButtonState::Pressed)
        .count()
        > 0;
    let captured = is_mouse_captured(world);
    let had = world.resource::<OwnWindow>().focused;
    // Also lost and back within the frame: the system has let go of the mouse.
    if let Some(&focused) = focus.last().filter(|_| focus.iter().any(|focused| *focused != had)) {
        // Held for the window that had them; what's pressed in this frame is already
        // for the other (the click that chose it).
        release_keys(world, true);
        let mut own = world.resource_mut::<OwnWindow>();
        own.focused = focused;
        let called = focused && std::mem::take(&mut own.called);
        own.waits_for_click = focused && captured && !called;
        use_games_mouse(world);
    }
    let mut own = world.resource_mut::<OwnWindow>();
    if clicked && own.focused && own.waits_for_click {
        own.waits_for_click = false;
        use_games_mouse(world);
    }
}

fn stop_as_its_closed(own: Res<OwnWindow>, mut closed: EventReader<WindowCloseRequested>, mut next: ResMut<NextState<EngineMode>>) {
    if closed.read().any(|event| event.window == own.window) {
        next.set(EngineMode::Editing);
    }
}

/// The picture follows the window's size and the game's render scale; the last size
/// while it's minimised. Detached, its size is the tool's.
fn fill(
    own: Res<OwnWindow>,
    mut windows: Query<(&mut Window, Has<PrimaryWindow>)>,
    settings: Option<Res<UserSettings>>,
    detached: Option<Res<ViewDetached>>,
    target: Option<ResMut<NosRenderTarget>>,
    mut pictures: Query<&mut Node>,
) {
    // With the main window minimised nothing else waits for the monitor.
    let main_is_drawn = windows.iter().any(|(window, main)| main && window.physical_size().min_element() > 0);
    let Ok((mut window, _)) = windows.get_mut(own.window) else { return };
    let present_mode = if main_is_drawn { PresentMode::AutoNoVsync } else { PresentMode::AutoVsync };
    if window.present_mode != present_mode {
        window.present_mode = present_mode;
    }
    let size = window.physical_size();
    let Some(mut target) = target.filter(|_| size.min_element() > 0) else { return };
    if !view_detached(detached) {
        NosRenderTarget::show_at(&mut target, size, settings.map_or(1.0, |s| s.applied().render_scale));
    }
    if let Ok(mut node) = pictures.get_mut(own.picture) {
        let fitted = fitted(target.screen_size(), size);
        if *node != fitted {
            *node = fitted;
        }
    }
}

/// A picture of `shape` as big as fits in a window of `size`, in the middle.
fn fitted(shape: UVec2, size: UVec2) -> Node {
    let (shape, size) = (shape.max(UVec2::ONE).as_vec2(), size.max(UVec2::ONE).as_vec2());
    let wider = (shape.x * size.y) / (shape.y * size.x);
    let (width, height) = (100.0 * wider.min(1.0), 100.0 * (1.0 / wider).min(1.0));
    Node {
        position_type: PositionType::Absolute,
        left: Val::Percent((100.0 - width) / 2.0),
        top: Val::Percent((100.0 - height) / 2.0),
        width: Val::Percent(width),
        height: Val::Percent(height),
        ..default()
    }
}

/// Play stopped: the mouse is freed; in the next frame the window goes, and the
/// keyboard is the main window's if this one had it.
fn close(world: &mut World) {
    world.remove_resource::<OpenGameWindow>();
    focus_main_window(world);
    let Some(own) = world.remove_resource::<OwnWindow>() else { return };
    for entity in [own.camera, own.picture] {
        world.despawn(entity);
    }
    if let Some(mut window) = world.get_mut::<Window>(own.window) {
        set_window_cursor(&mut window, false, true, true);
        // Gone in the next frame, once nothing draws into it any more, as Bevy
        // closes one (`close_when_requested`). Shown until then: hiding it could hand
        // the focus to another program.
        world.entity_mut(own.window).insert(ClosingWindow);
    }
}

fn despawn_closed(mut commands: Commands, closing: Query<Entity, (With<GameWindow>, With<ClosingWindow>)>) {
    for window in &closing {
        commands.entity(window).despawn();
    }
}

#[cfg(test)]
mod tests {
    use bevy::{
        asset::RenderAssetUsages,
        input::mouse::{MouseMotion, MouseWheel},
        render::render_resource::{Extent3d, TextureDimension, TextureFormat},
        window::CursorGrabMode,
    };

    use super::*;
    use crate::{
        detached_view::{detach_view, return_to_player},
        input_actions::{InputActions, MouseAxis},
        level::{spawn_object, LevelObjectData, ObjectKind},
        player::{set_input_mode, set_mouse_captured, InputMode, PlayerInput},
        render::NosScreenCamera,
        testing::{floor, key, player_camera, run, stop, test_app_with},
        widget::{element, WidgetControl, WidgetFocus, WidgetPart, WidgetPlugin, WidgetPointer, WidgetType, WidgetValue},
    };

    const SIZE: UVec2 = UVec2::new(1280, 720);

    /// A game played in a window of its own, beside a main one: W walks, the mouse
    /// looks, the left button fires.
    struct Game {
        app: App,
        main: Entity,
        own: Entity,
    }

    impl Game {
        fn new() -> Self {
            let mut app = test_app_with(60.0, WidgetPlugin);
            let main = app.world_mut().spawn((Window::default(), PrimaryWindow)).id();
            app.world_mut().spawn(player_camera());
            spawn_object(app.world_mut(), &floor());
            spawn_object(app.world_mut(), &LevelObjectData::new("Player", Transform::IDENTITY, ObjectKind::Player));
            let mut actions = app.world_mut().resource_mut::<InputActions>();
            actions.bind_key("Game", "Walk", KeyCode::KeyW, Vec3::X);
            actions.bind_key("Game", "Look", MouseAxis::XY, Vec3::ONE);
            actions.bind_key("Game", "Fire", MouseButton::Left, Vec3::X);
            actions.add_context("Game", 0, true);
            let size = UVec2::new(640, 480);
            app.insert_resource(NosRenderTarget { image: default(), size, shown_at: size, scale: 1.0, screen: default() });
            let mut game = Self { app, main, own: main };
            game.ask();
            game.made();
            game
        }

        fn ask(&mut self) {
            self.app.insert_resource(OpenGameWindow { title: "Game".into(), size: SIZE, position: None });
        }

        /// Play started: the system has made the window.
        fn made(&mut self) {
            self.app.update();
            self.own = own_window(self.app.world()).expect("a window of its own").window();
            self.app.world_mut().send_event(WindowCreated { window: self.own });
            self.app.update();
            assert_eq!((self.mouse(self.own), self.cursor(self.own)), (FREE, None), "not before it has the focus");
            assert!(is_input_away(self.app.world()));
            self.focus(true);
        }

        fn play_again(&mut self) {
            self.ask();
            self.app.world_mut().resource_mut::<NextState<EngineMode>>().set(EngineMode::Playing);
            self.made();
        }

        /// The focus goes from the one window to the other, as the system says it.
        fn focus(&mut self, own: bool) {
            for (window, focused) in [(if own { self.main } else { self.own }, false), (if own { self.own } else { self.main }, true)] {
                self.app.world_mut().get_mut::<Window>(window).unwrap().focused = focused;
                self.app.world_mut().send_event(WindowFocused { window, focused });
            }
            self.app.update();
        }

        fn focused(&self, window: Entity) -> bool {
            self.app.world().get::<Window>(window).unwrap().focused
        }

        fn cursor(&self, window: Entity) -> Option<Vec2> {
            self.app.world().get::<Window>(window).unwrap().physical_cursor_position()
        }

        /// The mouse goes out of the game's window, over the tool's buttons.
        fn mouse_goes_out(&mut self) {
            self.app.world_mut().get_mut::<Window>(self.own).unwrap().set_physical_cursor_position(None);
        }

        fn button(&mut self, window: Entity, state: ButtonState) {
            self.app.world_mut().send_event(MouseButtonInput { button: MouseButton::Left, state, window });
            self.app.update();
        }

        /// Whether the mouse is taken, and its cursor shows.
        fn mouse(&self, window: Entity) -> (bool, bool) {
            let options = &self.app.world().get::<Window>(window).unwrap().cursor_options;
            (options.grab_mode != CursorGrabMode::None, options.visible)
        }

        fn down(&self, action: &str) -> bool {
            self.app.world().resource::<InputActions>().state(action).down
        }

        fn looked(&mut self) -> bool {
            self.app.world_mut().send_event(MouseMotion { delta: Vec2::X * 30.0 });
            self.app.update();
            self.app.world().resource::<InputActions>().state("Look").value != Vec3::ZERO
        }
    }

    const TAKEN: (bool, bool) = (true, false);
    const FREE: (bool, bool) = (false, true);

    /// Taken only once the window has the focus, or Windows doesn't; and from its
    /// middle, or it's held over a button of the tool.
    #[test]
    fn the_mouse_is_taken_in_its_middle_once_it_has_the_focus() {
        let middle = Some(SIZE.as_vec2() / 2.0);
        let mut game = Game::new(); // asks that it's free until then
        assert_eq!((game.mouse(game.own), game.cursor(game.own)), (TAKEN, middle));

        // Called back from the tool's window.
        game.focus(false);
        game.mouse_goes_out();
        focus_game_window(game.app.world_mut());
        assert!(game.focused(game.own), "asked for");
        game.app.update();
        assert_eq!((game.mouse(game.own), game.cursor(game.own)), (FREE, None), "not there yet");
        game.focus(true);
        assert_eq!((game.mouse(game.own), game.cursor(game.own)), (TAKEN, middle));

        // Detached and back, with the focus all along and the mouse outside.
        detach_view(game.app.world_mut()).unwrap();
        game.mouse_goes_out();
        game.app.update();
        return_to_player(game.app.world_mut());
        focus_game_window(game.app.world_mut());
        assert_eq!((game.mouse(game.own), game.cursor(game.own)), (TAKEN, middle));

        // Back to a menu of the game: its mouse is free, and left where it is.
        set_input_mode(game.app.world_mut(), InputMode::Widgets);
        game.focus(false);
        game.mouse_goes_out();
        focus_game_window(game.app.world_mut());
        game.focus(true);
        assert_eq!(game.cursor(game.own), None);
        set_input_mode(game.app.world_mut(), InputMode::Game);
        game.app.update();
        assert_eq!((game.mouse(game.own), game.cursor(game.own)), (TAKEN, middle));

        // Lost and back within a frame: Windows let go of it, so it waits for a click.
        for focused in [false, true] {
            let window = game.own;
            game.app.world_mut().send_event(WindowFocused { window, focused });
        }
        game.app.update();
        assert_eq!(game.mouse(game.own), FREE);
        game.button(game.own, ButtonState::Pressed);
        assert_eq!(game.mouse(game.own), TAKEN);
    }

    /// Windows lets go of the mouse only for the window that has the focus.
    #[test]
    fn the_mouse_is_freed_a_frame_before_the_focus_goes() {
        let mut game = Game::new();
        detach_view(game.app.world_mut()).unwrap();
        focus_main_window(game.app.world_mut());
        assert_eq!((game.mouse(game.own), game.focused(game.main)), (FREE, false));
        game.app.update();
        assert!(game.focused(game.main));
        game.focus(false);
        return_to_player(game.app.world_mut());
        focus_game_window(game.app.world_mut());
        game.focus(true);

        // Stop: the window is there until the main one has the focus.
        let stop_now = |game: &mut Game| {
            game.app.world_mut().resource_mut::<NextState<EngineMode>>().set(EngineMode::Editing);
            game.app.update();
        };
        stop_now(&mut game);
        assert!(own_window(game.app.world()).is_none());
        assert_eq!((game.mouse(game.own), game.focused(game.main)), (FREE, false));
        game.app.update();
        assert!(game.focused(game.main) && game.app.world().get_entity(game.own).is_err());

        // Stopped as another program gets the focus: it keeps it.
        game.play_again();
        stop_now(&mut game);
        game.app.world_mut().get_mut::<Window>(game.own).unwrap().focused = false;
        game.app.update();
        assert!(!game.focused(game.main));
    }

    #[test]
    fn it_opens_as_asked_and_has_the_mouse_and_the_picture() {
        let mut game = Game::new();
        let window = game.app.world().get::<Window>(game.own).unwrap();
        assert_eq!((window.title.as_str(), window.physical_size()), ("Game", SIZE));
        assert_eq!((game.mouse(game.own), game.mouse(game.main)), (TAKEN, FREE));
        assert!(game.looked());
        let shown_at = |game: &Game| game.app.world().resource::<NosRenderTarget>().shown_at;
        assert_eq!(shown_at(&game), SIZE);

        // Made bigger, on a screen with a display scale, then minimised.
        let mut window = game.app.world_mut().get_mut::<Window>(game.own).unwrap();
        window.resolution.set_scale_factor(1.5);
        window.resolution.set_physical_resolution(1900, 1000);
        game.app.update();
        assert_eq!(shown_at(&game), UVec2::new(1900, 1000), "in real pixels");
        game.app.world_mut().get_mut::<Window>(game.own).unwrap().resolution.set_physical_resolution(0, 0);
        game.app.update();
        assert_eq!(shown_at(&game), UVec2::new(1900, 1000));
    }

    #[test]
    fn keys_and_mouse_are_the_games_only_while_it_has_the_focus() {
        let mut game = Game::new();
        key(&mut game.app, KeyCode::KeyW, ButtonState::Pressed);
        game.app.update();
        assert!(game.down("Walk"));

        // To the main window, W still held.
        game.focus(false);
        assert!(!game.down("Walk") && is_input_away(game.app.world()));
        assert_eq!(game.mouse(game.own), FREE);
        assert!(is_mouse_captured(game.app.world()), "the game isn't told");
        assert!(!game.looked());
        game.button(game.main, ButtonState::Pressed);
        assert!(!game.down("Fire"));
        game.button(game.main, ButtonState::Released);
        key(&mut game.app, KeyCode::KeyW, ButtonState::Released);
        key(&mut game.app, KeyCode::KeyW, ButtonState::Pressed);
        game.app.update();
        assert!(!game.down("Walk"), "typed in the main window");

        // Back: still held, it doesn't walk until it's pressed again. The mouse waits
        // for a click in the window (its title bar can be dragged).
        game.focus(true);
        assert!(!game.down("Walk") && !is_input_away(game.app.world()));
        assert_eq!(game.mouse(game.own), FREE);
        assert!(!game.looked());
        key(&mut game.app, KeyCode::KeyW, ButtonState::Released);
        game.app.update();
        key(&mut game.app, KeyCode::KeyW, ButtonState::Pressed);
        game.app.update();
        assert!(game.down("Walk"));
        game.button(game.own, ButtonState::Pressed);
        assert!(game.down("Fire"), "as a click in the viewport");
        assert_eq!(game.mouse(game.own), TAKEN);
        assert!(game.looked());
    }

    #[test]
    fn what_the_game_asks_of_the_mouse_meanwhile_holds_once_its_back() {
        let mut game = Game::new();
        game.focus(false);
        set_mouse_captured(game.app.world_mut(), false);
        set_mouse_captured(game.app.world_mut(), true);
        game.app.update();
        assert_eq!(game.mouse(game.own), FREE, "not taken from the main window");
        // A menu of the game, with its cursor hidden: no click is waited for.
        set_input_mode(game.app.world_mut(), InputMode::Widgets);
        game.app.update();
        assert_eq!(game.mouse(game.own), FREE);
        game.focus(true);
        assert_eq!(game.mouse(game.own), (false, false));
        set_input_mode(game.app.world_mut(), InputMode::Game);
        game.app.update();
        assert_eq!(game.mouse(game.own), TAKEN);

        // Called back by the tool: at once. (The system says it has the focus.)
        game.focus(false);
        focus_game_window(game.app.world_mut());
        game.focus(true);
        assert_eq!(game.mouse(game.own), TAKEN);
        assert_eq!(game.mouse(game.main), FREE, "never the main window's");

        // Called back to a menu, that's over: the next time it waits again.
        set_input_mode(game.app.world_mut(), InputMode::Widgets);
        game.focus(false);
        focus_game_window(game.app.world_mut());
        game.focus(true);
        set_input_mode(game.app.world_mut(), InputMode::Game);
        game.app.update();
        assert_eq!(game.mouse(game.own), TAKEN);
        game.focus(false);
        game.focus(true);
        assert_eq!(game.mouse(game.own), FREE);
    }

    #[test]
    fn its_widgets_are_pointed_at_and_typed_in_only_with_the_focus() {
        let mut game = Game::new();
        let app = &mut game.app;
        app.add_event::<MouseWheel>();
        let picture = Extent3d { width: SIZE.x, height: SIZE.y, depth_or_array_layers: 1 };
        let picture = Image::new_fill(picture, TextureDimension::D2, &[0; 4], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
        let picture = app.world_mut().resource_mut::<Assets<Image>>().add(picture);
        app.world_mut().spawn((NosScreenCamera, Camera { target: RenderTarget::Image(picture.into()), ..default() }));
        let root = element::create_on_screen(app.world_mut(), 0);
        let name = element::add(app.world_mut(), root, WidgetType::TextBox, "Name").unwrap();
        set_input_mode(app.world_mut(), InputMode::GameAndWidgets);
        app.world_mut().resource_mut::<PlayerInput>().show_mouse_cursor = true;
        // The tool says where the mouse is over its own copy of the picture.
        app.insert_resource(crate::widget::PictureCursor::At(Some(Vec2::splat(3.0))));
        app.world_mut().get_mut::<Window>(game.own).unwrap().set_cursor_position(Some(Vec2::new(640.0, 180.0)));
        run(app, 0.1);
        let pointed = |game: &Game| game.app.world().resource::<WidgetPointer>().position;
        assert_eq!(pointed(&game), Some(Vec2::new(640.0, 180.0)));

        let app = &mut game.app;
        let mut parts = app.world_mut().query::<(Entity, &WidgetPart, &WidgetControl)>();
        let box_ = parts.iter(app.world()).find(|(_, part, _)| part.element == Some(name)).map(|(e, ..)| e).unwrap();
        app.world_mut().resource_mut::<WidgetFocus>().0 = Some(box_);
        let type_a = |game: &mut Game| {
            for state in [ButtonState::Pressed, ButtonState::Released] {
                game.app.world_mut().send_event(bevy::input::keyboard::KeyboardInput {
                    key_code: KeyCode::KeyA,
                    logical_key: bevy::input::keyboard::Key::Character("a".into()),
                    state,
                    text: (state == ButtonState::Pressed).then(|| "a".into()),
                    repeat: false,
                    window: Entity::PLACEHOLDER,
                });
                game.app.update();
            }
            match game.app.world().get::<WidgetValue>(box_) {
                Some(WidgetValue::Text(text)) => text.clone(),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(type_a(&mut game), "a");
        game.focus(false);
        assert_eq!(pointed(&game), None);
        assert_eq!(type_a(&mut game), "a", "typed into the main window");
        game.focus(true);
        assert_eq!(type_a(&mut game), "aa", "it still has the keyboard there");
    }

    #[test]
    fn detached_the_picture_is_the_tools_and_fitted_in() {
        let mut game = Game::new();
        detach_view(game.app.world_mut()).unwrap();
        // The tool shows it in a square.
        game.app.world_mut().resource_mut::<NosRenderTarget>().shown_at = UVec2::splat(500);
        game.app.update();
        assert_eq!(game.app.world().resource::<NosRenderTarget>().shown_at, UVec2::splat(500));
        assert_eq!(game.mouse(game.own), FREE);
        let picture = game.app.world().resource::<OwnWindow>().picture;
        let width = |game: &Game| match game.app.world().get::<Node>(picture).unwrap().width {
            Val::Percent(width) => width,
            _ => panic!("a share of the window"),
        };
        assert!((width(&game) - 56.25).abs() < 0.01, "{}", width(&game));
        return_to_player(game.app.world_mut());
        game.app.update();
        assert_eq!(game.app.world().resource::<NosRenderTarget>().shown_at, SIZE);
        assert_eq!(width(&game), 100.0);
        assert_eq!(game.mouse(game.own), TAKEN);
    }

    #[test]
    fn its_x_stops_play_and_stop_closes_it() {
        let mut game = Game::new();
        game.app.world_mut().send_event(WindowCloseRequested { window: game.main });
        game.app.update();
        game.app.update();
        let mode = |game: &Game| *game.app.world().resource::<State<EngineMode>>().get();
        assert_eq!(mode(&game), EngineMode::Playing, "only its own");
        game.app.world_mut().send_event(WindowCloseRequested { window: game.own });
        game.app.update();
        game.app.update();
        assert_eq!(mode(&game), EngineMode::Editing);
        assert!(game.app.world().get_entity(game.own).is_err());
    }

    #[test]
    fn nothing_of_it_is_left_after_stop() {
        let mut game = Game::new();
        let count = |game: &Game| game.app.world().entities().len();
        stop(&mut game.app);
        game.app.update();
        let before = count(&game);
        // Stopped as it is, without the focus, detached, and with the mouse free.
        for how in 0..10 {
            game.play_again();
            match how % 4 {
                1 => game.focus(false),
                2 => drop(detach_view(game.app.world_mut())),
                3 => set_mouse_captured(game.app.world_mut(), false),
                _ => {}
            }
            game.app.update();
            stop(&mut game.app);
            game.app.update();
            let world = game.app.world();
            assert!(own_window(world).is_none() && !world.contains_resource::<OpenGameWindow>());
            assert!(world.get_entity(game.own).is_err() && !is_input_away(world));
            assert_eq!(count(&game), before, "play {how}");
            assert_eq!(game.mouse(game.main), FREE);
        }

        // The next plays in the main window, as ever.
        game.app.world_mut().resource_mut::<NextState<EngineMode>>().set(EngineMode::Playing);
        game.app.update();
        game.app.update();
        assert!(own_window(game.app.world()).is_none());
        assert_eq!(game.mouse(game.main), TAKEN);
    }
}
