//! The player's flashlight: F switches it on and off.

use bevy::prelude::*;

use crate::{
    actor::{PlaySet, StopSet},
    character::{Character, Pawn},
    player::PlayerController,
    render::Ps2SpotLight,
    EngineMode,
};

pub struct FlashlightPlugin;

impl Plugin for FlashlightPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Flashlight>()
            .add_systems(
                Update,
                (
                    // Not while a text box has the keys (after the controls, which take them),
                    // nor while only widgets get them.
                    toggle
                        .in_set(PlaySet::Input)
                        .after(crate::widget::WidgetSet::Controls)
                        .run_if(not(crate::widget::text_box_has_keys).and(not(crate::player::widgets_only))),
                    aim.in_set(PlaySet::Camera),
                ),
            )
            .add_systems(OnExit(EngineMode::Playing), put_away.in_set(StopSet::Cleanup));
    }
}

/// On every player. Game code can change it with `components.get_mut::<Flashlight>`.
#[derive(Component, Clone, Debug, Reflect)]
pub struct Flashlight {
    /// Whether the player has one at all.
    pub owned: bool,
    pub on: bool,
    pub light: Ps2SpotLight,
    /// How quickly the beam follows the view. Lower feels heavier.
    pub follow_speed: f32,
}

impl Default for Flashlight {
    fn default() -> Self {
        Self {
            owned: true,
            on: false,
            light: default(),
            follow_speed: 14.0,
        }
    }
}

/// The light itself, while playing.
#[derive(Component)]
struct Beam {
    owner: Entity,
}

/// From the eyes: held low and to the right.
const HAND: Vec3 = Vec3::new(0.2, -0.25, 0.0);

fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    mut players: Query<&mut Flashlight, With<PlayerController>>,
) {
    if keys.just_pressed(KeyCode::KeyF) {
        for mut flashlight in &mut players {
            flashlight.on = flashlight.owned && !flashlight.on;
        }
    }
}

fn aim(
    mut commands: Commands,
    time: Res<Time>,
    players: Query<(Entity, &Transform, &Pawn, &Character, &Flashlight), Without<Beam>>,
    mut beams: Query<(Entity, &Beam, &mut Transform, &mut Ps2SpotLight)>,
) {
    for (entity, beam, mut transform, mut light) in &mut beams {
        match players.get(beam.owner) {
            Ok((_, player, pawn, character, flashlight)) if flashlight.on => {
                let s = 1.0 - (-flashlight.follow_speed * time.delta_secs()).exp();
                let held = held(player, pawn, character);
                transform.translation = held.translation;
                transform.rotation = transform.rotation.slerp(held.rotation, s);
                *light = flashlight.light.clone();
            }
            _ => commands.entity(entity).despawn(),
        }
    }
    for (owner, player, pawn, character, flashlight) in &players {
        if flashlight.on && !beams.iter().any(|(_, beam, ..)| beam.owner == owner) {
            let at = held(player, pawn, character);
            commands.spawn((Beam { owner }, flashlight.light.clone(), at));
        }
    }
}

fn held(player: &Transform, pawn: &Pawn, character: &Character) -> Transform {
    let look = Quat::from_euler(EulerRot::YXZ, pawn.yaw, pawn.pitch, 0.0);
    let eyes = player.translation + Vec3::Y * character.eye_height;
    Transform::from_translation(eyes + look * HAND).with_rotation(look)
}

fn put_away(
    mut commands: Commands,
    beams: Query<Entity, With<Beam>>,
    mut players: Query<&mut Flashlight>,
) {
    for beam in &beams {
        commands.entity(beam).despawn();
    }
    for mut flashlight in &mut players {
        *flashlight = default();
    }
}

#[cfg(test)]
mod tests {
    use bevy::input::ButtonState;

    use super::*;
    use crate::{
        level::{spawn_object, LevelObjectData, ObjectKind},
        testing::{floor, key, run, stop, test_app},
    };

    #[test]
    fn f_switches_it_and_it_follows_the_view() {
        let mut app = test_app(60.0);
        spawn_object(app.world_mut(), &floor());
        let player = LevelObjectData::new("Player", Transform::IDENTITY, ObjectKind::Player);
        let player = spawn_object(app.world_mut(), &player);
        run(&mut app, 0.2);
        let mut beams = app.world_mut().query_filtered::<&Transform, With<Ps2SpotLight>>();
        assert_eq!(beams.iter(app.world()).count(), 0);

        let press = |app: &mut App| {
            key(app, KeyCode::KeyF, ButtonState::Pressed);
            run(app, 0.05);
            key(app, KeyCode::KeyF, ButtonState::Released);
            run(app, 0.05);
        };
        press(&mut app);
        app.world_mut().get_mut::<Pawn>(player).unwrap().yaw = 1.0;
        run(&mut app, 0.05);
        let mut turned = |app: &mut App| {
            let beam = beams.single(app.world()).unwrap();
            beam.rotation.to_euler(EulerRot::YXZ).0
        };
        let early = turned(&mut app);
        assert!(early > 0.1 && early < 0.95, "lags behind: {early}");
        run(&mut app, 1.0);
        assert!((turned(&mut app) - 1.0).abs() < 0.01);

        press(&mut app);
        assert_eq!(beams.iter(app.world()).count(), 0);
        press(&mut app);
        stop(&mut app);
        assert_eq!(beams.iter(app.world()).count(), 0);
        assert!(!app.world().get::<Flashlight>(player).unwrap().on);
    }

    #[test]
    fn f_typed_into_a_text_box_leaves_it_alone() {
        use crate::widget::{input::ControlKind, WidgetControl, WidgetFocus};
        let mut app = test_app(60.0);
        spawn_object(app.world_mut(), &floor());
        let player = LevelObjectData::new("Player", Transform::IDENTITY, ObjectKind::Player);
        let player = spawn_object(app.world_mut(), &player);
        run(&mut app, 0.2);
        // A text box with the keys (a stand-in for a drawn one).
        let world = app.world_mut();
        let kind = ControlKind::TextBox { look: default(), typed: Entity::PLACEHOLDER, hint: Entity::PLACEHOLDER };
        let text_box = world.spawn(WidgetControl { widget: Entity::PLACEHOLDER, hovered: false, held: false, kind }).id();
        world.insert_resource(WidgetFocus(Some(text_box)));
        let press = |app: &mut App| {
            key(app, KeyCode::KeyF, ButtonState::Pressed);
            run(app, 0.05);
            key(app, KeyCode::KeyF, ButtonState::Released);
            run(app, 0.05);
        };
        press(&mut app);
        assert!(!app.world().get::<Flashlight>(player).unwrap().on);
        app.world_mut().resource_mut::<WidgetFocus>().0 = None;
        press(&mut app);
        assert!(app.world().get::<Flashlight>(player).unwrap().on);
        stop(&mut app);
    }
}
