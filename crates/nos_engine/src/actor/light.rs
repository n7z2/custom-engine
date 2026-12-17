//! Lights from game code: a spot light added to any object, and the settings
//! of every light (placed in the level or added) changed while playing, like
//! Unreal's `USpotLightComponent` added to an actor and `ULightComponent`'s
//! setters. A flashlight, a lamp that flickers, a room's lights going out are
//! built from these (rule 13). Guide: `docs/manual/ActorContext.md`, "light".

use bevy::prelude::*;

use super::{group::LightGroup, StopSet};
use crate::{
    demo::DemoFlicker,
    render::{clamp_fog_glow, LightHidden, NosPointLight, NosSpotLight},
    EngineMode,
};

pub(super) fn build(app: &mut App) {
    app.add_systems(OnExit(EngineMode::Playing), put_lights_back.in_set(StopSet::Cleanup));
}

/// A spot light game code added; taken away when play stops.
#[derive(Component)]
struct SpotLightFromPlay;

/// Lights shown again and added ones taken away, before the level is put back
/// as it was (which puts back the placed lights' settings).
fn put_lights_back(
    mut commands: Commands,
    hidden: Query<Entity, With<LightHidden>>,
    added: Query<Entity, With<SpotLightFromPlay>>,
) {
    for entity in &hidden {
        commands.entity(entity).remove::<LightHidden>();
    }
    for entity in &added {
        commands.entity(entity).remove::<(NosSpotLight, SpotLightFromPlay)>();
    }
}

