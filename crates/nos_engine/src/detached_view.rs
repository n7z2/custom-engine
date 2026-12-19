//! Looking at a playing game through a camera of a tool's own, while the game goes
//! on without its player. For tools around the game (the editor's Detach), as
//! [`set_held`](crate::pause::set_held) is, so game code can't ask for it nor see
//! it. Unreal: Eject and Possess in Play In Editor
//! (`UEditorEngine::ToggleBetweenPIEandSIE`).
//!
//! While detached:
//! - [`DetachedView`], a camera made where the player's was, draws the screen. The
//!   player's own ([`PlayerCamera`]) stays in the level and goes on moving with the
//!   player and what's attached to it, but draws nothing: effects and picture
//!   settings the game put on it aren't seen. The level's are, where the detached
//!   view is, as are panels in the world and placed cameras' pictures.
//! - The game's widgets on the screen aren't shown (they go on, unseen), and a text
//!   box of the game that has the keyboard is done with it, as a hidden one is.
//! - The player does nothing: keys and buttons held go up for the game, and none
//!   reaches it until the view returns.
//! - The mouse is the tool's. What the game asks of it is kept
//!   (`input.is_mouse_captured` says so) and holds once the view returns.
//! - Sounds are heard from the detached view, and particles face it.
//! - `rendering.was_drawn` goes by what the detached view sees.
//!
//! Stopping play returns the view by itself.

use bevy::{core_pipeline::tonemapping::Tonemapping, ecs::entity_disabling::Disabled, prelude::*, render::view::RenderLayers};

use crate::{
    actor::StopSet,
    player::{release_every_key, use_games_mouse, PlayerCamera},
    render::{NosCamera, PictureOnScreen},
    EngineMode,
};

pub struct DetachedViewPlugin;

impl Plugin for DetachedViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ViewDetached>()
            .add_systems(PostUpdate, cover_widgets.run_if(resource_changed::<ViewDetached>).before(bevy::ui::UiSystem::Prepare))
            .add_systems(OnExit(EngineMode::Playing), return_to_player.in_set(StopSet::Cleanup));
    }
}

/// Whether the view is detached from the player.
#[derive(Resource, Default, Debug)]
pub struct ViewDetached(bool);

/// The camera that draws the screen while the view is detached, for the tool that
/// detached it to move.
#[derive(Component, Default, Clone, Copy, Debug)]
pub struct DetachedView;

/// Detaches the view from the player; only while playing. Gives the camera that
/// draws from now on, where the player's is, for the tool to move. Nothing happens
/// (and none is given) if no player's camera draws, or the view is detached
/// already. Unreal: Eject.
pub fn detach_view(world: &mut World) -> Option<Entity> {
    let playing = world.get_resource::<State<EngineMode>>().is_some_and(|s| *s.get() == EngineMode::Playing);
    if !playing || is_view_detached(world) {
        return None;
    }
    let mut cameras = world.query_filtered::<(Entity, &Camera, &GlobalTransform), With<PlayerCamera>>();
    let (game, camera, at) = cameras.iter(world).find(|(_, camera, _)| camera.is_active)?;
    let (camera, at) = (camera.clone(), at.compute_transform());
    release_every_key(world);
    world.get_resource_or_init::<ViewDetached>().0 = true;
    use_games_mouse(world);
    // Where it is in the world too: it may be made after this frame's is worked out.
    let view = world.spawn((Name::new("Detached View"), DetachedView, at, GlobalTransform::from(at))).id();
    // Before `Camera`: how it draws comes with it.
    copy_if_there::<Camera3d>(world, game, view);
    world.entity_mut(view).insert(camera);
    copy_if_there::<NosCamera>(world, game, view);
    copy_if_there::<Projection>(world, game, view);
    copy_if_there::<Msaa>(world, game, view);
    copy_if_there::<Tonemapping>(world, game, view);
    copy_if_there::<RenderLayers>(world, game, view);
    if let Some(mut camera) = world.get_mut::<Camera>(game) {
        camera.is_active = false;
    }
    Some(view)
}

/// Gives the view back to the player: their camera draws again, the detached one
/// goes, and the mouse is as the game last asked. Nothing if it isn't detached.
/// Unreal: Possess.
pub fn return_to_player(world: &mut World) {
    if !is_view_detached(world) {
        return;
    }
    release_every_key(world);
    world.get_resource_or_init::<ViewDetached>().0 = false;
    let mut views = world.query_filtered::<Entity, With<DetachedView>>();
    let views: Vec<Entity> = views.iter(world).collect();
    for view in views {
        world.despawn(view);
    }
    // Also one the game destroyed meanwhile: it's there again on Stop.
    let mut cameras = world.query_filtered::<&mut Camera, (With<PlayerCamera>, Or<(With<Disabled>, Without<Disabled>)>)>();
    for mut camera in cameras.iter_mut(world) {
        camera.is_active = true;
    }
    use_games_mouse(world);
}

