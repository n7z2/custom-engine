//! Widget animations: parts of a widget that blink, fade or move over a few
//! seconds, made in the designer and played from code (Unreal: widget animations).
//!
//! An animation's tracks name the parts they change. Fading changes how see-through
//! a part is, with everything inside it; moving shifts it from where its panel put
//! it, without moving anything else.

use std::collections::HashMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::{build::show_widgets, ShownWidget, WidgetPart, WidgetRoot};

pub(super) fn build(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (start_on_show, animate).chain().after(show_widgets).before(bevy::ui::UiSystem::Prepare),
    );
}

/// Changes to parts of a widget over `length` seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetAnimation {
    /// To play it by: "Blink", "FadeIn".
    pub name: String,
    pub length: f32,
    /// Starts again at the end; otherwise it stays as it ends.
    pub looping: bool,
    /// Plays as soon as the widget is shown.
    pub autoplay: bool,
    pub tracks: Vec<Track>,
}

impl Default for WidgetAnimation {
    fn default() -> Self {
        Self { name: "Animation".into(), length: 1.0, looping: false, autoplay: false, tracks: Vec::new() }
    }
}

/// One change to the parts with this name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub part: String,
    pub change: Change,
    /// How the change speeds up and slows down (fades and moves).
    pub ease: Ease,
}

impl Default for Track {
    fn default() -> Self {
        Self { part: String::new(), change: Change::Fade { from: 1.0, to: 0.0 }, ease: Ease::Linear }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Change {
    /// Shown for the first `shown` part (0 to 1) of every `every` seconds, else gone.
    Blink { every: f32, shown: f32 },
    /// From one opacity to another: 1 is solid, 0 is gone.
    Fade { from: f32, to: f32 },
    /// From one offset to another, in design pixels, x to the right and y down.
    Move { from: [f32; 2], to: [f32; 2] },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ease {
    #[default]
    Linear,
    /// Starts slowly.
    In,
    /// Ends slowly.
    Out,
    /// Starts and ends slowly.
    InOut,
}

impl Ease {
    /// `t` from 0 to 1, eased.
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Ease::Linear => t,
            Ease::In => t * t,
            Ease::Out => 1.0 - (1.0 - t) * (1.0 - t),
            Ease::InOut => t * t * (3.0 - 2.0 * t),
        }
    }
}

impl WidgetAnimation {
    /// How far through the change it is at `time`, 0 to 1.
    fn along(&self, time: f32) -> f32 {
        if self.length > 0.0 { (time / self.length).clamp(0.0, 1.0) } else { 1.0 }
    }

    /// The track's opacity at `time` seconds, if it fades or blinks.
    pub fn opacity(&self, track: &Track, time: f32) -> Option<f32> {
        match track.change {
            Change::Blink { every, shown } => {
                let into = if every > 0.0 { (time % every) / every } else { 0.0 };
                Some(if into < shown { 1.0 } else { 0.0 })
            }
            Change::Fade { from, to } => Some(from + (to - from) * track.ease.apply(self.along(time))),
            Change::Move { .. } => None,
        }
    }

    /// The track's offset at `time` seconds, if it moves.
    pub fn offset(&self, track: &Track, time: f32) -> Option<Vec2> {
        match track.change {
            Change::Move { from, to } => Some(Vec2::from(from).lerp(Vec2::from(to), track.ease.apply(self.along(time)))),
            _ => None,
        }
    }
}

/// On a [`ShownWidget`]: its animations that are playing, and how far in. Given
/// the widget's autoplay animations when it's first shown.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct WidgetPlayer {
    playing: Vec<(String, f32)>,
}

impl WidgetPlayer {
    /// Plays the animation from its start (`PlayAnimation`).
    pub fn play(&mut self, name: &str) {
        self.stop(name);
        self.playing.push((name.to_owned(), 0.0));
    }

    /// Stops it, and puts its parts back as they were (`StopAnimation`).
    pub fn stop(&mut self, name: &str) {
        self.playing.retain(|(n, _)| n != name);
    }

    pub fn stop_all(&mut self) {
        self.playing.clear();
    }

    /// Whether it's playing, or ended and holding its last moment.
    pub fn is_playing(&self, name: &str) -> bool {
        self.playing.iter().any(|(n, _)| n == name)
    }

    /// Seconds into it, if it's playing.
    pub fn time(&self, name: &str) -> Option<f32> {
        self.playing.iter().find(|(n, _)| n == name).map(|(_, t)| *t)
    }
}

/// The colours a faded part had before.
#[derive(Component, Clone, Debug)]
struct Unfaded {
    background: Option<Color>,
    border: Option<Color>,
    text: Option<Color>,
    image: Option<Color>,
    shadow: Option<Color>,
}

/// A part an animation moved.
#[derive(Component, Clone, Copy, Debug)]
struct Moved;

fn start_on_show(mut commands: Commands, shown: Query<(Entity, &ShownWidget), Without<WidgetPlayer>>) {
    for (entity, shown) in &shown {
        let mut player = WidgetPlayer::default();
        for animation in shown.widget.animations.iter().filter(|a| a.autoplay) {
            player.play(&animation.name);
        }
        commands.entity(entity).insert(player);
    }
}

type Looks<'a> = (
    Option<&'a mut BackgroundColor>,
    Option<&'a mut BorderColor>,
    Option<&'a mut TextColor>,
    Option<&'a mut ImageNode>,
    Option<&'a mut TextShadow>,
);

