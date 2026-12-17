//! Changing how an object looks without touching its files: colour, texture,
//! tiling, glow. Also rebuilds shapes when their size is edited.

use bevy::{platform::collections::HashSet, prelude::*, render::primitives::Aabb};
use serde::{Deserialize, Serialize};

use crate::{
    bake::{BakeCountdown, StaticGeometry},
    level::{primitive_material, LevelObject, ObjectKind, Shape},
    render::NosMaterial,
};

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (rebuild_shapes, apply_looks).chain());
    }
}

/// Changes to the materials of an object and everything in it.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// Multiplied with the colours it has, sRGB. Alpha below 1 is see-through.
    pub tint: [f32; 4],
    /// Instead of its own texture: a path in `assets/`.
    pub texture: Option<String>,
    /// How often the texture repeats, times what it already does.
    pub tiling: [f32; 2],
    /// Texture moves by itself, in textures per second: water, static, conveyor.
    pub scroll: [f32; 2],
    /// Full brightness whatever the light.
    pub glow: bool,
    /// Times the brightness of what glows, a model's own glowing parts too, lit
    /// per pixel ([`NosMaterial::glow_brightness`]); not written at 1.
    #[serde(skip_serializing_if = "crate::level::is_one")]
    pub glow_brightness: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self { tint: [1.0; 4], texture: None, tiling: [1.0; 2], scroll: [0.0; 2], glow: false, glow_brightness: 1.0 }
    }
}

impl Look {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    fn apply(&self, material: &mut NosMaterial, server: &AssetServer) {
        let [r, g, b, a] = self.tint;
        let (own, tint) = (material.base_color.to_linear(), Color::srgba(r, g, b, a).to_linear());
        material.base_color =
            LinearRgba::new(own.red * tint.red, own.green * tint.green, own.blue * tint.blue, own.alpha * a).into();
        if a < 1.0 {
            material.alpha_mode = AlphaMode::Blend;
        }
        if let Some(texture) = &self.texture {
            material.texture = Some(server.load(texture.clone()));
        }
        material.tiling *= Vec2::from(self.tiling);
        material.scroll = self.scroll.into();
        material.unlit |= self.glow;
        material.glow_brightness *= self.glow_brightness;
    }
}

/// What a mesh looked like before its object got a [`Look`].
#[derive(Component)]
struct OwnMaterial(Handle<NosMaterial>);

/// The shape a primitive's mesh was made from.
#[derive(Component)]
pub(crate) struct MadeOf(pub Shape);

