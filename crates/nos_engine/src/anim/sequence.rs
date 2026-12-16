//! Keyframe sequencer data model.
//!
//! A [`Sequence`] is a set of [`TransformTrack`]s. A track targets either a
//! named object in the level (`target = ["Door"]`) or a bone of a skinned
//! model (`target = ["Armature", "Hips", "Spine"]`, plus the exact glTF
//! `AnimationTargetId` in `target_id`).
//!
//! Sequences are plain data: saved / loaded as RON in `assets/sequences/`,
//! previewed by [`drive_active_sequence`], and converted to a Bevy
//! `AnimationClip` with [`Sequence::to_animation_clip`] for gameplay use.
//!
//! Values are stored as plain arrays so the file format doesn't depend on
//! Bevy's serde features.

use std::{collections::HashMap, path::Path};

use bevy::{
    animation::{animated_field, animation_curves::AnimatableCurve, AnimationTarget, AnimationTargetId},
    math::curve::UnevenSampleAutoCurve,
    prelude::*,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Interp {
    #[default]
    Linear,
    /// Hold value until the next key.
    Step,
    // TODO: Bezier with tangents, like UE's curve editor.
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TransformKey {
    pub time: f32,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    #[serde(default)]
    pub interp: Interp,
}

impl TransformKey {
    pub fn from_transform(time: f32, t: &Transform, interp: Interp) -> Self {
        Self {
            time,
            translation: t.translation.to_array(),
            rotation: t.rotation.to_array(),
            scale: t.scale.to_array(),
            interp,
        }
    }

    pub fn translation(&self) -> Vec3 {
        Vec3::from_array(self.translation)
    }
    pub fn rotation(&self) -> Quat {
        Quat::from_array(self.rotation).normalize()
    }
    pub fn scale(&self) -> Vec3 {
        Vec3::from_array(self.scale)
    }
    pub fn to_transform(&self) -> Transform {
        Transform {
            translation: self.translation(),
            rotation: self.rotation(),
            scale: self.scale(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TransformTrack {
    /// Name path from the animation root (or a single object name).
    pub target: Vec<String>,
    /// Exact glTF animation target id (bones), if known.
    #[serde(default)]
    pub target_id: Option<u128>,
    pub keys: Vec<TransformKey>,
}

impl TransformTrack {
    pub fn label(&self) -> String {
        self.target.last().cloned().unwrap_or_else(|| "<unnamed>".into())
    }

    /// Insert or replace the key at `key.time`, keeping keys sorted.
    pub fn set_key(&mut self, key: TransformKey) {
        const EPS: f32 = 1.0 / 240.0;
        if let Some(existing) = self.keys.iter_mut().find(|k| (k.time - key.time).abs() < EPS) {
            *existing = key;
        } else {
            self.keys.push(key);
            self.keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
    }

    pub fn remove_key_near(&mut self, time: f32, tolerance: f32) {
        self.keys.retain(|k| (k.time - time).abs() > tolerance);
    }

    pub fn sample(&self, time: f32) -> Option<Transform> {
        let first = self.keys.first()?;
        if time <= first.time || self.keys.len() == 1 {
            return Some(first.to_transform());
        }
        let last = self.keys.last()?;
        if time >= last.time {
            return Some(last.to_transform());
        }
        let i = self.keys.partition_point(|k| k.time <= time) - 1;
        let (a, b) = (&self.keys[i], &self.keys[i + 1]);
        if a.interp == Interp::Step {
            return Some(a.to_transform());
        }
        let s = ((time - a.time) / (b.time - a.time).max(1e-6)).clamp(0.0, 1.0);
        Some(Transform {
            translation: a.translation().lerp(b.translation(), s),
            rotation: a.rotation().slerp(b.rotation(), s),
            scale: a.scale().lerp(b.scale(), s),
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sequence {
    pub name: String,
    pub length: f32,
    pub fps: f32,
    pub tracks: Vec<TransformTrack>,
}

impl Default for Sequence {
    fn default() -> Self {
        Self {
            name: "NewSequence".into(),
            length: 5.0,
            fps: 30.0,
            tracks: Vec::new(),
        }
    }
}

impl Sequence {
    /// Key an object or bone by name at `time`.
    pub fn key_transform(&mut self, name: &str, time: f32, transform: &Transform) {
        let key = TransformKey::from_transform(time, transform, Interp::Linear);
        if let Some(track) = self
            .tracks
            .iter_mut()
            .find(|t| t.target.last().map(String::as_str) == Some(name))
        {
            track.set_key(key);
        } else {
            self.tracks.push(TransformTrack {
                target: vec![name.to_owned()],
                target_id: None,
                keys: vec![key],
            });
        }
    }

    pub fn save_ron(&self, path: &Path) -> Result<(), String> {
        let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|e| e.to_string())?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(path, text).map_err(|e| e.to_string())
    }

    pub fn load_ron(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        ron::from_str(&text).map_err(|e| e.to_string())
    }

    /// Convert to a Bevy `AnimationClip` (linear interpolation; Step keys are
    /// approximated). Bone tracks use their stored glTF target id; object
    /// tracks use `AnimationTargetId::from_names(target)` – give the object an
    /// `AnimationTarget` with that id to play it with an `AnimationPlayer`.
    pub fn to_animation_clip(&self) -> AnimationClip {
        let mut clip = AnimationClip::default();
        for track in &self.tracks {
            if track.keys.is_empty() {
                continue;
            }
            let id = match track.target_id {
                Some(raw) => AnimationTargetId(Uuid::from_u128(raw)),
                None => {
                    let names: Vec<Name> = track.target.iter().map(|s| Name::new(s.clone())).collect();
                    AnimationTargetId::from_names(names.iter())
                }
            };

            // Curves need at least two samples.
            let mut keys = track.keys.clone();
            if keys.len() == 1 {
                let mut k = keys[0].clone();
                k.time = (k.time + 1.0 / self.fps.max(1.0)).max(self.length);
                keys.push(k);
            }

            if let Ok(curve) =
                UnevenSampleAutoCurve::new(keys.iter().map(|k| (k.time, k.translation())))
            {
                clip.add_curve_to_target(
                    id,
                    AnimatableCurve::new(animated_field!(Transform::translation), curve),
                );
            }
            if let Ok(curve) = UnevenSampleAutoCurve::new(keys.iter().map(|k| (k.time, k.rotation())))
            {
                clip.add_curve_to_target(
                    id,
                    AnimatableCurve::new(animated_field!(Transform::rotation), curve),
                );
            }
            if let Ok(curve) = UnevenSampleAutoCurve::new(keys.iter().map(|k| (k.time, k.scale()))) {
                clip.add_curve_to_target(
                    id,
                    AnimatableCurve::new(animated_field!(Transform::scale), curve),
                );
            }
        }
        clip
    }
}

/// The sequence open in the editor's Sequencer / being played back.
#[derive(Resource, Debug, Default)]
pub struct ActiveSequence {
    pub sequence: Sequence,
    pub time: f32,
    pub playing: bool,
    pub looping: bool,
    /// Set when the time was changed by hand, so the pose is re-applied.
    pub scrubbed: bool,
    /// Restrict bone tracks to the skeleton driven by this AnimationPlayer.
    pub binding: Option<Entity>,
}

/// Applies the active sequence to named objects / bones.
pub fn drive_active_sequence(
    time: Res<Time>,
    mut active: ResMut<ActiveSequence>,
    mut targets: Query<(Option<&Name>, Option<&AnimationTarget>, &mut Transform)>,
) {
    let length = active.sequence.length.max(0.001);
    if active.playing {
        active.time += time.delta_secs();
        if active.time > length {
            if active.looping {
                active.time %= length;
            } else {
                active.time = length;
                active.playing = false;
            }
        }
    } else if !active.scrubbed {
        return;
    }
    active.scrubbed = false;
    if active.sequence.tracks.is_empty() {
        return;
    }

    let t = active.time;
    let binding = active.binding;
    let tracks = &active.sequence.tracks;
    let mut by_id: HashMap<u128, usize> = HashMap::new();
    let mut by_name: HashMap<&str, usize> = HashMap::new();
    for (i, track) in tracks.iter().enumerate() {
        match track.target_id {
            Some(id) => {
                by_id.insert(id, i);
            }
            None => {
                if let Some(name) = track.target.last() {
                    by_name.insert(name.as_str(), i);
                }
            }
        }
    }

    for (name, target, mut transform) in &mut targets {
        let index = match target {
            Some(target) if binding.is_none_or(|b| b == target.player) => {
                by_id.get(&target.id.0.as_u128()).copied()
            }
            _ => None,
        }
        .or_else(|| name.and_then(|n| by_name.get(n.as_str()).copied()));

        if let Some(sample) = index.and_then(|i| tracks[i].sample(t)) {
            *transform = sample;
        }
    }
}
