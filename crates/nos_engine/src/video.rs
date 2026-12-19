//! Video textures – put a playing video on any mesh (a TV, a billboard, a
//! cinema screen...).
//!
//! Add [`VideoScreen`] to a mesh entity. A background thread decodes frames
//! and streams them into an `Image` that an unlit [`NosMaterial`] displays.
//!
//! * `VideoSource::TestPattern` works out of the box (animated colour bars).
//! * `VideoSource::File` needs the `video-ffmpeg` cargo feature.
//!
//! Decoding is done straight at the screen's (low) resolution, which is both
//! cheap and authentic – PS2 FMV textures were tiny.

use std::{path::PathBuf, time::Duration};

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use crossbeam_channel::{bounded, Receiver, Sender};

use crate::{pause::not_paused, render::NosMaterial};

pub struct VideoTexturePlugin;

impl Plugin for VideoTexturePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (start_video_screens, upload_video_frames.run_if(not_paused)).chain());
    }
}

#[derive(Clone, Debug)]
pub enum VideoSource {
    /// Animated SMPTE-ish colour bars. No dependencies.
    TestPattern,
    /// A video file on disk (absolute, or relative to the working directory).
    File(PathBuf),
}

#[derive(Component, Clone, Debug)]
pub struct VideoScreen {
    pub source: VideoSource,
    pub resolution: UVec2,
    pub looping: bool,
    /// Brightness multiplier (screens are unlit).
    pub brightness: f32,
}

impl Default for VideoScreen {
    fn default() -> Self {
        Self {
            source: VideoSource::TestPattern,
            resolution: UVec2::new(320, 240),
            looping: true,
            brightness: 1.0,
        }
    }
}

/// Runtime state; dropping it (despawn / remove) stops the decode thread.
#[derive(Component)]
pub struct VideoPlayback {
    receiver: Receiver<Vec<u8>>,
    pub image: Handle<Image>,
    pub material: Handle<NosMaterial>,
}

fn start_video_screens(
    mut commands: Commands,
    screens: Query<(Entity, &VideoScreen), Added<VideoScreen>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<NosMaterial>>,
) {
    for (entity, screen) in &screens {
        let (w, h) = (screen.resolution.x.max(1), screen.resolution.y.max(1));
        let image = images.add(Image::new_fill(
            Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[0, 0, 0, 255],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        ));
        let b = screen.brightness;
        let material = materials.add(NosMaterial {
            texture: Some(image.clone()),
            base_color: Color::linear_rgb(b, b, b),
            unlit: true,
            ..default()
        });

        // Small bounded channel: the decoder blocks instead of racing ahead.
        let (tx, rx) = bounded::<Vec<u8>>(2);
        let source = screen.source.clone();
        let looping = screen.looping;
        let spawned = std::thread::Builder::new()
            .name("video-decode".into())
            .spawn(move || match source {
                VideoSource::TestPattern => test_pattern(w, h, tx),
                VideoSource::File(path) => decode_file(path, w, h, looping, tx),
            });
        if let Err(e) = spawned {
            error!("failed to start video thread: {e}");
        }

        commands.entity(entity).insert((
            MeshMaterial3d(material.clone()),
            VideoPlayback {
                receiver: rx,
                image,
                material,
            },
        ));
    }
}

/// Not while the game is paused: the picture stands still, and its decoder
/// waits with the next frames ready.
fn upload_video_frames(
    playbacks: Query<&VideoPlayback>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<NosMaterial>>,
) {
    for playback in &playbacks {
        // Always show the newest frame, drop any backlog.
        let mut latest = None;
        while let Ok(frame) = playback.receiver.try_recv() {
            latest = Some(frame);
        }
        let Some(frame) = latest else { continue };
        if let Some(image) = images.get_mut(&playback.image) {
            image.data = Some(frame);
        }
        // Touch the material so its bind group picks up the new texture.
        let _ = materials.get_mut(&playback.material);
    }
}

fn test_pattern(w: u32, h: u32, tx: Sender<Vec<u8>>) {
    const BARS: [[u8; 3]; 7] = [
        [192, 192, 192],
        [192, 192, 0],
        [0, 192, 192],
        [0, 192, 0],
        [192, 0, 192],
        [192, 0, 0],
        [0, 0, 192],
    ];
    let mut t: u32 = 0;
    let mut seed: u32 = 0x1234_5678;
    loop {
        let mut frame = Vec::with_capacity((w * h * 4) as usize);
        let scan = (t * 2) % h;
        for y in 0..h {
            for x in 0..w {
                let bar = BARS[((x * 7) / w) as usize % 7];
                // xorshift noise for a bit of analogue grit
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let noise = (seed & 31) as i32 - 16;
                let roll = if y.abs_diff(scan) < 3 { 40 } else { 0 };
                let c = |v: u8| (v as i32 + noise + roll).clamp(0, 255) as u8;
                frame.extend_from_slice(&[c(bar[0]), c(bar[1]), c(bar[2]), 255]);
            }
        }
        if tx.send(frame).is_err() {
            return; // screen despawned
        }
        std::thread::sleep(Duration::from_millis(33));
        t = t.wrapping_add(1);
    }
}