/// Follows edits of a primitive's kind.
#[allow(clippy::type_complexity)]
fn rebuild_shapes(
    mut commands: Commands,
    mut changed: Query<
        (Entity, Ref<LevelObject>, &mut MadeOf, Option<&mut Look>, Has<StaticGeometry>),
        Changed<LevelObject>,
    >,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<NosMaterial>>,
    mut bake: ResMut<BakeCountdown>,
) {
    for (entity, object, mut made_of, look, is_static) in &mut changed {
        let ObjectKind::Primitive { shape, .. } = &object.0 else { continue };
        if object.is_added() {
            continue;
        }
        if let Some(material) = primitive_material(&object.0, Some(&server), &mut images) {
            let material = MeshMaterial3d(materials.add(material));
            commands.entity(entity).remove::<OwnMaterial>().insert(material);
        }
        if let Some(mut look) = look {
            look.set_changed();
        }
        if made_of.0 != *shape {
            made_of.0 = shape.clone();
            // The box around it is worked out again when it's gone.
            commands.entity(entity).remove::<Aabb>().insert(Mesh3d(meshes.add(shape.mesh())));
            if is_static {
                // Not while still dragging the size.
                bake.0 = Some(20);
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn apply_looks(
    mut commands: Commands,
    changed: Query<Entity, Changed<Look>>,
    mut removed: RemovedComponents<Look>,
    new_meshes: Query<Entity, Added<MeshMaterial3d<NosMaterial>>>,
    looks: Query<&Look>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    meshes: Query<(&MeshMaterial3d<NosMaterial>, Option<&OwnMaterial>)>,
    mut materials: ResMut<Assets<NosMaterial>>,
    server: Res<AssetServer>,
) {
    let mut roots: HashSet<Entity> = changed.iter().chain(removed.read()).collect();
    roots.extend(new_meshes.iter().map(|e| parents.root_ancestor(e)).filter(|e| looks.contains(*e)));
    for root in roots {
        let look = looks.get(root).ok();
        for part in std::iter::once(root).chain(children.iter_descendants(root)) {
            let Ok((now, own)) = meshes.get(part) else { continue };
            let own = own.map_or(&now.0, |own| &own.0).clone();
            let Some(look) = look else {
                commands.entity(part).remove::<OwnMaterial>().insert(MeshMaterial3d(own));
                continue;
            };
            let Some(mut material) = materials.get(&own).cloned() else { continue };
            look.apply(&mut material, &server);
            commands.entity(part).insert((MeshMaterial3d(materials.add(material)), OwnMaterial(own)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        level::{apply_object, object_data},
        testing::{solid, test_app_with},
    };

    #[test]
    fn looks_change_and_come_off_again() {
        let mut app = test_app_with(60.0, LookPlugin);
        app.init_resource::<BakeCountdown>();
        let plain = solid(Shape::Cuboid { size: [1.0; 3] }, Transform::IDENTITY);
        let id = crate::level::spawn_object(app.world_mut(), &plain);
        let color = |app: &App| {
            let handle = &app.world().get::<MeshMaterial3d<NosMaterial>>(id).unwrap().0;
            app.world().resource::<Assets<NosMaterial>>().get(handle).unwrap().clone()
        };
        app.update();
        assert_eq!(color(&app).base_color.to_srgba().red, 1.0);

        let mut red = plain.clone();
        red.look = Look { tint: [0.5, 1.0, 1.0, 0.5], tiling: [2.0, 3.0], ..default() };
        // Twice: it must not be applied on top of itself.
        for tint in [0.2, 0.5] {
            red.look.tint[0] = tint;
            assert!(apply_object(app.world_mut(), id, &red));
            app.update();
            app.update();
        }
        let now = color(&app);
        assert!((now.base_color.to_srgba().red - 0.5).abs() < 0.01);
        assert_eq!((now.alpha_mode, now.tiling), (AlphaMode::Blend, Vec2::new(2.0, 3.0)));
        assert_eq!(object_data(app.world().entity(id)).unwrap(), red);

        // How bright it glows: on top of the object's own, written only when set.
        assert!(!ron::to_string(&red.look).unwrap().contains("glow_brightness"));
        assert!(!ron::to_string(&red.kind).unwrap().contains("glow_brightness"));
        red.look.glow_brightness = 4.0;
        if let ObjectKind::Primitive { glow, glow_brightness, .. } = &mut red.kind {
            (*glow, *glow_brightness) = (true, 2.0);
        }
        assert!(apply_object(app.world_mut(), id, &red));
        app.update();
        app.update();
        assert_eq!((color(&app).unlit, color(&app).glow_brightness), (true, 8.0));
        let written = ron::to_string(&red).unwrap();
        assert_eq!(ron::from_str::<crate::level::LevelObjectData>(&written).unwrap(), red);

        // A new size and colour, keeping the look.
        if let ObjectKind::Primitive { shape, color, .. } = &mut red.kind {
            *shape = Shape::Cuboid { size: [1.0, 4.0, 1.0] };
            *color = [0.0, 1.0, 0.0, 1.0];
        }
        let old = app.world().get::<Mesh3d>(id).unwrap().0.id();
        assert!(apply_object(app.world_mut(), id, &red));
        app.update();
        app.update();
        assert_ne!(app.world().get::<Mesh3d>(id).unwrap().0.id(), old);
        let now = color(&app);
        assert_eq!((now.base_color.to_srgba().red, now.tiling.y), (0.0, 3.0));

        assert!(apply_object(app.world_mut(), id, &plain));
        app.update();
        app.update();
        assert_eq!(color(&app).alpha_mode, AlphaMode::Opaque);
        assert_eq!(color(&app).base_color.to_srgba().red, 1.0);
    }
}
