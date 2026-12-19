//! Pushing objects that simulate physics from game code: forces, impulses,
//! torque and velocity, like Unreal's `UPrimitiveComponent::AddForce`,
//! `AddImpulse`, `AddTorqueInRadians` and `SetPhysicsLinearVelocity`, and
//! Unity's `Rigidbody.AddForce` with its `ForceMode`s.
//!
//! Only objects with Simulate Physics (Properties > Physics) move; for any
//! other the call does nothing, gives false and warns once in the log per
//! object and play. Everything is in the world's directions and metres,
//! kilograms and seconds: forces in newtons, impulses in newton-seconds,
//! torque in newton-metres.

use avian3d::prelude::{
    AngularVelocity, ComputedCenterOfMass, ExternalAngularImpulse, ExternalImpulse, LinearVelocity, LockedAxes,
};
use bevy::prelude::*;

use super::{
    group::{LogLevel, PhysicsGroup},
    ActorContext,
};
use crate::physics::{self, EarlyPushes, NoPhysics, NotSimulatingWarned, PhysicsProp, PropState};

/// What a push goes to.
enum Body {
    /// Its simulated body.
    Moving(Entity),
    /// It simulates physics, but its body isn't made yet: its meshes are still
    /// loading as play starts, or it was spawned this frame.
    Starting,
    /// It doesn't simulate physics, or is gone.
    None,
}

fn body_of(world: &World, of: Entity) -> Body {
    let Ok(object) = world.get_entity(of) else { return Body::None };
    match object.get::<PropState>() {
        Some(PropState::Simulated(body)) if world.get_entity(*body).is_ok() => Body::Moving(*body),
        Some(_) => Body::None,
        // Only a root object is simulated.
        None if object.contains::<PhysicsProp>() && !object.contains::<ChildOf>() => Body::Starting,
        None => Body::None,
    }
}

/// `change` without what the body's locked axes keep still.
fn unlocked(world: &World, body: Entity, change: Vec3, rotation: bool) -> Vec3 {
    let Some(locked) = world.get::<LockedAxes>(body) else { return change };
    let (x, y, z) = if rotation {
        (locked.is_rotation_x_locked(), locked.is_rotation_y_locked(), locked.is_rotation_z_locked())
    } else {
        (locked.is_translation_x_locked(), locked.is_translation_y_locked(), locked.is_translation_z_locked())
    };
    Vec3::new(if x { 0.0 } else { change.x }, if y { 0.0 } else { change.y }, if z { 0.0 } else { change.z })
}

/// What `of` (which [`Body::Starting`]) is given before its body is made.
fn early_pushes(world: &mut World, of: Entity) -> Mut<'_, EarlyPushes> {
    if !world.entity(of).contains::<EarlyPushes>() {
        world.entity_mut(of).insert(EarlyPushes::default());
    }
    world.get_mut::<EarlyPushes>(of).expect("just inserted")
}

/// False, and a warning the first time this play for that object.
fn not_simulating(ctx: &mut ActorContext, of: Entity, function: &str) -> bool {
    let first = ctx.ecs.get_resource_mut::<NotSimulatingWarned>().is_none_or(|mut warned| warned.0.insert(of));
    if first {
        let name = ctx.get::<Name>(of).map_or_else(|| of.to_string(), |n| format!("\"{n}\""));
        let message = format!(
            "physics.{function}: {name} doesn't simulate physics (Properties > Physics > Simulate physics), so nothing happens"
        );
        ctx.log().write(LogLevel::Warning, &message);
    }
    false
}

