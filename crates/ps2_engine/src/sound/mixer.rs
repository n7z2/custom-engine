//! Plays [`Voice`]s on the sound card, with the `kira` library.
//!
//! Master > one track per [`SoundBus`] > one track per voice, with a filter.

use std::collections::HashMap;

use bevy::prelude::*;
use kira::{
    backend::Backend,
    effect::filter::{FilterBuilder, FilterHandle},
    sound::static_sound::StaticSoundHandle,
    track::{TrackBuilder, TrackHandle},
    AudioManager, AudioManagerSettings, Decibels, DefaultBackend, Tween,
};

use super::{update_voices, SoundBus, SoundFile, SoundVolumes, Voice};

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
    buses: Vec<TrackHandle>,
    playing: HashMap<Entity, Playing>,
    volumes: Option<SoundVolumes>,
}

struct Playing {
    round: u32,
    sound: StaticSoundHandle,
    filter: FilterHandle,
    /// Dropping it removes the track, once the sound is done.
    _track: TrackHandle,
}

impl<B: Backend> Mixer<B> {
    pub fn new(settings: AudioManagerSettings<B>) -> Result<Self, String>
    where
        B::Error: std::fmt::Debug,
    {
        let mut manager = AudioManager::new(settings).map_err(|e| format!("{e:?}"))?;
        let mut buses = Vec::new();
        for _ in SoundBus::ALL {
            let track = manager.add_sub_track(TrackBuilder::new()).map_err(|e| e.to_string())?;
            buses.push(track);
        }
        Ok(Self { manager, buses, playing: default(), volumes: None })
    }
}

fn decibels(gain: f32) -> Decibels {
    if gain <= INAUDIBLE {
        Decibels::SILENCE
    } else {
        Decibels(20.0 * gain.log10())
    }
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
) {
    let mixer = &mut *mixer;
    if mixer.volumes.as_ref() != Some(&*volumes) {
        mixer.manager.main_track().set_volume(decibels(volumes.master), smooth());
        for (track, volume) in mixer.buses.iter_mut().zip(volumes.buses) {
            track.set_volume(decibels(volume), smooth());
        }
        mixer.volumes = Some(volumes.clone());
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

    for (entity, voice, SoundFile(data)) in audible {
        let heard = voice.heard;
        if let Some(playing) = mixer.playing.get_mut(&entity) {
            playing.sound.set_volume(decibels(heard.gain), smooth());
            playing.sound.set_panning(heard.pan, smooth());
            playing.sound.set_playback_rate(f64::from(voice.speed()), smooth());
            playing.filter.set_cutoff(f64::from(heard.cutoff), smooth());
            continue;
        }
        // New, or it came back within earshot: then not from the beginning.
        let mut builder = TrackBuilder::new().persist_until_sounds_finish(true);
        let filter = builder.add_effect(FilterBuilder::new().cutoff(f64::from(heard.cutoff)));
        let bus = SoundBus::ALL.iter().position(|b| *b == voice.sound.bus).unwrap_or(0);
        let Ok(mut track) = mixer.buses[bus].add_sub_track(builder) else {
            continue;
        };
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
                Playing { round: voice.round, sound, filter, _track: track },
            );
        }
    }
}