/// The settings every kind of light has, whichever it is.
enum AnyLight<'a> {
    Point(Mut<'a, NosPointLight>),
    Spot(Mut<'a, NosSpotLight>),
}

impl LightGroup<'_, '_> {
    fn with<R>(self, of: Entity, f: impl FnOnce(AnyLight) -> R) -> Option<R> {
        let mut entity = self.ctx.ecs.get_entity_mut(of).ok()?;
        if entity.contains::<NosSpotLight>() {
            return entity.get_mut::<NosSpotLight>().map(|l| f(AnyLight::Spot(l)));
        }
        entity.get_mut::<NosPointLight>().map(|l| f(AnyLight::Point(l)))
    }

    /// Gives `of` a spot light, drawn per pixel so its edge stays round,
    /// shining along its forward direction (−Z), until play stops: 1.8 bright,
    /// warm white, 14 m, 24° from the middle to the edge until set. Attach `of`
    /// to the player's view (`camera.object`) for a flashlight. Only one spot
    /// light is drawn at a time, the first shown; lamps placed in the level are
    /// lit per vertex and many. False if `of` is gone or already a light.
    /// Unreal: `AActor::AddComponentByClass` with a `USpotLightComponent`.
    pub fn add_spot_light(self, of: Entity) -> bool {
        let Ok(mut entity) = self.ctx.ecs.get_entity_mut(of) else {
            return false;
        };
        if entity.contains::<NosSpotLight>() || entity.contains::<NosPointLight>() {
            return false;
        }
        entity.insert((NosSpotLight::default(), SpotLightFromPlay));
        true
    }

    /// Switches a light off (`false`) or on again, keeping its settings, until
    /// play stops. A baked light's light stays in the walls. False if `of`
    /// isn't a light. Unreal: `USceneComponent::SetVisibility` on the light.
    pub fn set_visible(self, of: Entity, visible: bool) -> bool {
        let Ok(mut entity) = self.ctx.ecs.get_entity_mut(of) else {
            return false;
        };
        if !entity.contains::<NosSpotLight>() && !entity.contains::<NosPointLight>() {
            return false;
        }
        if visible {
            entity.remove::<LightHidden>();
        } else {
            entity.insert(LightHidden);
        }
        true
    }

    /// Whether it gives light; false if it isn't a light. Unreal:
    /// `USceneComponent::IsVisible`.
    pub fn is_visible(self, of: Entity) -> bool {
        let world = &*self.ctx.ecs;
        let is_light = world.get::<NosSpotLight>(of).is_some() || world.get::<NosPointLight>(of).is_some();
        is_light && world.get::<LightHidden>(of).is_none()
    }

    /// How bright it is (0 or more), until play stops; a light that flickers
    /// flickers around it. False if `of` isn't a light. Unreal:
    /// `ULightComponent::SetIntensity`.
    pub fn set_intensity(self, of: Entity, intensity: f32) -> bool {
        let intensity = intensity.max(0.0);
        if let Some(mut flicker) = self.ctx.ecs.get_mut::<DemoFlicker>(of) {
            flicker.base_intensity = intensity;
        }
        self.with(of, |light| match light {
            AnyLight::Point(mut l) => l.intensity = intensity,
            AnyLight::Spot(mut l) => l.intensity = intensity,
        })
        .is_some()
    }

    /// 0 if it isn't a light; the steady value of one that flickers. Unreal:
    /// `ULightComponent::Intensity`.
    pub fn intensity(self, of: Entity) -> f32 {
        if let Some(flicker) = self.ctx.ecs.get::<DemoFlicker>(of) {
            return flicker.base_intensity;
        }
        self.with(of, |light| match light {
            AnyLight::Point(l) => l.intensity,
            AnyLight::Spot(l) => l.intensity,
        })
        .unwrap_or(0.0)
    }

    /// Its colour (alpha left out), until play stops. False if `of` isn't a
    /// light. Unreal: `ULightComponent::SetLightColor`.
    pub fn set_colour(self, of: Entity, colour: Color) -> bool {
        let colour = colour.with_alpha(1.0);
        self.with(of, |light| match light {
            AnyLight::Point(mut l) => l.color = colour,
            AnyLight::Spot(mut l) => l.color = colour,
        })
        .is_some()
    }

    /// Transparent black if it isn't a light. Unreal: `ULightComponent::GetLightColor`.
    pub fn colour(self, of: Entity) -> Color {
        self.with(of, |light| match light {
            AnyLight::Point(l) => l.color,
            AnyLight::Spot(l) => l.color,
        })
        .unwrap_or(Color::NONE)
    }

    /// How far it reaches, in metres (at least 0.01), until play stops. False
    /// if `of` isn't a light. Unreal: `ULocalLightComponent::SetAttenuationRadius`.
    pub fn set_range(self, of: Entity, metres: f32) -> bool {
        let metres = metres.max(0.01);
        self.with(of, |light| match light {
            AnyLight::Point(mut l) => l.range = metres,
            AnyLight::Spot(mut l) => l.range = metres,
        })
        .is_some()
    }

    /// 0 if it isn't a light. Unreal: `ULocalLightComponent::AttenuationRadius`.
    pub fn range(self, of: Entity) -> f32 {
        self.with(of, |light| match light {
            AnyLight::Point(l) => l.range,
            AnyLight::Spot(l) => l.range,
        })
        .unwrap_or(0.0)
    }

    /// A spot light's cone: degrees from its middle to its edge (0 to 89, NaN
    /// as 0; the edge is soft), until play stops. False if `of` isn't a spot light (an
    /// added one, or a Spot Light placed in the level). Unreal:
    /// `USpotLightComponent::SetOuterConeAngle`.
    pub fn set_cone_angle(self, of: Entity, degrees: f32) -> bool {
        // NaN counts as 0, as below 0 does.
        let degrees = if degrees.is_nan() { 0.0 } else { degrees.clamp(0.0, 89.0) };
        self.with(of, |light| match light {
            AnyLight::Point(mut l) if l.angle.is_some() => {
                l.angle = Some(degrees);
                true
            }
            AnyLight::Point(_) => false,
            AnyLight::Spot(mut l) => {
                l.angle = degrees;
                true
            }
        })
        .unwrap_or(false)
    }

    /// 0 if it isn't a spot light. Unreal: `USpotLightComponent::OuterConeAngle`.
    pub fn cone_angle(self, of: Entity) -> f32 {
        self.with(of, |light| match light {
            AnyLight::Point(l) => l.angle.unwrap_or(0.0),
            AnyLight::Spot(l) => l.angle,
        })
        .unwrap_or(0.0)
    }

    /// Whether things cast shadows in its light, until play stops. Every light
    /// does unless set otherwise (a placed light: its Shadows in Properties).
    /// Lit per pixel they're drawn in real time, as the project's Shadow
    /// Quality says (a tube light's from its middle); lit per vertex, a baked light's
    /// shadows stay in the walls as they were baked and dynamic lights cast
    /// none. False if `of` isn't a light. Unreal:
    /// `ULightComponent::SetCastShadows`.
    pub fn set_cast_shadows(self, of: Entity, on: bool) -> bool {
        self.with(of, |light| match light {
            AnyLight::Point(mut l) => l.shadows = on,
            AnyLight::Spot(mut l) => l.shadows = on,
        })
        .is_some()
    }

    /// False if it isn't a light. Unreal: `ULightComponent::CastShadows`.
    pub fn casts_shadows(self, of: Entity) -> bool {
        self.with(of, |light| match light {
            AnyLight::Point(l) => l.shadows,
            AnyLight::Spot(l) => l.shadows,
        })
        .unwrap_or(false)
    }

    /// How much its light shows in volumetric fog, as a share of what it'd be (0
    /// for none, 1 as it is, at most 100), until play stops: a stronger shaft or
    /// glow without lighting the room more. Counts when lit per pixel, where
    /// there is such fog. False if `of` isn't a light. Unreal:
    /// `ULightComponent::SetVolumetricScatteringIntensity`.
    pub fn set_fog_glow(self, of: Entity, share: f32) -> bool {
        let share = clamp_fog_glow(share);
        self.with(of, |light| match light {
            AnyLight::Point(mut l) => l.fog_glow = share,
            AnyLight::Spot(mut l) => l.fog_glow = share,
        })
        .is_some()
    }

    /// 0 if it isn't a light. Unreal:
    /// `ULightComponent::VolumetricScatteringIntensity`.
    pub fn fog_glow(self, of: Entity) -> f32 {
        self.with(of, |light| match light {
            AnyLight::Point(l) => l.fog_glow,
            AnyLight::Spot(l) => l.fog_glow,
        })
        .unwrap_or(0.0)
    }

    /// Whether its light fades evenly to its range, until play stops, instead of
    /// as a real lamp's, which is very bright close by: a flashlight held near a
    /// wall, a lamp right beside one. Counts when lit per pixel; lit per vertex
    /// every light fades so. False if `of` isn't a light. Unreal:
    /// `UPointLightComponent::SetUseInverseSquaredFalloff`, turned off.
    pub fn set_fades_evenly(self, of: Entity, on: bool) -> bool {
        self.with(of, |light| match light {
            AnyLight::Point(mut l) => l.fades_evenly = on,
            AnyLight::Spot(mut l) => l.fades_evenly = on,
        })
        .is_some()
    }

    /// False if it isn't a light, or fades as a real lamp's. Unreal:
    /// `UPointLightComponent::bUseInverseSquaredFalloff`, turned off.
    pub fn fades_evenly(self, of: Entity) -> bool {
        self.with(of, |light| match light {
            AnyLight::Point(l) => l.fades_evenly,
            AnyLight::Spot(l) => l.fades_evenly,
        })
        .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        actor::ActorContext,
        level::{spawn_object, LevelObjectData, ObjectKind},
        render::LightMobility,
        testing::{run, stop, test_app},
    };

    fn spot_query(app: &mut App) -> Vec<Entity> {
        let mut query = app.world_mut().query_filtered::<Entity, With<NosSpotLight>>();
        query.iter(app.world()).collect()
    }

    #[test]
    fn spot_lights_are_added_set_and_taken_away_on_stop() {
        let mut app = test_app(60.0);
        let torch = spawn_object(app.world_mut(), &LevelObjectData::new("Torch", Transform::IDENTITY, ObjectKind::Empty));
        run(&mut app, 0.1);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: torch };
        assert!(!ctx.light().is_visible(torch), "not a light yet");
        assert!(!ctx.light().set_intensity(torch, 2.0));
        assert!(ctx.light().add_spot_light(torch));
        assert!(!ctx.light().add_spot_light(torch), "it has one");
        assert!(ctx.light().is_visible(torch));
        assert_eq!(ctx.light().intensity(torch), 1.8);
        assert_eq!(ctx.light().range(torch), 14.0);
        assert_eq!(ctx.light().cone_angle(torch), 24.0);

        assert!(ctx.light().set_intensity(torch, 3.0));
        assert!(ctx.light().set_colour(torch, Color::srgba(1.0, 0.5, 0.25, 0.1)));
        assert!(ctx.light().set_range(torch, 6.0));
        assert!(ctx.light().set_cone_angle(torch, 120.0));
        assert_eq!(ctx.light().intensity(torch), 3.0);
        assert_eq!(ctx.light().colour(torch), Color::srgba(1.0, 0.5, 0.25, 1.0));
        assert_eq!(ctx.light().range(torch), 6.0);
        assert_eq!(ctx.light().cone_angle(torch), 89.0, "within a half turn");
        ctx.light().set_cone_angle(torch, f32::NAN);
        assert_eq!(ctx.light().cone_angle(torch), 0.0, "NaN as 0");
        ctx.light().set_intensity(torch, -1.0);
        ctx.light().set_range(torch, 0.0);
        assert_eq!((ctx.light().intensity(torch), ctx.light().range(torch)), (0.0, 0.01));

        assert!(ctx.light().set_visible(torch, false));
        assert!(!ctx.light().is_visible(torch));
        assert!(ctx.components().get::<LightHidden>(torch).is_some(), "left out when drawing");
        assert!(ctx.light().set_visible(torch, true));
        assert!(ctx.light().is_visible(torch));
        ctx.light().set_visible(torch, false);

        assert!(ctx.light().casts_shadows(torch), "on, as every light");
        assert!(ctx.light().set_cast_shadows(torch, false));
        assert!(!ctx.light().casts_shadows(torch));
        assert_eq!(ctx.light().fog_glow(torch), 1.0, "in fog as it is");
        for (set, kept) in [(2.5, 2.5), (-1.0, 0.0), (f32::NAN, 0.0), (f32::INFINITY, 100.0)] {
            assert!(ctx.light().set_fog_glow(torch, set));
            assert_eq!(ctx.light().fog_glow(torch), kept, "{set}");
        }
        assert!(!ctx.components().get::<NosSpotLight>(torch).unwrap().shadows);
        assert!(!ctx.light().fades_evenly(torch), "as a real lamp unless told");
        assert!(ctx.light().set_fades_evenly(torch, true) && ctx.light().fades_evenly(torch));

        stop(&mut app);
        assert!(spot_query(&mut app).is_empty(), "taken away on Stop");
        assert!(app.world().get::<LightHidden>(torch).is_none());
    }

    #[test]
    fn placed_lights_are_set_and_put_back_on_stop() {
        let mut app = test_app(60.0);
        let point = ObjectKind::PointLight { color: [1.0; 3], intensity: 1.0, range: 5.0, mode: LightMobility::Dynamic, length: 0.0, shadows: false, fog_glow: 3.0, fades_evenly: true };
        let spot = ObjectKind::SpotLight { color: [1.0; 3], intensity: 1.0, range: 5.0, angle: 30.0, mode: LightMobility::Dynamic, shadows: false, fog_glow: 1.0, fades_evenly: false };
        let lamp = LevelObjectData { flicker: true, ..LevelObjectData::new("Lamp", Transform::IDENTITY, point) };
        let lamp = spawn_object(app.world_mut(), &lamp);
        let spot = spawn_object(app.world_mut(), &LevelObjectData::new("Spot", Transform::IDENTITY, spot));
        run(&mut app, 0.1);
        let mut ctx = ActorContext { ecs: app.world_mut(), entity: lamp };
        assert!(!ctx.light().add_spot_light(lamp), "already a light");
        assert!(ctx.light().set_intensity(lamp, 0.5));
        assert!(ctx.light().set_colour(lamp, Color::srgb(1.0, 0.0, 0.0)));
        assert!(!ctx.light().set_cone_angle(lamp, 10.0), "a point light has no cone");
        assert_eq!(ctx.light().cone_angle(lamp), 0.0);
        assert!(ctx.light().set_cone_angle(spot, 10.0));
        assert_eq!(ctx.light().cone_angle(spot), 10.0);
        assert!(ctx.light().set_visible(lamp, false));
        assert!(!ctx.light().is_visible(lamp));
        assert_eq!(ctx.components().get::<DemoFlicker>(lamp).unwrap().base_intensity, 0.5, "flickers around it");
        assert_eq!(ctx.light().intensity(lamp), 0.5);
        assert!(!ctx.light().casts_shadows(spot), "as placed");
        assert!(ctx.light().set_cast_shadows(lamp, true) && ctx.light().set_cast_shadows(spot, true));
        assert!(ctx.light().casts_shadows(lamp) && ctx.light().casts_shadows(spot));
        let nothing = Entity::from_raw(9999);
        assert_eq!(ctx.light().fog_glow(lamp), 3.0, "as placed");
        assert!(ctx.light().set_fog_glow(spot, 0.5));
        assert_eq!(ctx.light().fog_glow(spot), 0.5);
        assert!(ctx.light().fades_evenly(lamp), "as placed");
        assert!(ctx.light().set_fades_evenly(lamp, false) && !ctx.light().fades_evenly(lamp));
        assert!(!ctx.light().set_fades_evenly(nothing, true) && !ctx.light().fades_evenly(nothing), "not a light");
        assert!(!ctx.light().set_fog_glow(nothing, 1.0) && ctx.light().fog_glow(nothing) == 0.0, "not a light");
        assert!(!ctx.light().set_cast_shadows(nothing, true) && !ctx.light().casts_shadows(nothing), "not a light");

        stop(&mut app);
        let light = app.world().get::<NosPointLight>(lamp).unwrap();
        assert_eq!((light.intensity, light.color), (1.0, Color::srgb(1.0, 1.0, 1.0)), "as placed again");
        assert!(!light.shadows, "its Shadows as placed");
        assert_eq!(app.world().get::<NosPointLight>(spot).unwrap().angle, Some(30.0));
        assert!(app.world().get::<LightHidden>(lamp).is_none());
    }
}