impl<'w> ActorContext<'w> {
    /// Adds `impulse` (newton-seconds) at `at` (a point of the world, or its
    /// centre of mass), and `speed_change` (metres per second) to `of`'s speed.
    fn push(&mut self, of: Entity, impulse: Vec3, at: Option<Vec3>, speed_change: Vec3, function: &str) -> bool {
        match body_of(self.ecs, of) {
            Body::Moving(body) => {
                let speed_change = unlocked(self.ecs, body, speed_change, false);
                let center = self.get::<ComputedCenterOfMass>(body).map_or(Vec3::ZERO, |c| c.0);
                let center = self.get::<Transform>(body).map_or(center, |t| t.transform_point(center));
                if impulse != Vec3::ZERO {
                    if let Some(mut pushed) = self.get_mut::<ExternalImpulse>(body) {
                        pushed.apply_impulse_at_point(impulse, at.unwrap_or(center), center);
                    }
                }
                if speed_change != Vec3::ZERO {
                    if let Some(mut speed) = self.get_mut::<LinearVelocity>(body) {
                        speed.0 += speed_change;
                    }
                }
                true
            }
            Body::Starting => {
                let mut early = early_pushes(self.ecs, of);
                if impulse != Vec3::ZERO {
                    early.impulses.push((impulse, at));
                }
                early.speed_change += speed_change;
                true
            }
            Body::None => not_simulating(self, of, function),
        }
    }
}

impl PhysicsGroup<'_, '_> {
    /// Pushes `of` with `force` (newtons, in the world's directions) through
    /// its centre of mass, for this frame: called every tick it pushes
    /// steadily (wind, a thruster, a current), the same at any frame rate.
    /// With `accel_change` the force is an acceleration (metres per second per
    /// second), whatever the object weighs. Only for objects that simulate
    /// physics: false and a warning for others; nothing either before their
    /// body is made (a frame after it's spawned, or while the level loads).
    /// Unreal: `UPrimitiveComponent::AddForce` (bAccelChange); Unity:
    /// `Rigidbody.AddForce` with `ForceMode.Force` / `Acceleration`.
    pub fn add_force(self, of: Entity, force: Vec3, accel_change: bool) -> bool {
        let dt = self.ctx.world().delta_seconds();
        match body_of(self.ctx.ecs, of) {
            Body::Moving(_) if accel_change => self.ctx.push(of, Vec3::ZERO, None, force * dt, "add_force"),
            Body::Moving(_) => self.ctx.push(of, force * dt, None, Vec3::ZERO, "add_force"),
            Body::Starting => true,
            Body::None => not_simulating(self.ctx, of, "add_force"),
        }
    }

    /// Pushes `of` with `force` (newtons) at `at`, a point of the world, for
    /// this frame: off its centre of mass it turns too. Only for objects that
    /// simulate physics, as [`PhysicsGroup::add_force`]. Unreal:
    /// `UPrimitiveComponent::AddForceAtLocation`; Unity:
    /// `Rigidbody.AddForceAtPosition`.
    pub fn add_force_at(self, of: Entity, force: Vec3, at: Vec3) -> bool {
        let dt = self.ctx.world().delta_seconds();
        match body_of(self.ctx.ecs, of) {
            Body::Moving(_) => self.ctx.push(of, force * dt, Some(at), Vec3::ZERO, "add_force_at"),
            Body::Starting => true,
            Body::None => not_simulating(self.ctx, of, "add_force_at"),
        }
    }

    /// Gives `of` a sudden push, once: `impulse` in newton-seconds (kilograms
    /// times metres per second) through its centre of mass, so its speed
    /// changes by `impulse` / its mass. With `velocity_change` it's a change
    /// of speed (metres per second) whatever it weighs. A kick, a blast, a
    /// throw. Given before the object's body is made (spawned this frame), it
    /// gets it as it starts. Only for objects that simulate physics: false and
    /// a warning for others. Unreal: `UPrimitiveComponent::AddImpulse`
    /// (bVelChange); Unity: `Rigidbody.AddForce` with `ForceMode.Impulse` /
    /// `VelocityChange`.
    pub fn add_impulse(self, of: Entity, impulse: Vec3, velocity_change: bool) -> bool {
        if velocity_change {
            self.ctx.push(of, Vec3::ZERO, None, impulse, "add_impulse")
        } else {
            self.ctx.push(of, impulse, None, Vec3::ZERO, "add_impulse")
        }
    }

