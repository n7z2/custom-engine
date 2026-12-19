//! Plays [`Voice`]s on the sound card, with the `kira` library.
//!
//! Master > one track per sound group (Project Settings > Sound), made when a
//! sound first plays in it > one track per voice, with a filter.

use std::collections::HashMap;

use bevy::prelude::*;
use kira::{
    backend::Backend,
    effect::{
        filter::{FilterBuilder, FilterHandle},
        reverb::{ReverbBuilder, ReverbHandle},
    },
    sound::static_sound::StaticSoundHandle,
    track::{SendTrackBuilder, SendTrackHandle, TrackBuilder, TrackHandle},
    AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Mix, Tween,
};

use super::{zone::Acoustics, update_voices, SoundFile, SoundVolumes, Voice};
use crate::{
    pause::{not_paused, GamePause},
    project::{ProjectSettings, ProjectSound},
};

/// More than this at once can't be told apart.
const MAX_AUDIBLE: usize = 32;
const INAUDIBLE: f32 = 0.001;

pub struct MixerPlugin;

impl Plugin for MixerPlugin {
    fn build(&self, app: &mut App) {
        match Mixer::<DefaultBackend>::new(default()) {
            Ok(mixer) => {
                app.insert_non_send_resource(mixer)
                    .add_systems(PostUpdate, mix::<DefaultBackend>.after(update_voices));
            }
            Err(e) => warn!("No sound: {e}"),
        }
    }
}

pub(super) struct Mixer<B: Backend> {
    pub manager: AudioManager<B>,
    /// By the group's name ("" for sounds in none).
    groups: HashMap<String, TrackHandle>,
    playing: HashMap<Entity, Playing>,
    /// What the volumes were last set from.
    volumes: Option<(SoundVolumes, ProjectSound)>,
    /// The game is paused, and what plays with it.
    paused: bool,
    /// Only the echo of what's sent to it.
    echo: SendTrackHandle,
    room: ReverbHandle,
    acoustics: Acoustics,
}

struct Playing {
    round: u32,
    sound: StaticSoundHandle,
    filter: FilterHandle,
    /// Dropping it removes the track, once the sound is done.
    track: TrackHandle,
    /// Last sent to the echo.
    reverb: f32,
    /// The group whose track it's on.
    group: String,
}

impl<B: Backend> Mixer<B> {
    pub fn new(settings: AudioManagerSettings<B>) -> Result<Self, String>
    where
        B::Error: std::fmt::Debug,
    {
        let mut manager = AudioManager::new(settings).map_err(|e| format!("{e:?}"))?;
        let mut echo = SendTrackBuilder::new();
        let room = echo.add_effect(ReverbBuilder::new().mix(Mix::WET));
        let echo = manager.add_send_track(echo).map_err(|e| e.to_string())?;
        let (playing, acoustics) = (default(), default());
        Ok(Self { manager, groups: HashMap::new(), playing, volumes: None, paused: false, echo, room, acoustics })
    }
}

fn decibels(gain: f32) -> Decibels {
    if gain <= INAUDIBLE {
        Decibels::SILENCE
    } else {
        Decibels(20.0 * gain.log10())
    }
}

/// A group's volume: its own in the project, times what's set while playing.
fn group_volume(project: &ProjectSound, volumes: &SoundVolumes, name: &str) -> f32 {
    project.group(name).volume * volumes.group(name)
}

/// Long enough to hide the steps between frames.
fn smooth() -> Tween {
    Tween { duration: std::time::Duration::from_millis(40), ..default() }
}

