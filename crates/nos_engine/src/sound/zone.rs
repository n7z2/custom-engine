//! Boxes in which it sounds different: the echo of a bathroom or a hall, and
//! rain that's muffled once you're inside.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::{Attenuation, FalloffCurve, SoundShape};
use crate::{
    level::{LevelObject, ObjectKind},
    player::PlayerCamera,
};

/// Settings of a zone. Numbers go from 0 to 1 unless they say otherwise.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundZone {
    /// Metres. Turns with the object.
    pub size: [f32; 3],
    /// Metres outside the box over which it fades in.
    pub edge: f32,
    /// How much echo.
    pub reverb: f32,
    /// How long it lasts: a cupboard or a church.
    pub room: f32,
    /// How fast the echo loses its high tones: tiles or carpet.
    pub soft: f32,
    /// How loud sounds from outside the box are to someone inside it.
    pub outside: f32,
}

impl Default for SoundZone {
    fn default() -> Self {
        Self::living_room()
    }
}

impl SoundZone {
    pub fn living_room() -> Self {
        Self { size: [4.0, 2.7, 4.0], edge: 1.0, reverb: 0.12, room: 0.25, soft: 0.7, outside: 1.0 }
    }

    pub fn bathroom() -> Self {
        Self { reverb: 0.4, room: 0.5, soft: 0.1, ..Self::living_room() }
    }

    pub fn corridor() -> Self {
        Self { reverb: 0.35, room: 0.7, soft: 0.35, ..Self::living_room() }
    }

    pub fn cellar() -> Self {
        Self { reverb: 0.45, room: 0.8, soft: 0.55, outside: 0.4, ..Self::living_room() }
    }

    pub fn hall() -> Self {
        Self { reverb: 0.5, room: 0.93, soft: 0.3, ..Self::living_room() }
    }

    /// 1 in the box, 0 further away than its edge.
    fn weight(&self, place: &Isometry3d, at: Vec3) -> f32 {
        let shape = SoundShape::Box { size: self.size };
        let (falloff, curve) = (self.edge, FalloffCurve::Linear);
        Attenuation { shape, falloff, curve, through_walls: 1.0 }.at(place, at).0
    }
}

/// What the zones do to what the listener hears now.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Acoustics {
    pub reverb: f32,
    pub room: f32,
    pub soft: f32,
    /// Zones that keep outside sounds out, with how much the listener is in them.
    muffling: Vec<(SoundZone, Isometry3d, f32)>,
}

impl Acoustics {
    fn new<'a>(zones: impl Iterator<Item = (&'a SoundZone, Isometry3d)>, ears: Vec3) -> Self {
        let mut result = Self::default();
        let mut sum = 0.0;
        for (zone, place) in zones {
            let weight = zone.weight(&place, ears);
            if weight <= 0.0 {
                continue;
            }
            sum += weight;
            result.reverb += zone.reverb * weight;
            result.room += zone.room * weight;
            result.soft += zone.soft * weight;
            if zone.outside < 1.0 {
                result.muffling.push((zone.clone(), place, weight));
            }
        }
        if sum > 0.0 {
            // The kind of room is the average; next to a zone there's just less echo.
            result.reverb /= sum.max(1.0);
            result.room /= sum;
            result.soft /= sum;
        }
        result
    }

    /// How much of a sound reaches the listener; `None` is one from everywhere,
    /// like the wind outside.
    pub fn from_outside(&self, sound: Option<Vec3>) -> f32 {
        self.muffling
            .iter()
            .map(|(zone, place, inside)| {
                let outside = 1.0 - sound.map_or(0.0, |at| zone.weight(place, at));
                1.0 - (1.0 - zone.outside.clamp(0.0, 1.0)) * inside * outside
            })
            .product()
    }
}

pub(super) fn update_acoustics(
    zones: Query<(&LevelObject, &GlobalTransform)>,
    listeners: Query<&GlobalTransform, With<PlayerCamera>>,
    mut acoustics: ResMut<Acoustics>,
) {
    let ears = listeners.iter().next().copied().unwrap_or_default().translation();
    let zones = zones.iter().filter_map(|(object, at)| match &object.0 {
        ObjectKind::SoundZone(zone) => Some((zone, at.to_isometry())),
        _ => None,
    });
    acoustics.set_if_neq(Acoustics::new(zones, ears));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_blend_and_keep_outside_sounds_out() {
        let bathroom = SoundZone { size: [2.0; 3], ..SoundZone::bathroom() };
        let cellar = SoundZone { size: [2.0; 3], outside: 0.25, ..SoundZone::cellar() };
        let at = |x: f32| Isometry3d::from_translation(Vec3::new(x, 0.0, 0.0));
        let heard = |x: f32| {
            let zones = [(&bathroom, at(0.0)), (&cellar, at(10.0))];
            Acoustics::new(zones.into_iter(), Vec3::new(x, 0.0, 0.0))
        };
        assert_eq!(heard(0.0).reverb, bathroom.reverb);
        assert_eq!(heard(5.0), Acoustics::default());
        // Half way through the edge: half the echo of the same room.
        assert!((heard(1.5).reverb - bathroom.reverb / 2.0).abs() < 1e-5);
        assert_eq!(heard(1.5).room, bathroom.room);

        let cellar = heard(10.0);
        assert_eq!(cellar.from_outside(None), 0.25);
        assert_eq!(cellar.from_outside(Some(Vec3::ZERO)), 0.25);
        assert_eq!(cellar.from_outside(Some(Vec3::X * 10.5)), 1.0);
        assert_eq!(heard(0.0).from_outside(None), 1.0);
    }
}