/// Whether the view is detached from the player ([`detach_view`]).
pub fn is_view_detached(world: &World) -> bool {
    world.get_resource::<ViewDetached>().is_some_and(|v| v.0)
}

/// A run condition: the view is detached from the player.
pub fn view_detached(view: Option<Res<ViewDetached>>) -> bool {
    view.is_some_and(|v| v.0)
}

fn copy_if_there<C: Component + Clone>(world: &mut World, from: Entity, to: Entity) {
    if let Some(component) = world.get::<C>(from).cloned() {
        world.entity_mut(to).insert(component);
    }
}

/// Detached, the 3D picture is over the game's widgets on the screen; else behind
/// them. (Not by hiding each: the game shows and hides those itself.)
fn cover_widgets(view: Res<ViewDetached>, mut pictures: Query<&mut GlobalZIndex, With<PictureOnScreen>>) {
    for mut order in &mut pictures {
        *order = GlobalZIndex(if view.0 { i32::MAX } else { i32::MIN });
    }
}

#[cfg(test)]
mod tests {
    use bevy::{
        asset::RenderAssetUsages,
        input::{mouse::MouseMotion, ButtonState},
        render::{
            camera::RenderTarget,
            render_resource::{Extent3d, TextureDimension, TextureFormat},
        },
        window::{CursorGrabMode, PrimaryWindow},
    };

    use super::*;
    use crate::{
        input_actions::{InputActions, MouseAxis},
        level::{spawn_object, LevelObjectData, ObjectKind},
        pause::set_held,
        player::{is_mouse_captured, set_input_mode, set_mouse_captured, InputMode, LookDelta, PlayerInput},
        render::{NosRenderTarget, NosScreenCamera},
        testing::{floor, key, player_camera, run, stop, test_app, test_app_with},
        widget::{element, PictureCursor, TextCommit, WidgetEvent, WidgetFocus, WidgetPart, WidgetPlugin, WidgetPointer, WidgetSays, WidgetType},
    };

    /// A player on a floor, with their camera, and a game that walks on W and
    /// looks with the mouse.
    fn game(mut app: App) -> (App, Entity, Entity) {
        let window = app.world_mut().spawn((Window::default(), PrimaryWindow)).id();
        let camera = app.world_mut().spawn(player_camera()).id();
        spawn_object(app.world_mut(), &floor());
        spawn_object(app.world_mut(), &LevelObjectData::new("Player", Transform::IDENTITY, ObjectKind::Player));
        let mut actions = app.world_mut().resource_mut::<InputActions>();
        actions.bind_key("Game", "Walk", KeyCode::KeyW, Vec3::X);
        actions.bind_key("Game", "Look", MouseAxis::XY, Vec3::ONE);
        actions.add_context("Game", 0, true);
        run(&mut app, 0.2);
        (app, window, camera)
    }

    fn down(app: &App, action: &str) -> bool {
        app.world().resource::<InputActions>().state(action).down
    }

    fn mouse(app: &App, window: Entity) -> (bool, bool) {
        let options = &app.world().get::<Window>(window).unwrap().cursor_options;
        (options.grab_mode != CursorGrabMode::None, options.visible)
    }

    fn draws(app: &App, camera: Entity) -> bool {
        app.world().get::<Camera>(camera).unwrap().is_active
    }

    #[test]
    fn another_camera_draws_from_where_the_players_was() {
        let (mut app, _, camera) = game(test_app(60.0));
        let eyes = *app.world().get::<GlobalTransform>(camera).unwrap();
        assert!(eyes.translation().y > 1.0);
        let view = detach_view(app.world_mut()).unwrap();
        assert!(draws(&app, view) && !draws(&app, camera));
        assert_eq!(app.world().get::<Transform>(view).unwrap().translation, eyes.translation());
        assert!(app.world().get::<GlobalTransform>(view).unwrap().translation().distance(eyes.translation()) < 1e-4, "at once");
        let fov = |e| match app.world().get::<Projection>(e) {
            Some(Projection::Perspective(lens)) => lens.fov,
            _ => panic!("a perspective view"),
        };
        assert_eq!(fov(view), fov(camera));
        assert_eq!(detach_view(app.world_mut()), None, "already");

        // Moved by the tool; the game's stays with the player.
        app.world_mut().get_mut::<Transform>(view).unwrap().translation.y = 20.0;
        run(&mut app, 0.1);
        assert_eq!(app.world().get::<Transform>(view).unwrap().translation.y, 20.0);
        assert!(app.world().get::<Transform>(camera).unwrap().translation.distance(eyes.translation()) < 0.01);

        return_to_player(app.world_mut());
        assert!(draws(&app, camera) && app.world().get_entity(view).is_err());
        assert!(!is_view_detached(app.world()));

        // Stop returns it too, and it can't be detached while editing.
        let view = detach_view(app.world_mut()).unwrap();
        stop(&mut app);
        assert!(draws(&app, camera) && app.world().get_entity(view).is_err());
        assert!(!is_view_detached(app.world()));
        assert_eq!(detach_view(app.world_mut()), None);
        assert!(!is_view_detached(app.world()));
    }

