//! The sky and its sun from game code: the time of day
//! ([`crate::render::time_of_day`]), whether the sun casts shadows and how much
//! it shows in fog, until play stops. Like Unreal's directional light turned from code with the sky
//! following it. How fast time goes by is the game's: it sets the time as
//! often as it wants (rule 13).

use bevy::prelude::*;

use super::{group::SkyGroup, StopSet};
use crate::{
    level::{LevelObject, ObjectKind},
    render::{clamp_fog_glow, sky::Sky, time_of_day::{time_of, within_a_day}, NosEnvironment},
    EngineMode,
};

pub(super) fn build(app: &mut App) {
    app.add_systems(OnExit(EngineMode::Playing), put_sun_back.in_set(StopSet::Cleanup));
}

/// Level Settings' Sun shadows and Sun fog glow as they were before game code
/// changed one. Taken away with the level it belongs to (`level::replace_level`).
#[derive(Resource)]
pub(crate) struct SunBefore {
    shadows: bool,
    fog_glow: f32,
}

/// The skies' time goes back with their objects (`restore_level`).
fn put_sun_back(mut commands: Commands, before: Option<Res<SunBefore>>, mut env: ResMut<NosEnvironment>) {
    if let Some(before) = before {
        (env.sun_shadows, env.sun_fog_glow) = (before.shadows, before.fog_glow);
        commands.remove_resource::<SunBefore>();
    }
}

/// The level's light, to change its sun until play stops.
fn change_sun(world: &mut World) -> Mut<'_, NosEnvironment> {
    let env = world.resource::<NosEnvironment>();
    let before = SunBefore { shadows: env.sun_shadows, fog_glow: env.sun_fog_glow };
    if !world.contains_resource::<SunBefore>() {
        world.insert_resource(before);
    }
    world.resource_mut::<NosEnvironment>()
}

impl SkyGroup<'_, '_> {
    /// Sets the time of day in hours, 0 to 24 (18.5 is half past six in the
    /// evening; more or less goes round: 25 is 1), until play stops: the sky's
    /// sun or moon, colours and stars, and the level's sun, ambient light, fog
    /// and clouds are those of that time from the next frame. Every Sky object
    /// of the level gets it, so one shown later has it too. How fast time goes
    /// by is the game's: call it as often as it should change. Lit per vertex,
    /// the light baked into static objects stays as it was baked; the sky, the
    /// fog, moving objects and what isn't baked follow. False if the level has
    /// no Sky, or `hours` isn't a number. Unreal: the directional light's
    /// `SetActorRotation` with the sky following it, or the Sun and Sky actor's
    /// Solar Time.
    pub fn set_time_of_day(self, hours: f32) -> bool {
        if !hours.is_finite() {
            return false;
        }
        let time = Some(within_a_day(hours));
        let mut found = false;
        let mut objects = self.ctx.ecs.query::<&mut LevelObject>();
        for mut object in objects.iter_mut(self.ctx.ecs) {
            let ObjectKind::Sky(Sky { time: now, .. }) = &object.0 else { continue };
            found = true;
            // Changed only if it is: others look at objects that changed.
            if *now != time {
                if let ObjectKind::Sky(sky) = &mut object.0 {
                    sky.time = time;
                }
            }
        }
        found
    }

    /// The time of day in hours, 0 up to 24: the one set, or the Sky's own
    /// (Properties > Time of day). `None` if it has none, or the level has no
    /// Sky. Unreal: the Sun and Sky actor's Solar Time.
    pub fn time_of_day(self) -> Option<f32> {
        let mut objects = self.ctx.ecs.query::<(&LevelObject, Option<&InheritedVisibility>)>();
        let mut hidden = None;
        for (object, visible) in objects.iter(self.ctx.ecs) {
            let ObjectKind::Sky(sky) = &object.0 else { continue };
            if visible.is_some_and(|v| v.get()) {
                return time_of(sky);
            }
            hidden = hidden.or(Some(sky));
        }
        hidden.and_then(time_of)
    }

    /// Whether things cast shadows in the sun's (or moon's) light, until play
    /// stops: Level Settings' Sun shadows, on unless the level says otherwise.
    /// Lit per pixel they're drawn in real time; lit per vertex, the shadows
    /// baked into static objects stay as baked and moving objects follow.
    /// Unreal: `ULightComponent::SetCastShadows` on the directional light.
    pub fn set_sun_shadows(self, on: bool) {
        let world = &mut *self.ctx.ecs;
        if world.resource::<NosEnvironment>().sun_shadows != on {
            change_sun(world).sun_shadows = on;
        }
    }

    /// Unreal: `ULightComponent::CastShadows` of the directional light.
    pub fn sun_shadows(self) -> bool {
        self.ctx.ecs.resource::<NosEnvironment>().sun_shadows
    }

