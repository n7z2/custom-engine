use bevy::prelude::*;
use ps2_engine::prelude::*;
use serde::{Deserialize, Serialize};

/// Follows the player, but only while they aren't looking. Sends them back to
/// the start when it reaches them. Waits for the event "wake" if `asleep`.
#[derive(Component, Serialize, Deserialize)]
#[serde(default)]
#[require(Character)] // it walks, collides and climbs steps
pub struct Stalker {
    speed: f32,
    /// Notices the player within this many metres.
    notice_distance: f32,
    asleep: bool,

    #[serde(skip)]
    player_start: Option<Vec3>,
}

impl Default for Stalker {
    fn default() -> Self {
        Self {
            speed: 3.0,
            notice_distance: 15.0,
            asleep: false,
            player_start: None,
        }
    }
}

impl Actor for Stalker {
    fn begin_play(&mut self, ctx: &mut ActorContext) {
        let me = ctx.entity();
        if let Some(mut character) = ctx.get_mut::<Character>(me) {
            character.walk_speed = self.speed;
        }
    }

    fn on_event(&mut self, _ctx: &mut ActorContext, event: &str, _from: Entity) {
        match event {
            "wake" => self.asleep = false,
            "sleep" => self.asleep = true,
            _ => {}
        }
    }

    fn tick(&mut self, ctx: &mut ActorContext) {
        let Some(player) = ctx.player() else { return };
        let Some(target) = ctx.position_of(player) else { return };
        let start = *self.player_start.get_or_insert(target);

        let distance = ctx.distance_to(player);
        if self.asleep || distance > self.notice_distance || ctx.seen_by_player() {
            ctx.walk(Vec3::ZERO);
            return;
        }
        ctx.walk_to(target, 0.5);
        if distance < 1.0 {
            if let Some(mut transform) = ctx.get_mut::<Transform>(player) {
                transform.translation = start;
            }
        }
    }
}
