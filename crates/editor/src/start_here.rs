//! Start Here, in the viewport's right-click menu while editing (Unreal: Play From
//! Here): plays with the player standing at the spot that was clicked, looking the
//! way the editor's camera does. Only where they begin: the level isn't changed, so
//! there's nothing to undo, and Stop has them where the level does.
//!
//! The menu: a right-click that didn't fly the camera, or the keyboard's menu key
//! (or Shift+F10, Windows' own) with the mouse over the view. Where nobody could
//! stand the line is greyed out and says why ([`place_under`]).
//!
//! The engine's parts: `nos_engine::character::place_to_stand` finds where they
//! stand, and `nos_engine::actor::start_play_at` has them there between the last
//! frame of editing and the first of play.

use bevy::prelude::*;
use bevy_egui::egui;
use nos_engine::{
    actor::start_play_at,
    character::{place_to_stand, NoPlace},
    player::PlayerController,
    prelude::*,
};

use crate::{
    camera::EditorCamera,
    detach,
    theme::{self, icons},
    ui::EditorState,
    viewport::ViewportSettings,
};

const LABEL: &str = "Start Here";

// Why the line is greyed out.
const NO_PLAYER: &str = "The level has no player: Create > Characters > Player";
const NOTHING_THERE: &str = "Nothing to stand on there";
const NO_FLOOR: &str = "No floor below that spot";
const NO_ROOM: &str = "Not enough room to stand there";

/// The viewport's right-click menu, open.
pub struct ViewportMenu {
    at: egui::Pos2,
    /// Where the player would stand, or why not.
    place: Result<Transform, &'static str>,
    /// Opened with the keyboard: its line has the keys, Enter chooses it.
    give_focus: bool,
}

/// Where the player is as play starts, asked for by Start Here.
#[derive(Resource)]
struct StartPlace(Transform);

pub fn build(app: &mut App) {
    // After the level was looked at for undo and autosave (`OnExit`), before
    // anything of the game starts (`OnEnter`).
    app.add_systems(OnTransition { exited: EngineMode::Editing, entered: EngineMode::Playing }, put_player);
}

/// Play, from the next frame, with the player at `place`. Nothing if it's playing.
pub fn play_from(world: &mut World, place: Transform) {
    if *world.resource::<State<EngineMode>>().get() == EngineMode::Editing {
        detach::play(world, false);
        world.insert_resource(StartPlace(place));
    }
}

/// Play was pressed some other way: the player starts where the level has them.
pub fn forget_place(world: &mut World) {
    world.remove_resource::<StartPlace>();
}

fn put_player(world: &mut World) {
    let Some(StartPlace(place)) = world.remove_resource() else { return };
    let mut players = world.query_filtered::<Entity, With<PlayerController>>();
    if let Some(player) = players.iter(world).next() {
        start_play_at(world, player, place);
    }
}

// ---------------------------------------------------------------------------
// The menu
// ---------------------------------------------------------------------------

/// How far, in metres, the camera can have flown for its right-click to be one.
const STILL: f32 = 0.05;

/// How far the mouse can have turned it, in pixels: as much as a hand's shake does.
const STILL_PIXELS: f32 = 8.0;

/// Whether the right button was clicked over the view just now, and not held to
/// fly or look around: `pressed_at` is how the camera was as it went down. `camera` is none in
/// the views from above and the sides, where only the mouse moves the view.
/// `per_pixel`: how far a pixel of the mouse turns it ([`CameraPreferences`]).
///
/// [`CameraPreferences`]: crate::preferences::CameraPreferences::look_per_pixel
pub fn right_clicked(
    ui: &egui::Ui,
    over_picture: bool,
    camera: Option<Transform>,
    per_pixel: Vec2,
    pressed_at: &mut Option<Option<Transform>>,
) -> bool {
    let (pressed, released, clicked) = ui.input(|i| {
        let right = egui::PointerButton::Secondary;
        (i.pointer.button_pressed(right), i.pointer.button_released(right), i.pointer.button_clicked(right))
    });
    if pressed {
        *pressed_at = over_picture.then_some(camera);
    }
    if !released {
        return false;
    }
    let Some(from) = pressed_at.take() else { return false };
    let flown = from.zip(camera).is_some_and(|(from, to)| {
        let shake = per_pixel.abs().max_element() * STILL_PIXELS;
        from.translation.distance(to.translation) > STILL || from.rotation.angle_between(to.rotation) > shake
    });
    clicked && over_picture && !flown
}

/// Whether the key that opens the menu under the mouse was pressed.
pub fn menu_key(keys: &ButtonInput<KeyCode>) -> bool {
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    keys.just_pressed(KeyCode::ContextMenu) || shift && keys.just_pressed(KeyCode::F10)
}