#[cfg(not(feature = "video-ffmpeg"))]
fn decode_file(path: PathBuf, w: u32, h: u32, _looping: bool, tx: Sender<Vec<u8>>) {
    warn!(
        "Video file {path:?} needs the `video-ffmpeg` feature \
         (cargo run -p editor --features video-ffmpeg). Showing test pattern."
    );
    test_pattern(w, h, tx);
}

#[cfg(feature = "video-ffmpeg")]
fn decode_file(path: PathBuf, w: u32, h: u32, looping: bool, tx: Sender<Vec<u8>>) {
    if let Err(e) = ffmpeg_next::init() {
        error!("ffmpeg init failed: {e}");
        return;
    }
    loop {
        match ffmpeg_decode::decode_once(&path, w, h, &tx) {
            Ok(true) => {}
            Ok(false) => return, // receiver gone
            Err(e) => {
                error!("video {path:?}: {e}");
                return;
            }
        }
        if !looping {
            return;
        }
    }
}

#[cfg(feature = "video-ffmpeg")]
mod ffmpeg_decode {
    use std::{
        path::Path,
        time::{Duration, Instant},
    };

    use crossbeam_channel::Sender;
    use ffmpeg_next as ffmpeg;

    /// Decodes the file once. Returns `Ok(false)` if the screen went away.
    pub fn decode_once(
        path: &Path,
        w: u32,
        h: u32,
        tx: &Sender<Vec<u8>>,
    ) -> Result<bool, ffmpeg::Error> {
        let mut input = ffmpeg::format::input(&path)?;
        let (index, frame_time, parameters) = {
            let stream = input
                .streams()
                .best(ffmpeg::media::Type::Video)
                .ok_or(ffmpeg::Error::StreamNotFound)?;
            let rate = stream.avg_frame_rate();
            let frame_time = if rate.numerator() > 0 {
                Duration::from_secs_f64(rate.denominator() as f64 / rate.numerator() as f64)
            } else {
                Duration::from_millis(33)
            };
            (stream.index(), frame_time, stream.parameters())
        };

        let mut decoder = ffmpeg::codec::context::Context::from_parameters(parameters)?
            .decoder()
            .video()?;
        let mut scaler = ffmpeg::software::scaling::Context::get(
            decoder.format(),
            decoder.width(),
            decoder.height(),
            ffmpeg::format::Pixel::RGBA,
            w,
            h,
            ffmpeg::software::scaling::Flags::BILINEAR,
        )?;

        let mut next = Instant::now();
        for (stream, packet) in input.packets() {
            if stream.index() == index {
                decoder.send_packet(&packet)?;
                if !drain(&mut decoder, &mut scaler, w, h, frame_time, &mut next, tx)? {
                    return Ok(false);
                }
            }
        }
        decoder.send_eof()?;
        drain(&mut decoder, &mut scaler, w, h, frame_time, &mut next, tx)
    }

    fn drain(
        decoder: &mut ffmpeg::decoder::Video,
        scaler: &mut ffmpeg::software::scaling::Context,
        w: u32,
        h: u32,
        frame_time: Duration,
        next: &mut Instant,
        tx: &Sender<Vec<u8>>,
    ) -> Result<bool, ffmpeg::Error> {
        let mut decoded = ffmpeg::frame::Video::empty();
        while decoder.receive_frame(&mut decoded).is_ok() {
            let mut rgba = ffmpeg::frame::Video::empty();
            scaler.run(&decoded, &mut rgba)?;
            let stride = rgba.stride(0);
            let data = rgba.data(0);
            let row = (w * 4) as usize;
            let mut out = Vec::with_capacity(row * h as usize);
            for y in 0..h as usize {
                out.extend_from_slice(&data[y * stride..y * stride + row]);
            }

            // Pace to the video's frame rate.
            let now = Instant::now();
            if *next > now {
                std::thread::sleep(*next - now);
            } else if now - *next > Duration::from_secs(1) {
                *next = now;
            }
            *next += frame_time;

            if tx.send(out).is_err() {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        pause::{set_held, set_paused},
        testing::test_app_with,
    };

    /// A video's picture stands still while the game is paused or held, and goes
    /// on after. (The test pattern is new noise every frame.)
    #[test]
    fn a_video_waits_while_the_game_is_paused() {
        let mut app = test_app_with(60.0, VideoTexturePlugin);
        let video = VideoScreen { resolution: UVec2::new(16, 8), ..default() };
        let screen = app.world_mut().spawn((video, Transform::default())).id();
        app.update();
        let picture = |app: &App| {
            let image = &app.world().get::<VideoPlayback>(screen).unwrap().image;
            app.world().resource::<Assets<Image>>().get(image).unwrap().data.clone()
        };
        // Frames come from a thread of its own, in real time.
        let next = |app: &mut App, than: &Option<Vec<u8>>| {
            let start = std::time::Instant::now();
            while picture(app) == *than {
                assert!(start.elapsed() < Duration::from_secs(20), "no new picture");
                std::thread::sleep(Duration::from_millis(5));
                app.update();
            }
        };
        let blank = picture(&app);
        next(&mut app, &blank);
        for wait in [set_paused, set_held] {
            wait(app.world_mut(), true);
            app.update();
            let still = picture(&app);
            // Longer than it has frames ready.
            for _ in 0..10 {
                std::thread::sleep(Duration::from_millis(20));
                app.update();
                assert!(picture(&app) == still, "the picture moved");
            }
            wait(app.world_mut(), false);
            next(&mut app, &still);
        }
    }
}
