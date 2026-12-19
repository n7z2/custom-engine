//! Dynamic blob shadows: a soft dark disc ray-cast onto whatever is below
//! the character, aligned to the ground normal. This is what most PS2 games
//! used for characters (Jak, Ratchet, Sly...).
//!
//! Future options (see docs/ROADMAP.md): projected texture shadows (render
//! the character silhouette to a small texture and project it), or stencil
//! shadow volumes.

use std::collections::HashSet;

use bevy::{
    asset::RenderAssetUsages,
    picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::render::KeepStandardMaterial;

pub struct BlobShadowPlugin;

impl Plugin for BlobShadowPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<BlobShadow>()
            .add_systems(Startup, setup_blob_assets)
            .add_systems(Update, (spawn_blob_decals, update_blob_decals).chain());
    }
}

#[derive(Component, Clone, Debug, Reflect)]
pub struct BlobShadow {
    pub radius: f32,
    pub opacity: f32,
    /// The shadow fades out and disappears beyond this height.
    pub max_distance: f32,
}

impl Default for BlobShadow {
    fn default() -> Self {
        Self {
            radius: 0.6,
            opacity: 0.65,
            max_distance: 12.0,
        }
    }
}

/// Something the engine shows that isn't an object of the level (a shadow,
/// the sky, particles): can't be clicked, and nothing bumps into it.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Effect;

#[derive(Component, Clone, Copy, Debug)]
#[require(Effect)]
pub struct BlobShadowDecal {
    pub owner: Entity,
}

#[derive(Resource)]
struct BlobShadowAssets {
    mesh: Handle<Mesh>,
    texture: Handle<Image>,
}

fn setup_blob_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
) {
    let size = 64u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let dx = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let dy = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let a = (1.0 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            let a = a * a * (3.0 - 2.0 * a);
            data.extend_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    let image = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    commands.insert_resource(BlobShadowAssets {
        mesh: meshes.add(Circle::new(1.0)),
        texture: images.add(image),
    });
}

fn spawn_blob_decals(
    mut commands: Commands,
    assets: Res<BlobShadowAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    added: Query<(Entity, &BlobShadow), Added<BlobShadow>>,
) {
    for (owner, blob) in &added {
        let material = materials.add(StandardMaterial {
            base_color: Color::BLACK.with_alpha(blob.opacity),
            base_color_texture: Some(assets.texture.clone()),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        });
        commands.spawn((
            Name::new("Blob Shadow"),
            BlobShadowDecal { owner },
            KeepStandardMaterial,
            Mesh3d(assets.mesh.clone()),
            MeshMaterial3d(material),
            Transform::from_scale(Vec3::splat(blob.radius)),
            Visibility::Hidden,
        ));
    }
}

fn update_blob_decals(
    mut commands: Commands,
    mut ray_cast: MeshRayCast,
    owners: Query<(&GlobalTransform, &BlobShadow, Option<&InheritedVisibility>)>,
    mut decals: Query<(Entity, &BlobShadowDecal, &mut Transform, &mut Visibility)>,
    children: Query<&Children>,
    decal_marker: Query<(), With<BlobShadowDecal>>,
) {
    for (decal_entity, decal, mut transform, mut visibility) in &mut decals {
        let Ok((owner_transform, blob, shown)) = owners.get(decal.owner) else {
            // Owner despawned or BlobShadow removed.
            commands.entity(decal_entity).despawn();
            continue;
        };

        if shown.is_some_and(|shown| !shown.get()) {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }

        let mut excluded: HashSet<Entity> = children.iter_descendants(decal.owner).collect();
        excluded.insert(decal.owner);
        let filter = |e: Entity| !excluded.contains(&e) && !decal_marker.contains(e);
        let settings = MeshRayCastSettings::default().with_filter(&filter);

        let origin = owner_transform.translation() + Vec3::Y * 0.5;
        let hit = ray_cast
            .cast_ray(Ray3d::new(origin, Dir3::NEG_Y), &settings)
            .first()
            .map(|(_, h)| (h.point, h.normal, h.distance));

        match hit {
            Some((point, normal, distance)) if distance <= blob.max_distance => {
                let normal = normal.try_normalize().unwrap_or(Vec3::Y);
                let fade = 1.0 - distance / blob.max_distance;
                transform.translation = point + normal * 0.02;
                transform.rotation = Quat::from_rotation_arc(Vec3::Z, normal);
                transform.scale = Vec3::splat(blob.radius * (0.6 + 0.4 * fade));
                *visibility = Visibility::Inherited;
            }
            _ => *visibility = Visibility::Hidden,
        }
    }
}
