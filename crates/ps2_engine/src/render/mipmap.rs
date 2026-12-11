//! Filtering of textures loaded from files: blocky up close, smooth far away.

use bevy::{
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{TextureDimension, TextureFormat},
};

use super::Ps2RenderSettings;

/// Runs once per loaded texture. Ones made in code (videos, the screen) are
/// left alone.
pub(super) fn prepare_textures(
    mut events: EventReader<AssetEvent<Image>>,
    settings: Res<Ps2RenderSettings>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    for event in events.read() {
        let AssetEvent::Added { id } = event else { continue };
        if server.get_path(*id).is_none() {
            continue;
        }
        let Some(image) = images.get_mut(*id) else { continue };
        let mipped = settings.mipmaps && add_mipmaps(image);
        if settings.force_nearest_textures {
            let mut sampler = match &image.sampler {
                // Keep how it repeats, as set in Blender.
                ImageSampler::Descriptor(sampler) => sampler.clone(),
                ImageSampler::Default => ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::Repeat,
                    address_mode_v: ImageAddressMode::Repeat,
                    ..default()
                },
            };
            let far = if mipped { ImageFilterMode::Linear } else { ImageFilterMode::Nearest };
            sampler.mag_filter = ImageFilterMode::Nearest;
            sampler.min_filter = far;
            sampler.mipmap_filter = far;
            image.sampler = ImageSampler::Descriptor(sampler);
        }
    }
}

/// Appends copies of half the size, down to 1x1.
fn add_mipmaps(image: &mut Image) -> bool {
    let descriptor = &mut image.texture_descriptor;
    let (mut width, mut height) = (descriptor.size.width as usize, descriptor.size.height as usize);
    let supported = descriptor.format == TextureFormat::Rgba8UnormSrgb
        && descriptor.dimension == TextureDimension::D2
        && descriptor.size.depth_or_array_layers == 1
        && descriptor.mip_level_count == 1;
    let Some(data) = image.data.as_mut().filter(|data| supported && data.len() == width * height * 4)
    else {
        return false;
    };

    // Average light, not sRGB values, or fine patterns get darker far away.
    let to_linear: Vec<f32> = (0..256).map(|v| (v as f32 / 255.0).powf(2.2)).collect();
    let to_srgb: Vec<u8> = (0..=4095)
        .map(|v| ((v as f32 / 4095.0).powf(1.0 / 2.2) * 255.0).round() as u8)
        .collect();
    let mut from = 0;
    while width > 1 || height > 1 {
        let (w, h) = ((width / 2).max(1), (height / 2).max(1));
        let start = data.len();
        data.reserve(w * h * 4);
        for y in 0..h {
            let rows = [(y * 2).min(height - 1), (y * 2 + 1).min(height - 1)];
            for x in 0..w {
                let columns = [(x * 2).min(width - 1), (x * 2 + 1).min(width - 1)];
                let mut sum = [0.0; 4];
                for row in rows {
                    for column in columns {
                        let pixel = from + (row * width + column) * 4;
                        for channel in 0..3 {
                            sum[channel] += to_linear[data[pixel + channel] as usize];
                        }
                        sum[3] += data[pixel + 3] as f32;
                    }
                }
                for value in &sum[..3] {
                    data.push(to_srgb[(value / 4.0 * 4095.0) as usize]);
                }
                data.push((sum[3] / 4.0) as u8);
            }
        }
        (from, width, height) = (start, w, h);
        descriptor.mip_level_count += 1;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{asset::RenderAssetUsages, render::render_resource::Extent3d};

    #[test]
    fn mipmaps_shrink_to_one_pixel_and_keep_brightness() {
        // A 6x3 black and white checker: odd sizes happen too.
        let pixels = (0..18).flat_map(|i| if (i % 6 + i / 6) % 2 == 0 { [255u8; 4] } else { [0, 0, 0, 255] });
        let size = Extent3d { width: 6, height: 3, depth_or_array_layers: 1 };
        let mut image = Image::new(
            size,
            TextureDimension::D2,
            pixels.collect(),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        assert!(add_mipmaps(&mut image));
        assert_eq!(image.texture_descriptor.mip_level_count, 3); // 6x3, 3x1, 1x1
        let data = image.data.as_ref().unwrap();
        assert_eq!(data.len(), (18 + 3 + 1) * 4);
        // Half the light is 186 in sRGB, not 127.
        assert!((185..=187).contains(&data[18 * 4]), "{}", data[18 * 4]);
        assert_eq!(data[18 * 4 + 3], 255);
    }
}
