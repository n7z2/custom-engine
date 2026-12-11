//! What's drawn over the picture while playing: a dot in the middle and what E
//! does with the thing you look at. In the same low resolution as the picture.

use bevy::prelude::*;

use crate::{
    actor::PlaySet,
    player::{PlayerCamera, PlayerController, ViewMode},
    render::Ps2Camera,
    EngineMode,
};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HudSettings>()
            .add_systems(OnExit(EngineMode::Playing), remove_hud)
            .add_systems(Update, update_hud.after(PlaySet::Camera).run_if(in_state(EngineMode::Playing)));
    }
}

#[derive(Resource, Clone, Debug)]
pub struct HudSettings {
    pub crosshair: bool,
    pub prompt: bool,
}

impl Default for HudSettings {
    fn default() -> Self {
        Self { crosshair: true, prompt: true }
    }
}

/// What the player looks at within reach, and what E does with it: "Open".
/// Empty if it does nothing. From [`Actor::prompt`](crate::actor::Actor::prompt).
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct LookedAt {
    pub object: Option<Entity>,
    pub prompt: String,
}

#[derive(Component)]
struct Hud;
#[derive(Component)]
struct Crosshair;
#[derive(Component)]
struct Prompt;

const WHITE: Color = Color::srgb(0.92, 0.92, 0.88);

fn remove_hud(mut commands: Commands, huds: Query<Entity, With<Hud>>) {
    for hud in &huds {
        commands.entity(hud).despawn();
    }
}

#[allow(clippy::type_complexity)]
fn update_hud(
    mut commands: Commands,
    settings: Res<HudSettings>,
    looked_at: Res<LookedAt>,
    players: Query<&PlayerController>,
    cameras: Query<Entity, (With<PlayerCamera>, With<Ps2Camera>)>,
    huds: Query<(), With<Hud>>,
    mut crosshair: Query<(&mut Node, &mut BackgroundColor, &mut Visibility), With<Crosshair>>,
    mut prompt: Query<(&mut Text, &mut Visibility), (With<Prompt>, Without<Crosshair>)>,
) {
    if huds.is_empty() {
        if let Some(camera) = cameras.iter().next() {
            spawn_hud(&mut commands, camera);
        }
        return;
    }
    let shown = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    let usable = !looked_at.prompt.is_empty();
    let first_person = players.iter().any(|p| p.view == ViewMode::FirstPerson);
    for (mut node, mut color, mut visibility) in &mut crosshair {
        visibility.set_if_neq(shown(settings.crosshair && first_person));
        let size = Val::Px(if usable { 6.0 } else { 3.0 });
        if node.width != size {
            (node.width, node.height) = (size, size);
            color.0 = WHITE.with_alpha(if usable { 0.95 } else { 0.4 });
        }
    }
    for (mut text, mut visibility) in &mut prompt {
        visibility.set_if_neq(shown(settings.prompt && usable && !players.is_empty()));
        if usable {
            text.set_if_neq(Text(format!("[E] {}", looked_at.prompt)));
        }
    }
}

fn spawn_hud(commands: &mut Commands, camera: Entity) {
    let all = Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        position_type: PositionType::Absolute,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    // Not a mouse target: the editor and the game's camera come first.
    commands.spawn((Hud, all.clone(), Pickable::IGNORE, UiTargetCamera(camera))).with_children(|hud| {
        let dot = Node { width: Val::Px(3.0), height: Val::Px(3.0), ..default() };
        hud.spawn((Crosshair, dot, BackgroundColor(WHITE.with_alpha(0.4)), Pickable::IGNORE));
        hud.spawn((all, Pickable::IGNORE)).with_child((
            Prompt,
            Text::default(),
            TextFont { font_size: 24.0, font_smoothing: bevy::text::FontSmoothing::None, ..default() },
            TextColor(WHITE),
            TextShadow { offset: Vec2::splat(2.0), color: Color::BLACK },
            Node { top: Val::Percent(12.0), ..default() },
            Visibility::Hidden,
            Pickable::IGNORE,
        ));
    });
}
