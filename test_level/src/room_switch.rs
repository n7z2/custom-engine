use bevy::prelude::*;
use ps2_engine::prelude::*;
use serde::{Deserialize, Serialize};

/// Keys 1 to 9 move the player to the same spot in another copy of a room, to
/// compare them. The copies stand next to each other along X.
#[derive(Component, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomSwitch {
    /// Metres from one copy to the next.
    spacing: f32,
    /// How many there are.
    rooms: i32,

    #[serde(skip)]
    current: i32,
}

impl Default for RoomSwitch {
    fn default() -> Self {
        Self { spacing: 30.0, rooms: 3, current: 0 }
    }
}

const KEYS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

impl Actor for RoomSwitch {
    fn tick(&mut self, ctx: &mut ActorContext) {
        let Some(room) = KEYS.iter().position(|key| ctx.key_just_pressed(*key)) else {
            return;
        };
        let room = room as i32;
        if room >= self.rooms {
            return;
        }
        let Some(player) = ctx.player() else { return };
        if let Some(mut transform) = ctx.get_mut::<Transform>(player) {
            transform.translation.x += (room - self.current) as f32 * self.spacing;
            self.current = room;
        }
    }
}
