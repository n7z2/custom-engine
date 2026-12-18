//! Filtering of textures loaded from files: blocky up close, smooth far away.

use bevy::{
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    platform::collections::HashSet,
    prelude::*,
    render::render_resource::{TextureDimension, TextureFormat},
    tasks::{ComputeTaskPool, TaskPool},
};

use super::NosRenderSettings;

/// Runs once each time a texture is loaded: also again, when its file or its
/// model's changes while the editor runs. Ones made in code (videos, the screen)
/// are left alone. A level's textures arrive together: each is prepared on a
/// thread of the compute pool, side by side (Unreal builds mipmaps on many
/// threads too, as it imports).
pub(super) fn prepare_textures(
    mut events: EventReader<AssetEvent<Image>>,
    settings: Res<NosRenderSettings>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut prepared: Local<HashSet<AssetId<Image>>>,
    mut done: ResMut<PreparedTextures>,
) {
    done.0.clear();
    let mut pictures: Vec<(AssetId<Image>, Image)> = Vec::new();
    for event in events.read() {
        let id = match event {
            AssetEvent::Added { id } => {
                prepared.insert(*id);
                *id
            }
            // Comes with each load, the first time before `Added`.
            AssetEvent::LoadedWithDependencies { id } if prepared.contains(id) => *id,
            AssetEvent::Removed { id } => {
                prepared.remove(id);
                continue;
            }
            _ => continue,
        };
        if pictures.iter().any(|(taken, _)| *taken == id)
            || server.get_path(id).is_none()
            || images.get(id).is_none_or(is_prepared)
        {
            continue;
        }
        // Taken out while it's worked on, and put back after.
        let Some(image) = images.get_mut(id) else { continue };
        pictures.push((id, std::mem::take(image)));
    }
    let pool = ComputeTaskPool::get_or_init(TaskPool::default);
    pool.scope(|scope| {
        for (_, image) in &mut pictures {
            let settings = &settings;
            scope.spawn(async move { prepare(image, settings) });
        }
    });
    for (id, image) in pictures {
        if let Some(slot) = images.get_mut(id) {
            *slot = image;
            done.0.push(id);
        }
    }
}

/// The textures [`prepare_textures`] prepared this frame. Their `Modified`
/// events follow: what only reads their pixels can let those pass, as their
/// own pixels stay as they were (smaller copies are added after them).
#[derive(Resource, Default)]
pub(crate) struct PreparedTextures(pub Vec<AssetId<Image>>);

