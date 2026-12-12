//! The player: first / third person view (press V to toggle), keyboard and
//! mouse. Put [`PlayerController`] on an entity to control it; walking itself is
//! done by its [`Character`].

use std::collections::HashSet;

use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::{
    input::{common_conditions::input_just_pressed, mouse::AccumulatedMouseMotion, InputSystem},
    picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings},
    prelude::*,
    window::{CursorGrabMode, CursorMoved, PrimaryWindow},
};

use crate::{
    actor::{Interactions, PlaySet},
    character::{Character, CharacterMotion, Pawn},
    flashlight::Flashlight,
    hud::LookedAt,
    physics::ColliderOwner,
    shadows::Effect,
    EngineMode,
};

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<PlayerController>()
            .init_resource::<LookDelta>()
            .init_resource::<MouseCaptured>()
            .add_systems(
                PreUpdate,
                (
                    release_mouse.run_if(
                        in_state(EngineMode::Playing).and(input_just_pressed(KeyCode::Escape)),
                    ),
                    capture_mouse.run_if(
                        in_state(EngineMode::Playing).and(input_just_pressed(MouseButton::Left)),
                    ),
                    update_look_delta,
                )
                    .chain()
                    .after(InputSystem),
            )
            .add_systems(OnEnter(EngineMode::Playing), capture_mouse)
            .add_systems(OnExit(EngineMode::Playing), release_mouse)
            .add_systems(
                Update,
                (
                    (player_look, player_input, crate::widget::world::aim_at_widgets)
                        .chain()
                        .in_set(PlaySet::Input)
                        .before(crate::widget::WidgetSet::Controls),
                    player_camera.in_set(PlaySet::Camera),
                ),
            );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Reflect)]
pub enum ViewMode {
    #[default]
    FirstPerson,
    ThirdPerson,
}

/// Marks the character the player controls, and how they see it.
#[derive(Component, Clone, Debug, Reflect)]
#[require(Transform, Visibility, Character, Flashlight)]
pub struct PlayerController {
    pub view: ViewMode,
    /// Third person boom length.
    pub distance: f32,
    pub mouse_sensitivity: f32,
    /// How far away things can be used with E.
    pub reach: f32,
}