/// Opens the menu at `at` of the interface, for what's at `pixel` of the picture.
pub fn open_menu(world: &mut World, at: egui::Pos2, pixel: Vec2, with_key: bool) {
    let mut cameras = world.query_filtered::<(&Camera, &GlobalTransform), With<EditorCamera>>();
    let ray = cameras.single(world).ok().and_then(|(camera, at)| camera.viewport_to_world(at, pixel).ok());
    let place = ray.map_or(Err(NOTHING_THERE), |ray| place_under(world, ray));
    world.resource_mut::<EditorState>().viewport_menu = Some(ViewportMenu { at, place, give_focus: with_key });
}

/// Draws the menu if it's open; gives where to play from once that's chosen.
pub fn show_menu(ctx: &egui::Context, menu: &mut Option<ViewportMenu>) -> Option<Transform> {
    let open = menu.as_mut()?;
    let (place, focus) = (open.place, std::mem::take(&mut open.give_focus));
    let shown = theme::menu_at(ctx, egui::Id::new("viewport_menu"), open.at, |ui| {
        ui.set_min_width(200.0);
        theme::menu_heading(ui, "PLAY");
        let line = theme::menu_line(ui, icons::PERSON_SIMPLE_WALK, LABEL, "", place.is_ok(), place.err().unwrap_or_default());
        if focus {
            line.request_focus();
        }
        match place {
            Ok(_) => line.on_hover_text("Play with the player starting at this spot").clicked(),
            Err(_) => false,
        }
    });
    let elsewhere = |i: &egui::InputState| i.pointer.any_pressed() && i.pointer.interact_pos().is_none_or(|p| !shown.response.rect.contains(p));
    if shown.inner || ctx.input(|i| elsewhere(i) || i.key_pressed(egui::Key::Escape)) {
        *menu = None;
    }
    place.ok().filter(|_| shown.inner)
}

/// Where the player stands for a click on what's seen along `ray`, or why they can't
/// ([`place_to_stand`]). What's hidden in the editor is looked through, as in
/// picking; in play it's there, so it counts for where they stand.
///
/// They look the way the camera does, level. In the views from above and the sides
/// that's no way to look, so it's the way the level has them turned.
fn place_under(world: &mut World, ray: Ray3d) -> Result<Transform, &'static str> {
    let mut players = world.query_filtered::<(Entity, &Transform), With<PlayerController>>();
    let (player, has) = players.iter(world).next().map(|(player, has)| (player, *has)).ok_or(NO_PLAYER)?;
    let feet = place_to_stand(world, player, ray).map_err(|why| match why {
        NoPlace::NoCharacter => NO_PLAYER,
        NoPlace::NothingThere => NOTHING_THERE,
        NoPlace::NoFloor => NO_FLOOR,
        NoPlace::NoRoom => NO_ROOM,
    })?;
    let has_depth = !world.resource::<ViewportSettings>().view.is_ortho();
    let looking = world.query::<&EditorCamera>().single(world).ok().filter(|_| has_depth);
    let rotation = looking.map_or(has.rotation, |camera| Quat::from_rotation_y(camera.yaw));
    Ok(Transform { translation: feet, rotation, scale: has.scale })
}

#[cfg(test)]
mod tests {
    use nos_engine::{
        level::{collect_level, spawn_object, LevelObjectData},
        testing::{run, solid, stop},
    };

    use super::*;
    use crate::{
        history::{EditorHistory, HistoryRequest},
        keep::tests::{editor, find, history, keep_these, level, undo_or_redo},
        menu::{self, MenuCommand},
        preferences::CameraPreferences,
        viewport::ViewType,
    };

    fn app() -> App {
        let mut app = editor();
        app.init_resource::<ViewportSettings>();
        build(&mut app);
        app
    }