pub(super) fn mix<B: Backend>(
    mut mixer: NonSendMut<Mixer<B>>,
    volumes: Res<SoundVolumes>,
    voices: Query<(Entity, &Voice)>,
    files: Res<Assets<SoundFile>>,
    acoustics: Res<Acoustics>,
    project: Option<Res<ProjectSettings>>,
    pause: Option<Res<GamePause>>,
) {
    let mixer = &mut *mixer;
    let project = project.map(|p| p.sound.clone()).unwrap_or_default();
    let volumes = &*volumes;
    if mixer.volumes.as_ref().is_none_or(|(v, p)| v != volumes || *p != project) {
        mixer.manager.main_track().set_volume(decibels(volumes.master), smooth());
        for (name, track) in &mut mixer.groups {
            track.set_volume(decibels(group_volume(&project, volumes, name)), smooth());
        }
        mixer.volumes = Some((volumes.clone(), project.clone()));
    }

    if mixer.acoustics != *acoustics {
        if acoustics.reverb > 0.0 {
            // At 1 it would never end.
            mixer.room.set_feedback(f64::from(acoustics.room.clamp(0.0, 0.97)), smooth());
            mixer.room.set_damping(f64::from(acoustics.soft.clamp(0.0, 1.0)), smooth());
        }
        mixer.acoustics = acoustics.clone();
    }

    // The game is paused: what plays waits where it is, and nothing starts.
    if !not_paused(pause) {
        if !mixer.paused {
            for playing in mixer.playing.values_mut() {
                playing.sound.pause(smooth());
            }
            mixer.paused = true;
        }
        return;
    }

    let mut audible: Vec<(Entity, &Voice, &SoundFile)> = voices
        .iter()
        .filter(|(_, v)| v.heard.gain > INAUDIBLE && v.wait <= 0.0)
        .filter_map(|(e, v)| Some((e, v, files.get(&v.file)?)))
        .collect();
    audible.sort_by(|a, b| b.1.heard.gain.total_cmp(&a.1.heard.gain));
    audible.truncate(MAX_AUDIBLE);

    mixer.playing.retain(|entity, playing| {
        let keep = audible.iter().any(|(e, v, _)| e == entity && v.round == playing.round);
        if !keep {
            playing.sound.stop(smooth());
        }
        keep
    });
    if mixer.paused {
        for playing in mixer.playing.values_mut() {
            playing.sound.resume(smooth());
        }
        mixer.paused = false;
    }

    for (entity, voice, SoundFile(data)) in audible {
        let heard = voice.heard;
        let group = project.group(&voice.sound.group);
        let reverb = if group.reverb { acoustics.reverb } else { 0.0 };
        // Moved to another group: on again, in that one's track.
        if mixer.playing.get(&entity).is_some_and(|p| p.group != group.name) {
            if let Some(mut moved) = mixer.playing.remove(&entity) {
                moved.sound.stop(smooth());
            }
        }
        if let Some(playing) = mixer.playing.get_mut(&entity) {
            playing.sound.set_volume(decibels(heard.gain), smooth());
            playing.sound.set_panning(heard.pan, smooth());
            playing.sound.set_playback_rate(f64::from(voice.speed()), smooth());
            playing.filter.set_cutoff(f64::from(heard.cutoff), smooth());
            if playing.reverb != reverb {
                // Fails only if the voice wasn't made with it, and all are.
                let _ = playing.track.set_send(&mixer.echo, decibels(reverb), smooth());
                playing.reverb = reverb;
            }
            continue;
        }
        // New, or it came back within earshot: then not from the beginning.
        let mut builder = TrackBuilder::new().persist_until_sounds_finish(true).with_send(&mixer.echo, decibels(reverb));
        let filter = builder.add_effect(FilterBuilder::new().cutoff(f64::from(heard.cutoff)));
        let group_track = match mixer.groups.entry(group.name.clone()) {
            std::collections::hash_map::Entry::Occupied(track) => track.into_mut(),
            std::collections::hash_map::Entry::Vacant(new) => {
                let volume = decibels(group_volume(&project, volumes, &group.name));
                let Ok(track) = mixer.manager.add_sub_track(TrackBuilder::new().volume(volume)) else {
                    continue;
                };
                if !group.name.is_empty() && !project.groups.is_empty() && project.find_group(&group.name).is_none() {
                    warn!("No sound group called \"{}\" in Project Settings > Sound: played at full volume", group.name);
                }
                new.insert(track)
            }
        };
        let Ok(mut track) = group_track.add_sub_track(builder) else {
            continue;
        };
        // Not from the beginning if it came back (or changed group) after a while.
        let mut data = data
            .volume(decibels(heard.gain))
            .panning(heard.pan)
            .playback_rate(f64::from(voice.speed()));
        if voice.age > 0.1 {
            data = data.start_position(f64::from(voice.age)).fade_in_tween(smooth());
        }
        if voice.sound.seamless() {
            data = data.loop_region(..);
        }
        if let Ok(sound) = track.play(data) {
            mixer.playing.insert(
                entity,
                Playing { round: voice.round, sound, filter, track, reverb, group: group.name },
            );
        }
    }
}
