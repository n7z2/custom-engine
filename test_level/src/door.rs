use bevy::prelude::*;
use ps2_engine::prelude::*;
use serde::{Deserialize, Serialize};

/// Swings open and shut when used with E, or on the events "open", "close",
/// "lock" and "unlock". Attach it to a door-shaped object.
#[derive(Component, Serialize, Deserialize)]
#[serde(default)]
pub struct Door {
    /// Degrees it opens.
    angle: f32,
    /// Degrees per second.
    speed: f32,
    /// Where the hinge is, in metres to the side of the object's position.
    hinge: f32,
    locked: bool,
    /// Sound files or folders.
    open_sound: String,
    close_sound: String,
    locked_sound: String,

    // Skipped fields are only used while playing; the editor doesn't show them.
    #[serde(skip)]
    open: bool,
    #[serde(skip)]
    backwards: bool,
    #[serde(skip)]
    current: f32,
    #[serde(skip)]
    closed: Transform,
}

impl Default for Door {
    fn default() -> Self {
        Self {
            angle: 95.0,
            speed: 140.0,
            hinge: 0.5,
            locked: false,
            open_sound: String::new(),
            close_sound: String::new(),
            locked_sound: String::new(),
            open: false,
            backwards: false,
            current: 0.0,
            closed: Transform::IDENTITY,
        }
    }
}

impl Actor for Door {
    fn begin_play(&mut self, ctx: &mut ActorContext) {
        self.closed = ctx.transform();
    }

    fn interact(&mut self, ctx: &mut ActorContext, by: Entity) {
        if self.locked {
            ctx.play_sound(&self.locked_sound);
            return;
        }
        self.open = !self.open;
        // Open away from whoever uses it.
        if let (true, Some(user)) = (self.open, ctx.position_of(by)) {
            let offset = self.closed.rotation.inverse() * (user - self.closed.translation);
            self.backwards = offset.z > 0.0;
        }
    }

    fn prompt(&self) -> Option<String> {
        Some(if self.open { "Close" } else { "Open" }.into())
    }

    fn on_event(&mut self, _ctx: &mut ActorContext, event: &str, _from: Entity) {
        match event {
            "open" => self.open = true,
            "close" => self.open = false,
            "lock" => self.locked = true,
            "unlock" => self.locked = false,
            _ => {}
        }
    }

    fn tick(&mut self, ctx: &mut ActorContext) {
        let target = match (self.open, self.backwards) {
            (false, _) => 0.0,
            (true, false) => self.angle,
            (true, true) => -self.angle,
        };
        if self.current == target {
            return;
        }
        if self.current == 0.0 {
            ctx.play_sound(&self.open_sound);
        }
        let step = self.speed * ctx.dt();
        self.current += (target - self.current).clamp(-step, step);

        if self.current == 0.0 {
            ctx.play_sound(&self.close_sound);
        }

        // Turn around the hinge instead of the middle.
        let hinge = Vec3::X * self.hinge;
        let swing = Quat::from_rotation_y(self.current.to_radians());
        let mut transform = self.closed;
        transform.rotation = self.closed.rotation * swing;
        transform.translation += self.closed.rotation * (hinge - swing * hinge);
        ctx.set_transform(transform);
    }
}