    /// The game destroys the player's camera while the view is detached: it draws
    /// again after Stop, whether the view went back before or not.
    #[test]
    fn a_camera_destroyed_meanwhile_draws_again_after_stop() {
        for back_first in [true, false] {
            let (mut app, _, camera) = game(test_app(60.0));
            detach_view(app.world_mut()).unwrap();
            app.world_mut().entity_mut(camera).insert(Disabled); // what `world.despawn` does
            app.update();
            if back_first {
                return_to_player(app.world_mut());
                app.update();
            }
            stop(&mut app);
            assert!(!app.world().entity(camera).contains::<Disabled>());
            assert!(draws(&app, camera), "back first: {back_first}");
        }
    }

    #[test]
    fn without_a_players_camera_nothing_is_detached() {
        let (mut app, window, camera) = game(test_app(60.0));
        app.world_mut().despawn(camera);
        assert_eq!(detach_view(app.world_mut()), None);
        assert!(!is_view_detached(app.world()));
        assert_eq!(mouse(&app, window), (true, false), "still the game's");
    }

    #[test]
    fn the_player_does_nothing_meanwhile() {
        let (mut app, ..) = game(test_app(60.0));
        key(&mut app, KeyCode::KeyW, ButtonState::Pressed);
        app.update();
        assert!(down(&app, "Walk"));
        detach_view(app.world_mut());
        app.update();
        assert!(!down(&app, "Walk"), "held, it goes up for the game");
        key(&mut app, KeyCode::KeyW, ButtonState::Released);
        app.update();
        key(&mut app, KeyCode::KeyW, ButtonState::Pressed);
        app.world_mut().send_event(MouseMotion { delta: Vec2::X * 50.0 });
        app.update();
        assert!(!down(&app, "Walk"));
        assert_eq!(app.world().resource::<InputActions>().state("Look").value, Vec3::ZERO);
        // The tool reads both.
        assert!(app.world().resource::<ButtonInput<KeyCode>>().pressed(KeyCode::KeyW));
        assert_eq!(app.world().resource::<LookDelta>().0, Vec2::X * 50.0);
        // Also when the game lets go of its keys.
        set_input_mode(app.world_mut(), InputMode::Widgets);
        assert!(app.world().resource::<ButtonInput<KeyCode>>().pressed(KeyCode::KeyW));
        set_input_mode(app.world_mut(), InputMode::Game);

        // Back: the W the tool flew with doesn't walk until it's pressed again.
        return_to_player(app.world_mut());
        run(&mut app, 0.1);
        assert!(!down(&app, "Walk"));
        key(&mut app, KeyCode::KeyW, ButtonState::Released);
        app.update();
        key(&mut app, KeyCode::KeyW, ButtonState::Pressed);
        app.update();
        assert!(down(&app, "Walk"));
    }

    #[test]
    fn the_mouse_goes_back_as_the_game_last_asked() {
        let (mut app, window, _) = game(test_app(60.0));
        assert_eq!(mouse(&app, window), (true, false));
        detach_view(app.world_mut());
        assert_eq!(mouse(&app, window), (false, true), "the tool's, at once");
        assert!(is_mouse_captured(app.world()), "the game isn't told");
        return_to_player(app.world_mut());
        assert_eq!(mouse(&app, window), (true, false));

        // Freed by the game meanwhile, and taken again.
        detach_view(app.world_mut());
        set_mouse_captured(app.world_mut(), false);
        app.update();
        assert_eq!(mouse(&app, window), (false, true));
        return_to_player(app.world_mut());
        assert_eq!(mouse(&app, window), (false, true));
        detach_view(app.world_mut());
        set_mouse_captured(app.world_mut(), true);
        app.update();
        assert_eq!(mouse(&app, window), (false, true), "not taken from the tool");
        return_to_player(app.world_mut());
        assert_eq!(mouse(&app, window), (true, false));

        // Another mode, without a cursor, then the game's again.
        detach_view(app.world_mut());
        set_input_mode(app.world_mut(), InputMode::GameAndWidgets);
        run(&mut app, 0.1);
        assert_eq!(mouse(&app, window), (false, true), "the tool's cursor shows whatever the mode");
        return_to_player(app.world_mut());
        assert_eq!(mouse(&app, window), (false, false));
        app.world_mut().resource_mut::<PlayerInput>().show_mouse_cursor = true;
        app.update();
        assert_eq!(mouse(&app, window), (false, true));
        detach_view(app.world_mut());
        set_input_mode(app.world_mut(), InputMode::Game);
        app.update();
        assert_eq!(mouse(&app, window), (false, true));
        return_to_player(app.world_mut());
        assert_eq!(mouse(&app, window), (true, false));

        // Stopped while detached: free, for editing.
        detach_view(app.world_mut());
        stop(&mut app);
        assert_eq!(mouse(&app, window), (false, true));
    }

