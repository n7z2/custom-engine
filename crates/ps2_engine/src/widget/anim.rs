//! Widget animations: parts of a widget that blink, fade or move over a few
//! seconds, made in the designer and played from code (Unreal: widget animations).
//!
//! An animation's tracks name the parts they change. Fading changes how see-through
//! a part is, with everything inside it; moving shifts it from where its panel put
//! it, without moving anything else.
//!
//! Elements made from code are faded and moved the same way, in the nodes
//! already drawn, never built again: by their own opacity and translation
//! (`widgets.set_opacity`, `set_translation`, Unreal `SetRenderOpacity`,
//! `SetRenderTranslation`) and by blinks, fades and moves played on them
//! ([`ElementAnimations`]: `widgets.play_blink`, `play_fade`, `play_move`).

use std::collections::HashMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::{build::show_widgets, input::show_controls, ShownWidget, WidgetElement, WidgetPart, WidgetRoot};

pub(super) fn build(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (start_on_show, play_elements, animate)
            .chain()
            .after(show_widgets)
            .after(show_controls)
            .before(bevy::ui::UiSystem::Prepare),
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
    /// From its number in C (`PS2_EASE_*`: linear, in, out, in and out).
    pub fn from_index(index: u32) -> Option<Self> {
        [Ease::Linear, Ease::In, Ease::Out, Ease::InOut].get(index as usize).copied()
    }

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

/// On an element made from code: the blink, fade and move playing on it, each
/// a one-track animation and the seconds it's been playing. A fade or move that
/// ends leaves the element as it ends (its opacity or translation); a blink goes
/// on until stopped.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct ElementAnimations(Vec<(WidgetAnimation, f32)>);

impl ElementAnimations {
    /// Plays `change` from its start for `length` seconds, instead of one of
    /// the same kind (a fade instead of a fade); blinks loop.
    pub fn play(&mut self, change: Change, length: f32, ease: Ease) {
        let kind = std::mem::discriminant(&change);
        self.0.retain(|(a, _)| std::mem::discriminant(&a.tracks[0].change) != kind);
        let looping = matches!(change, Change::Blink { .. });
        let track = Track { part: String::new(), change, ease };
        self.0.push((WidgetAnimation { name: String::new(), length, looping, autoplay: false, tracks: vec![track] }, 0.0));
    }

    /// What's playing, how it eases and for how long.
    pub fn changes(&self) -> impl Iterator<Item = (&Change, Ease, f32)> {
        self.0.iter().map(|(a, _)| (&a.tracks[0].change, a.tracks[0].ease, a.length))
    }

    /// How solid and how far moved an element with this `opacity` and
    /// `translation` of its own is now.
    pub fn now(&self, opacity: f32, translation: Vec2) -> (f32, Vec2) {
        let (mut fade, mut blink, mut moved) = (None, 1.0, None);
        for (animation, at) in &self.0 {
            let track = &animation.tracks[0];
            match track.change {
                Change::Blink { .. } => blink *= animation.opacity(track, *at).unwrap_or(1.0),
                Change::Fade { .. } => fade = animation.opacity(track, *at),
                Change::Move { .. } => moved = animation.offset(track, *at),
            }
        }
        (fade.unwrap_or(opacity) * blink, moved.unwrap_or(translation))
    }
}

/// Moves code elements' blinks, fades and moves on; one that ended leaves its
/// element as it ends, without building it again.
fn play_elements(
    mut commands: Commands,
    time: Res<Time>,
    mut elements: Query<(Entity, &mut WidgetElement, &mut ElementAnimations)>,
) {
    let step = time.delta_secs();
    for (entity, mut element, mut playing) in &mut elements {
        let element = &mut element.bypass_change_detection().0;
        playing.0.retain_mut(|(animation, at)| {
            *at += step;
            if animation.looping {
                if animation.length > 0.0 {
                    *at %= animation.length;
                }
                return true;
            }
            if *at < animation.length {
                return true;
            }
            let track = &animation.tracks[0];
            if let Some(opacity) = animation.opacity(track, animation.length) {
                element.opacity = opacity;
            }
            if let Some(offset) = animation.offset(track, animation.length) {
                element.translation = offset.into();
            }
            false
        });
        if playing.0.is_empty() {
            commands.entity(entity).remove::<ElementAnimations>();
        }
    }
}

/// The colours a faded part had before. A control that changes its colour
/// (a button under the mouse) changes these instead while it's faded.
#[derive(Component, Clone, Debug)]
pub(super) struct Unfaded {
    pub background: Option<Color>,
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
    elements: Query<(&WidgetElement, Option<&ElementAnimations>)>,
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
        let mine: Vec<(Entity, &WidgetPart)> = parts.iter().filter(|(entity, _)| root_of(*entity) == root).collect();
        let mut by_name: HashMap<&str, Vec<Entity>> = HashMap::new();
        for (entity, part) in &mine {
            if !part.name.is_empty() {
                by_name.entry(part.name.as_str()).or_default().push(*entity);
            }
        }
        let mut opacity: HashMap<Entity, f32> = HashMap::new();
        let mut offset: HashMap<Entity, Vec2> = HashMap::new();
        let fade = |part: Entity, o: f32, opacity: &mut HashMap<Entity, f32>| {
            // The part and everything inside it.
            let mut stack = vec![part];
            while let Some(e) = stack.pop() {
                *opacity.entry(e).or_insert(1.0) *= o.clamp(0.0, 1.0);
                stack.extend(children.get(e).into_iter().flatten());
            }
        };
        // Elements made from code: their own opacity and translation, and what plays on them.
        for (node, part) in &mine {
            let Some((element, playing)) = part.element.and_then(|e| elements.get(e).ok()) else { continue };
            let (o, by) = match playing {
                Some(playing) => playing.now(element.0.opacity, Vec2::from(element.0.translation)),
                None => (element.0.opacity, Vec2::from(element.0.translation)),
            };
            if o != 1.0 {
                fade(*node, o, &mut opacity);
            }
            if by != Vec2::ZERO {
                *offset.entry(*node).or_default() += by;
            }
        }
        for (name, at) in &player.playing {
            let animation = find(name).unwrap();
            for track in &animation.tracks {
                for &part in by_name.get(track.part.as_str()).into_iter().flatten() {
                    if let Some(o) = animation.opacity(track, *at) {
                        fade(part, o, &mut opacity);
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
        for (entity, _) in &mine {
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
