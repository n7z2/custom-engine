//! The Apartment's code: a test level made like any game using the engine
//! (docs/RULES.md, rule 9). Guide: `docs/CODING.md`.
//!
//! One file per class. Register each one in [`GamePlugin`] and it shows up in
//! the editor, under Details > Actor class.

mod door;
mod event_zone;
mod room_switch;
mod stalker;

pub use door::Door;
pub use event_zone::EventZone;
pub use room_switch::RoomSwitch;
pub use stalker::Stalker;

use bevy::prelude::*;
use ps2_engine::prelude::*;

pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_actor::<Door>()
            .add_actor::<EventZone>()
            .add_actor::<RoomSwitch>()
            .add_actor::<Stalker>();
    }
}