    /// The game with a text box on the screen that has the keyboard, and its name.
    fn typing_game() -> (App, Entity) {
        let mut app = test_app_with(60.0, WidgetPlugin);
        let size = Extent3d { width: 640, height: 480, depth_or_array_layers: 1 };
        let picture = Image::new_fill(size, TextureDimension::D2, &[0; 4], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
        let picture = app.world_mut().resource_mut::<Assets<Image>>().add(picture);
        app.world_mut().spawn((NosScreenCamera, Camera { target: RenderTarget::Image(picture.into()), ..default() }));
        app.world_mut().spawn((PictureOnScreen, GlobalZIndex(i32::MIN)));
        let root = element::create_on_screen(app.world_mut(), 0);
        let name = element::add(app.world_mut(), root, WidgetType::TextBox, "Name").unwrap();
        let (mut app, ..) = game(app);
        let mut parts = app.world_mut().query::<(Entity, &WidgetPart)>();
        let name = parts.iter(app.world()).find(|(_, p)| p.element == Some(name)).map(|(e, _)| e).unwrap();
        app.world_mut().resource_mut::<WidgetFocus>().0 = Some(name);
        app.update();
        assert_eq!(app.world().resource::<WidgetFocus>().0, Some(name));
        (app, name)
    }

    #[test]
    fn a_text_box_lets_go_of_the_keyboard_unless_the_game_is_held() {
        let (mut app, name) = typing_game();
        let focus = |app: &App| app.world().resource::<WidgetFocus>().0;
        // Held: nothing of the game changes, there and back.
        set_held(app.world_mut(), true);
        app.update();
        detach_view(app.world_mut());
        run(&mut app, 0.1);
        return_to_player(app.world_mut());
        assert_eq!(focus(&app), Some(name));
        detach_view(app.world_mut());
        set_held(app.world_mut(), false);
        app.update();
        app.update();
        assert_eq!(focus(&app), None, "it goes on without the player");

        // Detached as it goes on: what was typed is told, as when the box is hidden.
        let (mut app, name) = typing_game();
        detach_view(app.world_mut());
        app.update();
        assert_eq!(focus(&app), None);
        let events = app.world().resource::<Events<WidgetEvent>>();
        let says = |e: &WidgetEvent| matches!(&e.says, WidgetSays::Committed(_, TextCommit::FocusLost));
        assert_eq!(events.iter_current_update_events().filter(|e| says(e)).count(), 1);
        return_to_player(app.world_mut());
        app.update();
        assert_eq!(focus(&app), None, "clicked again to type on");
        assert!(app.world().get_entity(name).is_ok());
    }

    #[test]
    fn the_picture_covers_the_games_widgets_and_the_mouse_isnt_on_them() {
        let (mut app, _) = typing_game();
        let order = |app: &mut App| {
            let mut pictures = app.world_mut().query_filtered::<&GlobalZIndex, With<PictureOnScreen>>();
            pictures.single(app.world()).unwrap().0
        };
        let size = UVec2::new(640, 480);
        let target = NosRenderTarget { image: default(), size, shown_at: size, scale: 1.0, screen: default() };
        app.insert_resource(target).insert_resource(PictureCursor::At(Some(Vec2::ONE)));
        set_input_mode(app.world_mut(), InputMode::GameAndWidgets);
        app.update();
        app.update();
        let pointed = |app: &App| app.world().resource::<WidgetPointer>().position.is_some();
        assert!(order(&mut app) == i32::MIN && pointed(&app));
        detach_view(app.world_mut());
        app.update();
        assert!(order(&mut app) == i32::MAX && !pointed(&app));
        return_to_player(app.world_mut());
        app.update();
        assert!(order(&mut app) == i32::MIN && pointed(&app));
    }
}