/// Smaller copies (Project Settings > Rendering > Mipmaps) and, with Sharp
/// Textures, sharp up close and smooth far away.
fn prepare(image: &mut Image, settings: &NosRenderSettings) {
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

/// [`prepare_textures`] has made its smaller copies: again, it would find none
/// to make and leave them unused. Two loads close together give two events for
/// the last one's picture.
fn is_prepared(image: &Image) -> bool {
    let smooth_far_away = |sampler: &ImageSamplerDescriptor| {
        matches!((&sampler.mag_filter, &sampler.min_filter), (ImageFilterMode::Nearest, ImageFilterMode::Linear))
    };
    image.texture_descriptor.mip_level_count > 1
        && matches!(&image.sampler, ImageSampler::Descriptor(sampler) if smooth_far_away(sampler))
}

/// Appends copies of half the size, down to 1x1. Colour textures (sRGB) are
/// averaged as light; data such as normal and roughness / metal maps
/// (linear) as the numbers they hold.
pub(super) fn add_mipmaps(image: &mut Image) -> bool {
    let descriptor = &mut image.texture_descriptor;
    let (mut width, mut height) = (descriptor.size.width as usize, descriptor.size.height as usize);
    let srgb = descriptor.format == TextureFormat::Rgba8UnormSrgb;
    let supported = (srgb || descriptor.format == TextureFormat::Rgba8Unorm)
        && descriptor.dimension == TextureDimension::D2
        && descriptor.size.depth_or_array_layers == 1
        && descriptor.mip_level_count == 1;
    let Some(data) = image.data.as_mut().filter(|data| supported && data.len() == width * height * 4)
    else {
        return false;
    };

    // Average light, not sRGB values, or fine patterns get darker far away.
    let gamma = if srgb { 2.2 } else { 1.0 };
    let to_linear: Vec<f32> = (0..256).map(|v| (v as f32 / 255.0).powf(gamma)).collect();
    let to_srgb: Vec<u8> = (0..=4095)
        .map(|v| ((v as f32 / 4095.0).powf(1.0 / gamma) * 255.0).round() as u8)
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

    #[test]
    fn maps_get_mipmaps_of_the_numbers_they_hold() {
        // A normal map's flat blue beside a tilted one: half way is half way.
        let pixels = [[128u8, 128, 255, 255], [255, 128, 128, 255]].repeat(2).concat();
        let size = Extent3d { width: 2, height: 2, depth_or_array_layers: 1 };
        let mut image =
            Image::new(size, TextureDimension::D2, pixels, TextureFormat::Rgba8Unorm, RenderAssetUsages::default());
        assert!(add_mipmaps(&mut image));
        let data = image.data.as_ref().unwrap();
        let small = &data[4 * 4..];
        assert!((191..=192).contains(&small[0]) && (191..=192).contains(&small[2]), "{small:?}");
        assert!((127..=128).contains(&small[1]), "{small:?}");
    }

    /// A level's textures arrive together: each prepared as it would be alone.
    #[test]
    fn textures_that_arrive_together_are_each_prepared() {
        use bevy::image::{CompressedImageFormats, ImageLoader};
        let folder = std::env::temp_dir().join(format!("nos_mipmaps_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let sizes = [(4, 4, 3), (16, 8, 5), (2, 32, 6), (1, 1, 1), (64, 64, 7)];
        let pictures: Vec<Image> = sizes
            .iter()
            .enumerate()
            .map(|(i, &(width, height, _))| {
                let pixels = (0..width * height).flat_map(|p| [(p * 37 + i as u32 * 11) as u8, (p * 13) as u8, 200, 255]).collect();
                let size = Extent3d { width, height, depth_or_array_layers: 1 };
                Image::new(size, TextureDimension::D2, pixels, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
            })
            .collect();
        for (i, picture) in pictures.iter().enumerate() {
            picture.clone().try_into_dynamic().unwrap().save(folder.join(format!("{i}.png"))).unwrap();
        }
        let mut app = App::new();
        let files = AssetPlugin { file_path: folder.to_string_lossy().into_owned(), watch_for_changes_override: Some(false), ..default() };
        app.add_plugins((MinimalPlugins, files))
            .init_asset::<Image>()
            .register_asset_loader(ImageLoader::new(CompressedImageFormats::NONE))
            .init_resource::<NosRenderSettings>()
            .init_resource::<PreparedTextures>()
            .add_systems(Update, prepare_textures);
        let server = app.world().resource::<AssetServer>().clone();
        let handles: Vec<Handle<Image>> = (0..sizes.len()).map(|i| server.load(format!("{i}.png"))).collect();
        let mut together = 0;
        for _ in 0..400 {
            app.update();
            together = together.max(app.world().resource::<PreparedTextures>().0.len());
            let images = app.world().resource::<Assets<Image>>();
            if handles.iter().all(|h| images.get(h).is_some_and(|i| matches!(i.sampler, ImageSampler::Descriptor(_)))) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        app.update();
        let images = app.world().resource::<Assets<Image>>();
        for ((handle, picture), &(_, _, levels)) in handles.iter().zip(pictures).zip(&sizes) {
            let mut alone = picture;
            add_mipmaps(&mut alone);
            let prepared = images.get(handle).unwrap();
            assert_eq!(prepared.texture_descriptor.mip_level_count, levels);
            assert_eq!(prepared.data, alone.data, "{handle:?} as prepared alone");
            assert!(matches!(&prepared.sampler, ImageSampler::Descriptor(s) if matches!(s.mag_filter, ImageFilterMode::Nearest)));
        }
        assert!(together >= 1, "said which were prepared");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_texture_loaded_again_is_prepared_again() {
        use bevy::image::{CompressedImageFormats, ImageLoader};
        let folder = std::env::temp_dir().join(format!("nos_mipmap_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        const SMALL: Extent3d = Extent3d { width: 4, height: 4, depth_or_array_layers: 1 };
        const FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;
        let write = |red: u8| {
            let image = Image::new_fill(SMALL, TextureDimension::D2, &[red, 0, 0, 255], FORMAT, RenderAssetUsages::default());
            image.try_into_dynamic().unwrap().save(folder.join("grass.png")).unwrap();
        };
        write(50);
        let mut app = App::new();
        let files = AssetPlugin { file_path: folder.to_string_lossy().into_owned(), watch_for_changes_override: Some(false), ..default() };
        app.add_plugins((MinimalPlugins, files))
            .init_asset::<Image>()
            .register_asset_loader(ImageLoader::new(CompressedImageFormats::NONE))
            .init_resource::<NosRenderSettings>()
            .init_resource::<PreparedTextures>()
            .add_systems(Update, prepare_textures);
        let server = app.world().resource::<AssetServer>().clone();
        let texture = server.load::<Image>("grass.png");
        // How many sizes it has, and if its pixels are sharp up close and smooth
        // far away.
        let mut shown_once = |red: u8| {
            for _ in 0..400 {
                app.update();
                let image = app.world().resource::<Assets<Image>>().get(&texture);
                if image.is_some_and(|i| i.data.as_ref().unwrap()[0] == red) {
                    // What follows the load comes a little later.
                    (0..5).for_each(|_| app.update());
                    let image = app.world().resource::<Assets<Image>>().get(&texture).unwrap();
                    let ImageSampler::Descriptor(sampler) = &image.sampler else { panic!("not prepared") };
                    let nearest = [sampler.mag_filter, sampler.min_filter].map(|f| matches!(f, ImageFilterMode::Nearest));
                    return (image.texture_descriptor.mip_level_count, nearest);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            panic!("not loaded");
        };
        assert_eq!(shown_once(50), (3, [true, false]));
        write(200);
        server.reload("grass.png");
        assert_eq!(shown_once(200), (3, [true, false]), "loaded again");

        // Loaded twice within two frames, both events come at once; and for one
        // that's prepared already they change nothing.
        let fresh = || Image::new_fill(SMALL, TextureDimension::D2, &[90, 0, 0, 255], FORMAT, RenderAssetUsages::default());
        for (image, why) in [(Some(fresh()), "both at once"), (None, "prepared already")] {
            if let Some(image) = image {
                app.world_mut().resource_mut::<Assets<Image>>().insert(&texture, image);
            }
            let id = texture.id();
            app.world_mut().send_event(AssetEvent::Added { id });
            app.world_mut().send_event(AssetEvent::LoadedWithDependencies { id });
            app.update();
            let image = app.world().resource::<Assets<Image>>().get(&texture).unwrap();
            let ImageSampler::Descriptor(sampler) = &image.sampler else { panic!("not prepared") };
            assert_eq!(image.texture_descriptor.mip_level_count, 3, "{why}");
            assert!(matches!(sampler.min_filter, ImageFilterMode::Linear), "{why}");
        }
        let _ = std::fs::remove_dir_all(folder);
    }
}