    /// Gives `of` a sudden push (newton-seconds) at `at`, a point of the
    /// world: off its centre of mass it spins too. As
    /// [`PhysicsGroup::add_impulse`]. Unreal:
    /// `UPrimitiveComponent::AddImpulseAtLocation`; Unity:
    /// `Rigidbody.AddForceAtPosition` with `ForceMode.Impulse`.
    pub fn add_impulse_at(self, of: Entity, impulse: Vec3, at: Vec3) -> bool {
        self.ctx.push(of, impulse, Some(at), Vec3::ZERO, "add_impulse_at")
    }

    /// Turns `of` with `torque` (newton-metres around the world's axes, by
    /// the right hand: +Y turns it to the left seen from above) for this
    /// frame: called every tick it turns it steadily. With `accel_change`
    /// it's an angular acceleration (radians per second per second), whatever
    /// it weighs. Only for objects that simulate physics, as
    /// [`PhysicsGroup::add_force`]. Unreal:
    /// `UPrimitiveComponent::AddTorqueInRadians` (bAccelChange); Unity:
    /// `Rigidbody.AddTorque`.
    pub fn add_torque(self, of: Entity, torque: Vec3, accel_change: bool) -> bool {
        let dt = self.ctx.world().delta_seconds();
        let world = &mut *self.ctx.ecs;
        match body_of(world, of) {
            Body::Moving(body) if accel_change => {
                let change = unlocked(world, body, torque * dt, true);
                if let Some(mut spin) = world.get_mut::<AngularVelocity>(body) {
                    spin.0 += change;
                }
                true
            }
            Body::Moving(body) => {
                if let Some(mut turned) = world.get_mut::<ExternalAngularImpulse>(body) {
                    turned.apply_impulse(torque * dt);
                }
                true
            }
            Body::Starting => true,
            Body::None => not_simulating(self.ctx, of, "add_torque"),
        }
    }

    /// Sets how fast and which way `of` moves, in metres per second, at
    /// once; its spin stays. To add to it, use
    /// [`PhysicsGroup::add_impulse`] with `velocity_change`. Given before the
    /// object's body is made, it starts with it. Only for objects that
    /// simulate physics: false and a warning for others. Unreal:
    /// `UPrimitiveComponent::SetPhysicsLinearVelocity`; Unity:
    /// `Rigidbody.linearVelocity`.
    pub fn set_velocity(self, of: Entity, velocity: Vec3) -> bool {
        let world = &mut *self.ctx.ecs;
        match body_of(world, of) {
            Body::Moving(body) => {
                let velocity = unlocked(world, body, velocity, false);
                if let Some(mut speed) = world.get_mut::<LinearVelocity>(body) {
                    speed.0 = velocity;
                }
                true
            }
            Body::Starting => {
                let mut early = early_pushes(world, of);
                early.velocity = Some(velocity);
                early.speed_change = Vec3::ZERO;
                true
            }
            Body::None => not_simulating(self.ctx, of, "set_velocity"),
        }
    }

    /// How fast and which way `of` moves, in metres per second; 0 for an
    /// object that doesn't simulate physics or hasn't started yet. Impulses
    /// given this frame count from the next physics step. Unreal:
    /// `UPrimitiveComponent::GetPhysicsLinearVelocity`; Unity:
    /// `Rigidbody.linearVelocity`.
    pub fn velocity(self, of: Entity) -> Vec3 {
        match body_of(self.ctx.ecs, of) {
            Body::Moving(body) => self.ctx.get::<LinearVelocity>(body).map_or(Vec3::ZERO, |v| v.0),
            _ => Vec3::ZERO,
        }
    }

