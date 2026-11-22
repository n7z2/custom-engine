//! A small test level built from primitives, so the engine shows something
//! before you've imported any assets.

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::{
    bake::StaticGeometry,
    player::PlayerController,
    render::{LightMobility, Ps2Material, Ps2PointLight},
    shadows::BlobShadow,
    video::{VideoScreen, VideoSource},
};

pub struct DemoPlugin;

impl Plugin for DemoPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (orbit, flicker));
    }
}

#[derive(Component, Clone, Debug)]
pub struct DemoOrbit {
    pub center: Vec3,
    pub radius: f32,
    pub speed: f32,
}

#[derive(Component, Clone, Debug)]
pub struct DemoFlicker {
    pub base_intensity: f32,
}

fn orbit(time: Res<Time>, mut q: Query<(&mut Transform, &DemoOrbit)>) {
    let t = time.elapsed_secs();
    for (mut transform, o) in &mut q {
        let a = t * o.speed;
        transform.translation = o.center + Vec3::new(a.cos() * o.radius, 0.0, a.sin() * o.radius);
    }
}

fn flicker(time: Res<Time>, mut q: Query<(&mut Ps2PointLight, &DemoFlicker)>) {
    let t = time.elapsed_secs();
    for (mut light, f) in &mut q {
        let n = (t * 13.0).sin() * 0.5 + (t * 7.3).sin() * 0.3 + (t * 23.0).sin() * 0.2;
        light.intensity = f.base_intensity * (0.85 + 0.15 * n);
    }
}

fn checker_image(size: u32, cells: u32, a: [u8; 3], b: [u8; 3]) -> Image {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    let cell = (size / cells).max(1);
    for y in 0..size {
        for x in 0..size {
            let c = if ((x / cell) + (y / cell)) % 2 == 0 { a } else { b };
            data.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Spawn a TV whose screen plays `source`. Returns the TV root.
pub fn spawn_tv(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<Ps2Material>,
    transform: Transform,
    source: VideoSource,
) -> Entity {
    let body = materials.add(Ps2Material {
        base_color: Color::srgb(0.15, 0.14, 0.13),
        ..default()
    });
    commands
        .spawn((Name::new("TV"), transform, Visibility::default()))
        .with_children(|tv| {
            tv.spawn((
                Name::new("TV Stand"),
                Mesh3d(meshes.add(Cuboid::new(2.2, 0.8, 0.8))),
                MeshMaterial3d(body.clone()),
                Transform::from_xyz(0.0, 0.4, 0.0),
            ));
            tv.spawn((
                Name::new("TV Body"),
                Mesh3d(meshes.add(Cuboid::new(1.8, 1.15, 0.6))),
                MeshMaterial3d(body),
                Transform::from_xyz(0.0, 1.4, 0.0),
            ));
            tv.spawn((
                Name::new("TV Screen"),
                Mesh3d(meshes.add(Rectangle::new(1.55, 0.95))),
                VideoScreen {
                    source,
                    brightness: 1.2,
                    ..default()
                },
                Transform::from_xyz(0.0, 1.4, 0.305),
            ));
        })
        .id()
}

pub fn spawn_demo_level(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<Ps2Material>,
    images: &mut Assets<Image>,
) {
    let checker = images.add(checker_image(256, 16, [150, 140, 120], [100, 94, 84]));
    let ground = materials.add(Ps2Material {
        texture: Some(checker),
        ..default()
    });
    let stone = materials.add(Ps2Material {
        base_color: Color::srgb(0.7, 0.68, 0.62),
        ..default()
    });
    let brick = materials.add(Ps2Material {
        base_color: Color::srgb(0.65, 0.4, 0.32),
        ..default()
    });

    // Ground: subdivided so vertex lighting and baked shadows have detail.
    commands.spawn((
        Name::new("Ground"),
        Mesh3d(meshes.add(Plane3d::default().mesh().size(40.0, 40.0).subdivisions(59))),
        MeshMaterial3d(ground),
        StaticGeometry,
    ));

    // A ring of pillars.
    let pillar = meshes.add(Cuboid::new(1.0, 4.0, 1.0));
    for i in 0..8 {
        let a = i as f32 / 8.0 * std::f32::consts::TAU;
        commands.spawn((
            Name::new(format!("Pillar {i}")),
            Mesh3d(pillar.clone()),
            MeshMaterial3d(stone.clone()),
            Transform::from_xyz(a.cos() * 9.0, 2.0, a.sin() * 9.0),
            StaticGeometry,
        ));
    }

    // An L-shaped wall to throw a long baked shadow.
    commands.spawn((
        Name::new("Wall A"),
        Mesh3d(meshes.add(Cuboid::new(8.0, 3.0, 0.6))),
        MeshMaterial3d(brick.clone()),
        Transform::from_xyz(-3.0, 1.5, -5.0),
        StaticGeometry,
    ));
    commands.spawn((
        Name::new("Wall B"),
        Mesh3d(meshes.add(Cuboid::new(0.6, 3.0, 5.0))),
        MeshMaterial3d(brick),
        Transform::from_xyz(0.7, 1.5, -2.8),
        StaticGeometry,
    ));

    // Lights.
    commands.spawn((
        Name::new("Torch (dynamic)"),
        Ps2PointLight {
            color: Color::srgb(1.0, 0.55, 0.2),
            intensity: 2.5,
            range: 9.0,
            mode: LightMobility::Dynamic,
        },
        DemoOrbit {
            center: Vec3::new(0.0, 1.2, 0.0),
            radius: 6.0,
            speed: 0.6,
        },
        DemoFlicker { base_intensity: 2.5 },
        Transform::from_xyz(6.0, 1.2, 0.0),
    ));
    commands.spawn((
        Name::new("Blue Lamp (baked)"),
        Ps2PointLight {
            color: Color::srgb(0.3, 0.5, 1.0),
            intensity: 2.0,
            range: 10.0,
            mode: LightMobility::Baked,
        },
        Transform::from_xyz(-6.0, 2.5, -2.0),
    ));

    // Player with a blob shadow.
    let body = materials.add(Ps2Material {
        base_color: Color::srgb(0.85, 0.75, 0.3),
        vertex_color_is_lighting: false,
        ..default()
    });
    commands
        .spawn((
            Name::new("Player"),
            PlayerController::default(),
            BlobShadow::default(),
            Transform::from_xyz(0.0, 0.0, 5.0),
        ))
        .with_children(|p| {
            p.spawn((
                Name::new("Player Mesh"),
                Mesh3d(meshes.add(Capsule3d::new(0.4, 1.0))),
                MeshMaterial3d(body),
                Transform::from_xyz(0.0, 0.9, 0.0),
            ));
        });

    // TV playing a test pattern (or a video file, with `video-ffmpeg`).
    spawn_tv(
        commands,
        meshes,
        materials,
        Transform::from_xyz(4.0, 0.0, -3.0).with_rotation(Quat::from_rotation_y(-0.5)),
        VideoSource::TestPattern,
    );
}
