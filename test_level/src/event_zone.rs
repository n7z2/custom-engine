use bevy::prelude::*;
use ps2_engine::prelude::*;
use serde::{Deserialize, Serialize};

/// Sends an event to another object when the player walks in: slam a door,
/// wake a monster. Attach it to an Empty; its position is the zone's middle.
#[derive(Component, Serialize, Deserialize)]
#[serde(default)]
pub struct EventZone {
    /// Size in metres.
    width: f32,
    height: f32,
    depth: f32,
    /// Name of the object to tell, as in the Outliner.
    target: String,
    /// What to tell it, e.g. "close" for a Door.
    event: String,
    /// Seconds to wait first.
    delay: f32,
    /// Only the first time.
    once: bool,

    #[serde(skip)]
    was_inside: bool,
    #[serde(skip)]
    done: bool,
}

impl Default for EventZone {
    fn default() -> Self {
        Self {
            width: 2.0,
            height: 3.0,
            depth: 2.0,
            target: String::new(),
            event: "open".into(),
            delay: 0.0,
            once: true,
            was_inside: false,
            done: false,
        }
    }
}

impl Actor for EventZone {
    fn tick(&mut self, ctx: &mut ActorContext) {
        let Some(player) = ctx.player().and_then(|p| ctx.position_of(p)) else {
            return;
        };
        let zone = ctx.transform();
        let offset = zone.rotation.inverse() * (player - zone.translation);
        let inside = offset.x.abs() < self.width / 2.0
            && offset.y.abs() < self.height / 2.0
            && offset.z.abs() < self.depth / 2.0;

        let entered = inside && !self.was_inside;
        self.was_inside = inside;
        if entered && !(self.once && self.done) {
            self.done = true;
            ctx.after(self.delay, "fire");
        }
    }

    fn on_event(&mut self, ctx: &mut ActorContext, event: &str, _from: Entity) {
        if event != "fire" {
            return;
        }
        match ctx.find(&self.target) {
            Some(target) => ctx.send(target, &self.event),
            None => warn!("EventZone: there is no object named \"{}\"", self.target),
        }
    }
}