    /// Turns physics on or off for `of`, until play stops (Simulate physics in its
    /// Properties). On, it falls, tumbles and can be pushed from where it is,
    /// standing still: give it a speed with [`PhysicsGroup::set_velocity`] or a
    /// push right after. It has the mass and the rest its Properties give it,
    /// also after it was off; without any, those Properties start with (30 kg).
    /// One that's attached is let go of first. Off, it stays where it is, solid,
    /// and what lies on it goes on lying there; but one moved by bones, or with No
    /// Collision, is solid only while its physics is on. False if `of` is gone, or it
    /// can't be on: for a Static object, a character or one without a shape or
    /// model (with a warning; attached, it stays so). Unreal: `UPrimitiveComponent::SetSimulatePhysics`;
    /// Unity: `Rigidbody.isKinematic`.
    pub fn set_simulating(self, of: Entity, on: bool) -> bool {
        let world = &mut *self.ctx.ecs;
        let can = if on { physics::can_simulate(world, of) } else { Ok(()) };
        let done = can.and_then(|()| {
            if on {
                super::attach::detach(world, of);
            }
            physics::set_simulating(world, of, on)
        });
        match done {
            Ok(()) => true,
            Err(NoPhysics::Gone) => false,
            Err(NoPhysics::Never(why)) => {
                let name = self.ctx.get::<Name>(of).map_or_else(|| of.to_string(), |n| format!("\"{n}\""));
                self.ctx.log().write(LogLevel::Warning, &format!("physics.set_simulating: not for {name}: {why}"));
                false
            }
        }
    }

    /// Whether `of` simulates physics (Simulate physics in its Properties, or
    /// [`PhysicsGroup::set_simulating`]): falls, tumbles and can be pushed with the
    /// functions above. True from the start of play, before its body is made; false
    /// while it's attached to something. Unreal:
    /// `UPrimitiveComponent::IsSimulatingPhysics`; Unity: a `Rigidbody` that
    /// isn't kinematic.
    pub fn is_simulating(self, of: Entity) -> bool {
        !matches!(body_of(self.ctx.ecs, of), Body::None)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::Write,
        sync::{Arc, Mutex},
    };

    use bevy::log::tracing_subscriber::{self, util::SubscriberInitExt};

    use super::*;
    use crate::{
        level::{spawn_object, LevelObjectData, ObjectKind, Shape},
        testing::{run, solid, stop, test_app},
        EngineMode,
    };

    /// A weightless 30 kg ball, so only what game code does moves it.
    fn ball(x: f32) -> LevelObjectData {
        let mut ball = solid(Shape::Sphere { radius: 0.25 }, Transform::from_xyz(x, 2.0, 0.0));
        ball.physics = Some(PhysicsProp { gravity: 0.0, mass: 30.0, ..default() });
        ball
    }

    fn me(app: &mut App) -> Entity {
        spawn_object(app.world_mut(), &LevelObjectData::new("Me", Transform::IDENTITY, ObjectKind::Empty))
    }

    fn spin(app: &App, of: Entity) -> Vec3 {
        let Body::Moving(body) = body_of(app.world(), of) else { panic!("{of} has no body") };
        app.world().get::<AngularVelocity>(body).unwrap().0
    }

    fn velocity(app: &mut App, me: Entity, of: Entity) -> Vec3 {
        ActorContext { ecs: app.world_mut(), entity: me }.physics().velocity(of)
    }

    fn place(app: &App, of: Entity) -> Vec3 {
        app.world().get::<Transform>(of).unwrap().translation
    }

    #[test]
    fn forces_impulses_torque_and_velocity_move_bodies() {
        let mut app = test_app(60.0);
        let me = me(&mut app);
        let [kicked, sped, pushed, sped_up, turned, spun, hit_aside, set] =
            [0.0, 3.0, 6.0, 9.0, 12.0, 15.0, 18.0, 21.0].map(|x| spawn_object(app.world_mut(), &ball(x)));
        run(&mut app, 0.2);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: me };
        assert!(ctx.physics().is_simulating(kicked));

        // Impulses, once: speed changes by impulse / mass, or by itself.
        assert!(ctx.physics().add_impulse(kicked, Vec3::new(60.0, 0.0, 0.0), false));
        assert!(ctx.physics().add_impulse(sped, Vec3::new(0.0, 0.0, -3.0), true));
        // Off the middle: the same speed, and it spins (about +Y, its +X side pushed to -Z).
        assert!(ctx.physics().add_impulse_at(hit_aside, Vec3::new(0.0, 0.0, -30.0), Vec3::new(18.25, 2.0, 0.0)));
        assert!(ctx.physics().set_velocity(set, Vec3::new(0.0, 1.0, 0.0)));
        assert_eq!(ctx.physics().velocity(set), Vec3::new(0.0, 1.0, 0.0), "at once");