    /// Where a click on what's seen from `from` toward `to` has the player stand.
    fn click(app: &mut App, from: [f32; 3], to: [f32; 3]) -> Result<Transform, &'static str> {
        let (from, to) = (Vec3::from(from), Vec3::from(to));
        let ray = Ray3d::new(from, Dir3::new(to - from).unwrap());
        place_under(app.world_mut(), ray)
    }

    fn cube(size: [f32; 3], at: [f32; 3]) -> LevelObjectData {
        solid(Shape::Cuboid { size }, Transform::from_translation(at.into()))
    }

    fn player(app: &mut App) -> Transform {
        let player = find(app, "Player");
        *app.world().get::<Transform>(player).unwrap()
    }

    #[test]
    fn plays_from_there_and_the_level_stays_as_it_was() {
        let mut app = app();
        app.world_mut().query::<&mut EditorCamera>().single_mut(app.world_mut()).unwrap().yaw = 1.2;
        let level = collect_level(app.world_mut(), "").objects;
        let place = click(&mut app, [-3.0, 5.0, 9.0], [-3.0, 0.0, 4.0]).unwrap();
        assert!(place.rotation.angle_between(Quat::from_rotation_y(1.2)) < 1e-3, "as the camera looks");
        play_from(app.world_mut(), place);
        app.update();
        assert_eq!(*app.world().resource::<State<EngineMode>>().get(), EngineMode::Playing);
        for _ in 0..30 {
            let at = player(&mut app).translation;
            assert!(at.distance(place.translation) < 0.05, "in every frame: {at}");
            app.update();
        }
        // Asked for again while playing, it's nothing.
        play_from(app.world_mut(), Transform::IDENTITY);
        assert!(app.world().get_resource::<StartPlace>().is_none());
        stop(&mut app);
        run(&mut app, 0.1);
        assert_eq!(collect_level(app.world_mut(), "").objects, level);
        let history = app.world().resource::<EditorHistory>();
        assert!(!history.unsaved() && history.next_label(HistoryRequest::Undo).is_none());

        // It was for that play only, and Simulate in the same frame has them at home.
        for command in [None, Some(MenuCommand::Simulate)] {
            if let Some(command) = command {
                play_from(app.world_mut(), place);
                menu::run(app.world_mut(), command);
            } else {
                menu::run(app.world_mut(), MenuCommand::Play);
            }
            run(&mut app, 0.1);
            let at = player(&mut app).translation;
            assert!(at.distance(Vec3::Z * 8.0) < 0.05, "{command:?}: {at}");
            stop(&mut app);
        }
    }

    /// Keep Changes on the player: the spot is theirs in the level, as one step.
    #[test]
    fn kept_the_spot_is_the_levels() {
        let mut app = app();
        let before = level(&mut app);
        let place = click(&mut app, [-3.0, 5.0, 9.0], [-3.0, 0.0, 4.0]).unwrap();
        play_from(app.world_mut(), place);
        run(&mut app, 0.2);
        let (kept, _) = keep_these(&mut app, &["Player"]);
        assert_eq!(kept, "Kept Player");
        stop(&mut app);
        run(&mut app, 0.1);
        assert!(player(&mut app).translation.distance(place.translation) < 0.05);
        let (step, unsaved) = history(&app);
        assert!(step.is_some() && unsaved, "{step:?}");
        undo_or_redo(&mut app, MenuCommand::Undo);
        assert_eq!(level(&mut app), before);
        assert_eq!(history(&app).0, None, "one step");
    }

    /// Where they stand is the engine's to find (its own tests); here, what the menu
    /// is told, and which way they look.
    #[test]
    fn the_spot_the_look_and_the_reasons() {
        let mut app = app();
        spawn_object(app.world_mut(), &LevelObjectData { hidden_in_editor: true, ..cube([1.0; 3], [4.0, 0.5, 12.0]) });
        spawn_object(app.world_mut(), &cube([1.0, 6.0, 1.0], [30.0, 3.0, 0.0]));
        for x in [-12.0, -13.5] {
            spawn_object(app.world_mut(), &cube([1.0, 3.0, 4.0], [x, 1.5, 0.0]));
        }
        run(&mut app, 0.1);
        let at = |place: Result<Transform, &'static str>| place.unwrap().translation;
        assert!(at(click(&mut app, [2.0, 5.0, 5.0], [2.0, 0.0, 5.0])).distance(Vec3::new(2.0, 0.0, 5.0)) < 0.01);
        // Hidden here, but it's there in play: on top of it.
        assert!(at(click(&mut app, [4.0, 5.0, 12.0], [4.0, 0.0, 12.0])).distance(Vec3::new(4.0, 1.0, 12.0)) < 0.01);
        assert_eq!(click(&mut app, [2.0, 5.0, 5.0], [2.0, 9.0, 5.0]), Err(NOTHING_THERE), "the sky");
        assert_eq!(click(&mut app, [25.0, 4.0, 0.0], [30.0, 4.0, 0.0]), Err(NO_FLOOR));
        assert_eq!(click(&mut app, [-12.75, 5.0, 0.0], [-12.75, 0.0, 0.0]), Err(NO_ROOM));

        // From above there's no way to look: as the level has them.
        let home = find(&mut app, "Player");
        app.world_mut().get_mut::<Transform>(home).unwrap().rotation = Quat::from_rotation_y(-2.0);
        app.world_mut().resource_mut::<ViewportSettings>().view = ViewType::Top;
        let place = click(&mut app, [2.0, 500.0, 5.0], [2.0, 0.0, 5.0]).unwrap();
        assert!(place.rotation.angle_between(Quat::from_rotation_y(-2.0)) < 1e-3);

        app.world_mut().despawn(home);
        assert_eq!(click(&mut app, [2.0, 5.0, 5.0], [2.0, 0.0, 5.0]), Err(NO_PLAYER));
    }

    fn frame(ctx: &egui::Context, events: Vec<egui::Event>, add: &mut dyn FnMut(&mut egui::Ui)) {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let input = egui::RawInput { events, screen_rect: Some(screen), ..default() };
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| add(ui));
        });
    }

    fn button(pos: egui::Pos2, button: egui::PointerButton, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos, button, pressed, modifiers: default() }
    }

    #[test]
    fn a_right_click_opens_it_but_not_flying() {
        let ctx = egui::Context::default();
        let at = egui::pos2(300.0, 300.0);
        // Pressed over the picture or not, how far the camera flew meanwhile and how
        // many pixels the mouse turned it, at a sensitivity in percent.
        let click_at = |sensitivity: f32, over: bool, ortho: bool, flown: f32, pixels: f32| {
            let per_pixel = CameraPreferences { mouse_sensitivity: sensitivity, invert_look: true, ..default() }.look_per_pixel();
            let turned = per_pixel.x * pixels;
            let (mut pressed_at, mut opened) = (None, false);
            let down = vec![egui::Event::PointerMoved(at), button(at, egui::PointerButton::Secondary, true)];
            let up = vec![button(at, egui::PointerButton::Secondary, false)];
            for (events, by) in [(down, 0.0), (up, 1.0)] {
                let moved = Transform::from_xyz(flown * by, 0.0, 0.0).with_rotation(Quat::from_rotation_y(turned * by));
                let camera = (!ortho).then_some(moved);
                frame(&ctx, events, &mut |ui| opened |= right_clicked(ui, over, camera, per_pixel, &mut pressed_at));
            }
            opened
        };
        let click = |over, ortho, flown, pixels| click_at(100.0, over, ortho, flown, pixels);
        assert!(click(true, false, 0.0, 0.0) && click(true, false, 0.01, 4.0) && click(true, true, 0.0, 0.0));
        assert!(!click(true, false, 0.5, 0.0), "flew with the keys");
        assert!(!click(true, false, 0.0, 40.0), "looked around");
        // A hand shakes as much at any sensitivity (Preferences go from 10 to 400).
        for sensitivity in [10.0, 400.0] {
            assert!(click_at(sensitivity, true, false, 0.0, 6.0) && !click_at(sensitivity, true, false, 0.0, 12.0), "{sensitivity}");
        }
        assert!(!click(false, false, 0.0, 0.0), "over a panel");
    }

    #[test]
    fn the_menu_is_chosen_from_and_closes() {
        let at = egui::pos2(300.0, 300.0);
        let spot = Transform::from_xyz(1.0, 2.0, 3.0);
        let line = at + egui::vec2(60.0, 34.0);
        // Opens it, then each list of events is a frame; gives what was chosen and
        // whether it's still open.
        let run = |place: Result<Transform, &'static str>, give_focus: bool, events: Vec<Vec<egui::Event>>| {
            let ctx = egui::Context::default();
            ctx.set_fonts(theme::fonts());
            let (mut menu, mut chosen) = (Some(ViewportMenu { at, place, give_focus }), None);
            for events in [vec![], vec![], vec![]].into_iter().chain(events) {
                let mut now = None;
                frame(&ctx, events, &mut |ui| now = now.or(show_menu(ui.ctx(), &mut menu)));
                chosen = chosen.or(now);
            }
            (chosen, menu.is_some())
        };
        let click = |at| vec![vec![egui::Event::PointerMoved(at)], vec![button(at, egui::PointerButton::Primary, true)], vec![button(at, egui::PointerButton::Primary, false)]];
        let key = |key| vec![vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: default() }]];
        assert_eq!(run(Ok(spot), false, vec![]), (None, true));
        assert_eq!(run(Ok(spot), false, click(line)), (Some(spot), false));
        assert_eq!(run(Err(NO_FLOOR), false, click(line)), (None, true), "greyed out");
        assert_eq!(run(Ok(spot), false, click(egui::pos2(50.0, 50.0))), (None, false));
        assert_eq!(run(Ok(spot), false, key(egui::Key::Escape)), (None, false));
        assert_eq!(run(Ok(spot), true, key(egui::Key::Enter)), (Some(spot), false), "with the keyboard");
        assert_eq!(run(Ok(spot), false, key(egui::Key::Enter)), (None, true), "Enter isn't its, opened with the mouse");
    }
}