    /// How much the sun's (or moon's) light shows in volumetric fog, as a share
    /// of what it'd be (0 for none, 1 as it is, at most 100), until play stops:
    /// Level Settings' Sun fog glow. Stronger shafts through a window without
    /// lighting the level more. Counts when lit per pixel, where there is such
    /// fog. Unreal: `ULightComponent::SetVolumetricScatteringIntensity` on the
    /// directional light.
    pub fn set_sun_fog_glow(self, share: f32) {
        let share = clamp_fog_glow(share);
        let world = &mut *self.ctx.ecs;
        if world.resource::<NosEnvironment>().sun_fog_glow != share {
            change_sun(world).sun_fog_glow = share;
        }
    }

    /// Unreal: `ULightComponent::VolumetricScatteringIntensity` of the
    /// directional light.
    pub fn sun_fog_glow(self) -> f32 {
        self.ctx.ecs.resource::<NosEnvironment>().sun_fog_glow
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        actor::ActorContext,
        level::{collect_level, replace_level, spawn_object, LevelObjectData},
        testing::{run, stop, test_app},
    };

    fn sky(name: &str, sky: Sky) -> LevelObjectData {
        LevelObjectData::new(name, Transform::IDENTITY, ObjectKind::Sky(sky))
    }

    #[test]
    fn the_time_is_set_on_the_levels_skies_and_put_back_on_stop() {
        let mut app = test_app(60.0);
        let other = LevelObjectData::new("Thing", Transform::IDENTITY, ObjectKind::Empty);
        let thing = spawn_object(app.world_mut(), &other);
        run(&mut app, 0.1);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: thing };
        assert!(!ctx.sky().set_time_of_day(6.0), "no sky");
        assert_eq!(ctx.sky().time_of_day(), None);
        let odd = spawn_object(app.world_mut(), &sky("Odd", Sky { time: Some(f32::NAN), ..Sky::day() }));
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: thing };
        assert_eq!(ctx.sky().time_of_day(), None, "not a number, as written by hand in a file");
        app.world_mut().despawn(odd);

        spawn_object(app.world_mut(), &sky("Sky", Sky::day()));
        let later = spawn_object(app.world_mut(), &sky("Later", Sky { time: Some(3.0), ..Sky::dusk() }));
        app.world_mut().entity_mut(later).insert(Visibility::Hidden);
        run(&mut app, 0.1);
        let before = collect_level(app.world_mut(), "").objects;
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: thing };
        assert_eq!(ctx.sky().time_of_day(), None, "the one shown has none");
        assert!(ctx.sky().set_time_of_day(25.5));
        assert_eq!(ctx.sky().time_of_day(), Some(1.5), "goes round");
        assert!(!ctx.sky().set_time_of_day(f32::NAN));
        assert_eq!(ctx.sky().time_of_day(), Some(1.5));
        let times: Vec<Option<f32>> = collect_level(app.world_mut(), "")
            .objects
            .iter()
            .filter_map(|o| if let ObjectKind::Sky(sky) = &o.kind { Some(sky.time) } else { None })
            .collect();
        assert_eq!(times, [Some(1.5); 2]);

        stop(&mut app);
        assert_eq!(collect_level(app.world_mut(), "").objects, before);
    }

    #[test]
    fn the_suns_shadows_and_fog_glow_are_changed_and_put_back_on_stop() {
        let mut app = test_app(60.0);
        let thing = LevelObjectData::new("Thing", Transform::IDENTITY, ObjectKind::Empty);
        let id = spawn_object(app.world_mut(), &thing);
        run(&mut app, 0.1);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: id };
        assert!(ctx.sky().sun_shadows());
        ctx.sky().set_sun_shadows(false);
        ctx.sky().set_sun_shadows(true);
        ctx.sky().set_sun_shadows(false);
        assert!(!ctx.sky().sun_shadows());
        assert_eq!(ctx.sky().sun_fog_glow(), 1.0);
        for (set, kept) in [(6.0, 6.0), (-1.0, 0.0), (f32::NAN, 0.0), (1000.0, 100.0)] {
            ctx.sky().set_sun_fog_glow(set);
            assert_eq!(ctx.sky().sun_fog_glow(), kept, "{set}");
        }
        stop(&mut app);
        let env = app.world().resource::<NosEnvironment>();
        assert!(env.sun_shadows && env.sun_fog_glow == 1.0, "as the level says");

        // Another level opened meanwhile keeps its own.
        let mut app = test_app(60.0);
        let id = spawn_object(app.world_mut(), &thing);
        run(&mut app, 0.1);
        ActorContext { ecs: app.world_mut(), entity: id }.sky().set_sun_shadows(false);
        let mut next = crate::level::Level::empty("Next");
        next.environment.sun_shadows = false;
        app.init_resource::<crate::level::CurrentLevel>();
        app.init_resource::<crate::bake::BakeCountdown>();
        replace_level(app.world_mut(), &next);
        stop(&mut app);
        assert!(!app.world().resource::<NosEnvironment>().sun_shadows);
    }
}