        // Forces and torque, each frame for a second: at 30 N on 30 kg, 1 m/s.
        for _ in 0..60 {
            let mut ctx = ActorContext { ecs: app.world_mut(), entity: me };
            assert!(ctx.physics().add_force(pushed, Vec3::new(30.0, 0.0, 0.0), false));
            assert!(ctx.physics().add_force(sped_up, Vec3::new(0.0, 0.0, 2.0), true));
            assert!(ctx.physics().add_torque(turned, Vec3::new(0.0, 3.0, 0.0), true));
            assert!(ctx.physics().add_torque(spun, Vec3::new(0.0, 0.0, 1.0), false));
            app.update();
        }
        run(&mut app, 0.1);

        let close = |a: Vec3, b: Vec3| a.abs_diff_eq(b, 1e-3);
        let v = velocity(&mut app, me, kicked);
        assert!(close(v, Vec3::new(2.0, 0.0, 0.0)), "60 N s on 30 kg: {v}");
        let v = velocity(&mut app, me, sped);
        assert!(close(v, Vec3::new(0.0, 0.0, -3.0)), "{v}");
        let v = velocity(&mut app, me, pushed);
        assert!(close(v, Vec3::new(1.0, 0.0, 0.0)), "30 N for a second on 30 kg: {v}");
        let v = velocity(&mut app, me, sped_up);
        assert!(close(v, Vec3::new(0.0, 0.0, 2.0)), "2 m/s² for a second: {v}");
        assert!(place(&app, pushed).x > 6.4 && place(&app, sped_up).z > 0.9, "moved");
        let w = spin(&app, turned);
        assert!(close(w, Vec3::new(0.0, 3.0, 0.0)), "3 rad/s² for a second: {w}");
        let w = spin(&app, spun);
        assert!(w.z > 0.5 && w.x.abs() < 1e-3 && w.y.abs() < 1e-3, "{w}");
        assert_eq!(velocity(&mut app, me, spun), Vec3::ZERO, "torque only turns");
        let v = velocity(&mut app, me, hit_aside);
        assert!(close(v, Vec3::new(0.0, 0.0, -1.0)), "{v}");
        assert!(spin(&app, hit_aside).y > 1.0, "{}", spin(&app, hit_aside));
        assert_eq!(spin(&app, kicked), Vec3::ZERO, "through the middle: no spin");
        assert!(place(&app, set).y > 3.0, "{}", place(&app, set));
    }

    #[test]
    fn a_body_gone_to_sleep_wakes_when_pushed() {
        let mut app = test_app(60.0);
        let me = me(&mut app);
        spawn_object(app.world_mut(), &crate::testing::floor());
        let mut data = ball(0.0);
        data.physics.as_mut().unwrap().gravity = 1.0;
        let resting = spawn_object(app.world_mut(), &data);
        let asleep = |app: &App| {
            let Body::Moving(body) = body_of(app.world(), resting) else { return false };
            app.world().get::<avian3d::prelude::Sleeping>(body).is_some()
        };
        for _ in 0..600 {
            app.update();
            if asleep(&app) {
                break;
            }
        }
        assert!(asleep(&app), "lying still, it went to sleep");

        let mut ctx = ActorContext { ecs: app.world_mut(), entity: me };
        assert!(ctx.physics().add_impulse(resting, Vec3::new(30.0, 0.0, 0.0), false));
        run(&mut app, 0.5);
        assert!(place(&app, resting).x > 0.2, "woke and rolled: {}", place(&app, resting));
    }

    #[test]
    fn locked_axes_stay_still() {
        let mut app = test_app(60.0);
        let me = me(&mut app);
        let mut data = ball(0.0);
        data.physics.as_mut().unwrap().lock_move = [false, true, false];
        let held = spawn_object(app.world_mut(), &data);
        run(&mut app, 0.2);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: me };
        ctx.physics().set_velocity(held, Vec3::new(1.0, 5.0, 0.0));
        ctx.physics().add_impulse(held, Vec3::new(0.0, 2.0, 0.0), true);
        run(&mut app, 0.5);
        assert_eq!(velocity(&mut app, me, held), Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(place(&app, held).y, 2.0);
    }

    #[test]
    fn pushes_given_before_the_body_is_made_wait_for_it() {
        let mut app = test_app(60.0);
        let me = me(&mut app);
        run(&mut app, 0.2);
        // Spawned and pushed the same frame, as world.spawn then add_impulse.
        let [kicked, set, aside] = [0.0, 3.0, 6.0].map(|x| spawn_object(app.world_mut(), &ball(x)));
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: me };
        assert!(ctx.physics().is_simulating(kicked), "before its body is made too");
        assert!(ctx.physics().add_impulse(kicked, Vec3::new(0.0, 0.0, -2.0), true));
        assert!(ctx.physics().add_force(kicked, Vec3::new(9000.0, 0.0, 0.0), false), "lost: forces last a frame");
        assert!(ctx.physics().add_impulse(set, Vec3::new(0.0, 0.0, 5.0), true), "replaced by the velocity");
        assert!(ctx.physics().set_velocity(set, Vec3::new(1.0, 0.0, 0.0)));
        assert!(ctx.physics().add_impulse(set, Vec3::new(30.0, 0.0, 0.0), false));
        assert!(ctx.physics().add_impulse_at(aside, Vec3::new(0.0, 0.0, -30.0), Vec3::new(6.25, 2.0, 0.0)));
        assert_eq!(ctx.physics().velocity(kicked), Vec3::ZERO, "not moving yet");
        run(&mut app, 0.2);

        let close = |a: Vec3, b: Vec3| a.abs_diff_eq(b, 1e-3);
        let v = velocity(&mut app, me, kicked);
        assert!(close(v, Vec3::new(0.0, 0.0, -2.0)), "{v}");
        let v = velocity(&mut app, me, set);
        assert!(close(v, Vec3::new(2.0, 0.0, 0.0)), "1 m/s, then 30 N s on 30 kg: {v}");
        let v = velocity(&mut app, me, aside);
        assert!(close(v, Vec3::new(0.0, 0.0, -1.0)), "{v}");
        assert!(spin(&app, aside).y > 1.0, "{}", spin(&app, aside));
        assert!(app.world().get::<EarlyPushes>(kicked).is_none(), "given, and gone");
    }

    /// Log lines written while `f` runs on this thread.
    fn logged(f: impl FnOnce()) -> String {
        #[derive(Clone)]
        struct Lines(Arc<Mutex<Vec<u8>>>);
        impl Write for Lines {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let lines = Lines(Arc::default());
        let writer = lines.clone();
        let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
        {
            let _here = subscriber.set_default();
            f();
        }
        let bytes = lines.0.lock().unwrap().clone();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn objects_that_dont_simulate_physics_stay_and_warn_once() {
        let mut app = test_app(60.0);
        let me = me(&mut app);
        let mut data = solid(Shape::Cuboid { size: [0.5; 3] }, Transform::from_xyz(0.0, 2.0, 0.0));
        data.name = "Statue".into();
        let statue = spawn_object(app.world_mut(), &data);
        run(&mut app, 0.2);
        let warnings = logged(|| {
            let mut ctx = ActorContext { ecs: app.world_mut(), entity: me };
            assert!(!ctx.physics().is_simulating(statue));
            assert!(!ctx.physics().add_force(statue, Vec3::X * 100.0, false));
            assert!(!ctx.physics().add_force_at(statue, Vec3::X * 100.0, Vec3::ZERO));
            assert!(!ctx.physics().add_impulse(statue, Vec3::X * 100.0, true));
            assert!(!ctx.physics().add_impulse_at(statue, Vec3::X * 100.0, Vec3::ZERO));
            assert!(!ctx.physics().add_torque(statue, Vec3::Y * 100.0, true));
            assert!(!ctx.physics().set_velocity(statue, Vec3::X));
            assert_eq!(ctx.physics().velocity(statue), Vec3::ZERO);
            let gone = Entity::from_raw(9999);
            assert!(!ctx.physics().add_impulse(gone, Vec3::X, true), "nothing there");
        });
        assert_eq!(warnings.matches("doesn't simulate physics").count(), 2, "once for each object: {warnings}");
        assert!(warnings.contains("Me: physics.add_force: \"Statue\" doesn't simulate physics"), "{warnings}");
        run(&mut app, 0.5);
        assert_eq!(place(&app, statue), Vec3::new(0.0, 2.0, 0.0));
        assert!(app.world().get::<EarlyPushes>(statue).is_none());

        // Played again: warned again.
        stop(&mut app);
        app.world_mut().resource_mut::<NextState<EngineMode>>().set(EngineMode::Playing);
        app.update();
        let warnings = logged(|| {
            let mut ctx = ActorContext { ecs: app.world_mut(), entity: me };
            ctx.physics().add_impulse(statue, Vec3::X, false);
        });
        assert_eq!(warnings.matches("doesn't simulate physics").count(), 1, "{warnings}");
    }

    #[test]
    fn physics_turns_on_and_off() {
        use crate::{bake::StaticGeometry, character::Character, physics::ColliderOwner, testing::floor};
        let mut app = test_app(60.0);
        let me = me(&mut app);
        let cube = |at: Vec3| solid(Shape::Cuboid { size: [1.0; 3] }, Transform::from_translation(at));
        spawn_object(app.world_mut(), &floor());
        let heavy = LevelObjectData { physics: Some(PhysicsProp { mass: 12.0, start_speed: [3.0, 0.0, 0.0], ..default() }), ..cube(Vec3::new(0.0, 9.0, 0.0)) };
        let heavy = spawn_object(app.world_mut(), &heavy);
        // (Wider than the book: a box flush with the solid one under it slides off.)
        let shelf = spawn_object(app.world_mut(), &solid(Shape::Cuboid { size: [1.5, 1.0, 1.5] }, Transform::from_xyz(8.0, 3.0, 0.0)));
        let book = LevelObjectData { physics: Some(PhysicsProp::default()), ..cube(Vec3::new(8.0, 4.0, 0.0)) };
        let book = spawn_object(app.world_mut(), &book);
        run(&mut app, 0.6);
        fn set(app: &mut App, me: Entity, of: Entity, on: bool) -> bool {
            ActorContext { ecs: app.world_mut(), entity: me }.physics().set_simulating(of, on)
        }
        fn simulates(app: &mut App, me: Entity, of: Entity) -> bool {
            ActorContext { ecs: app.world_mut(), entity: me }.physics().is_simulating(of)
        }
        let colliders = |app: &mut App, of: Entity| app.world_mut().query::<&ColliderOwner>().iter(app.world()).filter(|o| o.0 == of).count();

        // Off in the air: it stays there, solid.
        assert!(set(&mut app, me, heavy, false) && !simulates(&mut app, me, heavy));
        let here = place(&app, heavy);
        run(&mut app, 0.5);
        assert_eq!((place(&app, heavy), colliders(&mut app, heavy)), (here, 1));
        assert!(here.y < 8.9 && here.x > 1.0, "{here}");
        assert!(app.world().get::<PhysicsProp>(heavy).is_none(), "as Properties shows it");
        assert!(!ActorContext { ecs: app.world_mut(), entity: me }.physics().set_velocity(heavy, Vec3::Y), "not pushed");
        // On again: as heavy as it was, from standing still, whatever it started play with.
        assert!(set(&mut app, me, heavy, true) && simulates(&mut app, me, heavy));
        app.update();
        assert!(velocity(&mut app, me, heavy).length() < 0.5 && colliders(&mut app, heavy) == 1);
        assert_eq!(app.world().get::<PhysicsProp>(heavy).unwrap().mass, 12.0);
        run(&mut app, 0.9);
        let at = place(&app, heavy);
        assert!(at.y < here.y - 2.0 && (at.x - here.x).abs() < 0.001, "straight down: {at}");
        run(&mut app, 1.6);
        let at = place(&app, heavy);
        assert!((at.y - 0.5).abs() < 0.05 && (at.x - here.x).abs() < 0.5, "landed: {at}");

        // On for what wasn't simulated, with what slept on it: both fall.
        assert!((place(&app, book).y - 4.0).abs() < 0.02, "{}", place(&app, book));
        assert!(set(&mut app, me, shelf, true));
        assert!(ActorContext { ecs: app.world_mut(), entity: me }.physics().set_velocity(shelf, Vec3::Z));
        app.update();
        assert!(velocity(&mut app, me, shelf).z > 0.9 && colliders(&mut app, shelf) == 1);
        run(&mut app, 2.5);
        assert!(place(&app, shelf).y < 0.6 && place(&app, shelf).z > 0.5, "{}", place(&app, shelf));
        assert!(place(&app, book).y < 1.6, "{}", place(&app, book));
        // And off: what lies on it goes on lying there.
        let rests = LevelObjectData { physics: Some(PhysicsProp::default()), ..cube(place(&app, shelf) + Vec3::Y * 1.01) };
        let rests = spawn_object(app.world_mut(), &rests);
        run(&mut app, 2.0);
        let on_it = place(&app, rests);
        assert!(set(&mut app, me, shelf, false));
        run(&mut app, 1.0);
        assert!(place(&app, rests).distance(on_it) < 0.02, "{on_it} {}", place(&app, rests));

        // Not for those that can't.
        let wall = spawn_object(app.world_mut(), &cube(Vec3::new(-8.0, 0.5, 0.0)));
        app.world_mut().entity_mut(wall).insert(StaticGeometry);
        let person = spawn_object(app.world_mut(), &LevelObjectData::new("Person", Transform::IDENTITY, ObjectKind::Mannequin));
        app.world_mut().entity_mut(person).insert(Character::default());
        for of in [wall, person, me, Entity::PLACEHOLDER] {
            assert!(!set(&mut app, me, of, true) && !simulates(&mut app, me, of), "{of}");
        }
        assert!(set(&mut app, me, wall, false), "it's off");
        // Attached, they stay so: a flashlight in a hand isn't dropped.
        let lamp = spawn_object(app.world_mut(), &LevelObjectData::new("Lamp", Transform::IDENTITY, ObjectKind::Empty));
        for of in [wall, lamp] {
            ActorContext { ecs: app.world_mut(), entity: me }.transform().attach(of, me, Transform::from_xyz(-8.0, 0.5, 0.0));
            assert!(!set(&mut app, me, of, true));
            assert_eq!(ActorContext { ecs: app.world_mut(), entity: me }.transform().attach_parent(of), Some(me));
            ActorContext { ecs: app.world_mut(), entity: me }.transform().detach(of);
        }

        // Off while attached: let go of, it stays. On while attached: let go of first.
        for on in [false, true] {
            let mut ctx = ActorContext { ecs: app.world_mut(), entity: me };
            ctx.transform().attach(heavy, me, Transform::from_xyz(-4.0, 5.0, 0.0));
            assert!(ctx.physics().set_simulating(heavy, on));
            assert_eq!(ctx.transform().attach_parent(heavy).is_none(), on);
            ctx.transform().detach(heavy);
            assert_eq!(ctx.physics().is_simulating(heavy), on);
            run(&mut app, 0.5);
            assert_eq!(place(&app, heavy).y < 4.5, on, "{}", place(&app, heavy));
        }

        stop(&mut app);
        assert_eq!((place(&app, heavy), place(&app, shelf)), (Vec3::new(0.0, 9.0, 0.0), Vec3::new(8.0, 3.0, 0.0)));
        let has = |app: &App, of: Entity| app.world().get::<PhysicsProp>(of).map(|p| p.mass);
        assert_eq!((has(&app, heavy), has(&app, shelf)), (Some(12.0), None));
        assert_eq!(app.world_mut().query::<&ColliderOwner>().iter(app.world()).count(), 0);
    }
}