#[allow(clippy::too_many_arguments)]
fn animate(
    mut commands: Commands,
    time: Res<Time>,
    mut players: Query<(Entity, &ShownWidget, &mut WidgetPlayer, Option<&WidgetRoot>)>,
    parts: Query<(Entity, &WidgetPart)>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    mut looks: Query<Looks>,
    unfaded: Query<(Entity, &Unfaded)>,
    mut nodes: Query<(&mut Node, Has<Moved>), With<WidgetPart>>,
) {
    let root_of = |mut entity: Entity| {
        while let Ok(parent) = parents.get(entity) {
            entity = parent.parent();
        }
        entity
    };
    for (root, shown, mut player, built) in &mut players {
        let widget = &shown.widget;
        let find = |name: &str| widget.animations.iter().find(|a| a.name == name);
        // On through time.
        let step = time.delta_secs();
        player.playing.retain(|(name, _)| find(name).is_some());
        for (name, at) in &mut player.playing {
            let animation = find(name).unwrap();
            *at += step;
            if animation.looping && animation.length > 0.0 {
                *at %= animation.length;
            } else {
                *at = at.min(animation.length.max(0.0));
            }
        }
        let Some(built) = built else { continue };
        let scale = widget.scale(built.height);

        // The parts by name, and what the playing animations do to them.
        let mut by_name: HashMap<&str, Vec<Entity>> = HashMap::new();
        for (entity, part) in &parts {
            if !part.name.is_empty() && root_of(entity) == root {
                by_name.entry(part.name.as_str()).or_default().push(entity);
            }
        }
        let mut opacity: HashMap<Entity, f32> = HashMap::new();
        let mut offset: HashMap<Entity, Vec2> = HashMap::new();
        for (name, at) in &player.playing {
            let animation = find(name).unwrap();
            for track in &animation.tracks {
                for &part in by_name.get(track.part.as_str()).into_iter().flatten() {
                    if let Some(o) = animation.opacity(track, *at) {
                        // The part and everything inside it.
                        let mut stack = vec![part];
                        while let Some(e) = stack.pop() {
                            *opacity.entry(e).or_insert(1.0) *= o.clamp(0.0, 1.0);
                            stack.extend(children.get(e).into_iter().flatten());
                        }
                    }
                    if let Some(by) = animation.offset(track, *at) {
                        *offset.entry(part).or_default() += by;
                    }
                }
            }
        }

        // Back as they were, for what isn't faded now.
        for (entity, base) in &unfaded {
            if !opacity.contains_key(&entity) && root_of(entity) == root {
                set_alpha(looks.get_mut(entity).ok(), base, 1.0);
                commands.entity(entity).remove::<Unfaded>();
            }
        }
        for (&entity, &o) in &opacity {
            let Ok(now) = looks.get_mut(entity) else { continue };
            let base = match unfaded.get(entity) {
                Ok((_, base)) => base.clone(),
                Err(_) => {
                    let base = Unfaded {
                        background: now.0.as_ref().map(|c| c.0),
                        border: now.1.as_ref().map(|c| c.0),
                        text: now.2.as_ref().map(|c| c.0),
                        image: now.3.as_ref().map(|c| c.color),
                        shadow: now.4.as_ref().map(|c| c.color),
                    };
                    commands.entity(entity).insert(base.clone());
                    base
                }
            };
            set_alpha(Some(now), &base, o);
        }

        // Moved from where their panel put them, or back.
        for entity in by_name.values().flatten() {
            let Ok((mut node, moved)) = nodes.get_mut(*entity) else { continue };
            match offset.get(entity) {
                Some(by) => {
                    let (left, top) = (Val::Px(by.x * scale), Val::Px(by.y * scale));
                    if node.left != left || node.top != top {
                        (node.left, node.top) = (left, top);
                    }
                    if !moved {
                        commands.entity(*entity).insert(Moved);
                    }
                }
                None if moved => {
                    (node.left, node.top) = (Val::Auto, Val::Auto);
                    commands.entity(*entity).remove::<Moved>();
                }
                None => {}
            }
        }
    }
}

/// The part's colours as they were, `opacity` times as solid.
fn set_alpha(looks: Option<(Option<Mut<BackgroundColor>>, Option<Mut<BorderColor>>, Option<Mut<TextColor>>, Option<Mut<ImageNode>>, Option<Mut<TextShadow>>)>, base: &Unfaded, opacity: f32) {
    let Some((background, border, text, image, shadow)) = looks else { return };
    let faded = |c: Color| c.with_alpha(c.alpha() * opacity);
    if let (Some(mut now), Some(was)) = (background, base.background) {
        now.set_if_neq(BackgroundColor(faded(was)));
    }
    if let (Some(mut now), Some(was)) = (border, base.border) {
        now.set_if_neq(BorderColor(faded(was)));
    }
    if let (Some(mut now), Some(was)) = (text, base.text) {
        now.set_if_neq(TextColor(faded(was)));
    }
    if let (Some(mut now), Some(was)) = (image, base.image) {
        if now.color != faded(was) {
            now.color = faded(was);
        }
    }
    if let (Some(mut now), Some(was)) = (shadow, base.shadow) {
        if now.color != faded(was) {
            now.color = faded(was);
        }
    }
}