impl Default for PlayerController {
    fn default() -> Self {
        Self {
            view: ViewMode::FirstPerson,
            distance: 4.5,
            mouse_sensitivity: 0.0025,
            reach: 2.5,
        }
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

/// Whether the mouse turns the view while playing. Esc frees it, a click takes
/// it back.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseCaptured(pub bool);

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

fn set_cursor(windows: &mut Query<&mut Window, With<PrimaryWindow>>, grab: bool) {
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    window.cursor_options.grab_mode = match (grab, cfg!(target_os = "linux")) {
        (false, _) => CursorGrabMode::None,
        // X11 can't lock the cursor; confine it instead.
        (true, true) => CursorGrabMode::Confined,
        (true, false) => CursorGrabMode::Locked,
    };
    window.cursor_options.visible = !grab;
}

fn capture_mouse(
    mut captured: ResMut<MouseCaptured>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    captured.0 = true;
    set_cursor(&mut windows, true);
}

fn release_mouse(
    mut captured: ResMut<MouseCaptured>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    captured.0 = false;
    set_cursor(&mut windows, false);
}

fn player_look(
    look: Res<LookDelta>,
    keys: Res<ButtonInput<KeyCode>>,
    mut players: Query<(&mut PlayerController, &mut Character, &mut Pawn)>,
) {
    for (mut player, mut character, mut pawn) in &mut players {
        let delta = look.0 * player.mouse_sensitivity;
        pawn.yaw -= delta.x;
        pawn.pitch = (pawn.pitch - delta.y).clamp(-1.45, 1.45);
        if keys.just_pressed(KeyCode::KeyV) {
            player.view = match player.view {
                ViewMode::FirstPerson => ViewMode::ThirdPerson,
                ViewMode::ThirdPerson => ViewMode::FirstPerson,
            };
        }
        character.face_movement = player.view == ViewMode::ThirdPerson;
    }
}

fn player_input(
    keys: Res<ButtonInput<KeyCode>>,
    query: SpatialQuery,
    mut interactions: ResMut<Interactions>,
    mut looked_at: ResMut<LookedAt>,
    mut players: Query<(
        Entity,
        &Transform,
        &PlayerController,
        &Character,
        &mut Pawn,
        Option<&CharacterMotion>,
    )>,
    owners: Query<&ColliderOwner>,
    parents: Query<&ChildOf>,
) {
    let axis = |plus, minus| keys.pressed(plus) as i8 as f32 - keys.pressed(minus) as i8 as f32;
    for (entity, transform, player, character, mut pawn, motion) in &mut players {
        let wish = Vec3::new(
            axis(KeyCode::KeyD, KeyCode::KeyA),
            0.0,
            axis(KeyCode::KeyS, KeyCode::KeyW),
        );
        pawn.movement = Quat::from_rotation_y(pawn.yaw) * wish.normalize_or_zero();
        pawn.run = keys.pressed(KeyCode::ShiftLeft);
        pawn.jump = keys.just_pressed(KeyCode::Space);

        // What's in front of the eyes; E uses it.
        let own_body = motion.map(|m| m.body);
        let filter = SpatialQueryFilter::from_excluded_entities(own_body);
        let eye = transform.translation + Vec3::Y * character.eye_height;
        let look = Quat::from_euler(EulerRot::YXZ, pawn.yaw, pawn.pitch, 0.0);
        let forward = Dir3::new(look * Vec3::NEG_Z).unwrap_or(Dir3::NEG_Z);
        let object = query
            .cast_ray(eye, forward, player.reach, true, &filter)
            .and_then(|hit| owners.get(hit.entity).ok())
            .map(|owner| parents.root_ancestor(owner.0));
        // Its class fills in the prompt.
        *looked_at = LookedAt { object, prompt: String::new() };
        if let Some(object) = object.filter(|_| keys.just_pressed(KeyCode::KeyE)) {
            interactions.0.push((object, entity));
        }
    }
}

fn player_camera(
    mut ray_cast: MeshRayCast,
    players: Query<(Entity, &Transform, &PlayerController, &Character, &Pawn), Without<PlayerCamera>>,
    mut cameras: Query<&mut Transform, With<PlayerCamera>>,
    children: Query<&Children>,
    decals: Query<(), With<Effect>>,
) {
    let Some((player_entity, player, p, character, pawn)) = players.iter().next() else {
        return;
    };
    let pivot = player.translation + Vec3::Y * character.eye_height;
    let look = Quat::from_euler(EulerRot::YXZ, pawn.yaw, pawn.pitch, 0.0);

    let camera_transform = match p.view {
        ViewMode::FirstPerson => Transform::from_translation(pivot).with_rotation(look),
        ViewMode::ThirdPerson => {
            // Pull the camera in if level geometry is in the way.
            let back = look * Vec3::Z;
            let mut distance = p.distance;
            let mut excluded: HashSet<Entity> = children.iter_descendants(player_entity).collect();
            excluded.insert(player_entity);
            let filter = |e: Entity| !excluded.contains(&e) && !decals.contains(e);
            let settings = MeshRayCastSettings::default().with_filter(&filter);
            if let Ok(dir) = Dir3::new(back) {
                if let Some((_, hit)) = ray_cast.cast_ray(Ray3d::new(pivot, dir), &settings).first() {
                    distance = distance.min((hit.distance - 0.2).max(0.3));
                }
            }
            Transform::from_translation(pivot + back * distance).looking_at(pivot, Vec3::Y)
        }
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

    fn yaw(app: &App, player: Entity) -> f32 {
        app.world().get::<Pawn>(player).unwrap().yaw
    }

    fn grab(app: &App, window: Entity) -> CursorGrabMode {
        app.world().get::<Window>(window).unwrap().cursor_options.grab_mode
    }

    #[test]
    fn esc_frees_the_mouse_and_a_click_takes_it_back() {
        let (mut app, window, player) = app();
        assert_ne!(grab(&app, window), CursorGrabMode::None);
        key(&mut app, KeyCode::Escape, ButtonState::Pressed);
        app.update();
        assert_eq!(grab(&app, window), CursorGrabMode::None);
        app.world_mut().send_event(MouseMotion { delta: Vec2::X * 50.0 });
        app.update();
        assert_eq!(yaw(&app, player), 0.0);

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
        assert!(yaw(&app, player) < -0.1);

        stop(&mut app);
        assert!(app.world().get::<Window>(window).unwrap().cursor_options.visible);
    }
}
