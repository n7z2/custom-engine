//! Changing how an object looks without touching its files: colour, texture,
//! tiling, glow, textures blended over its own, swaying in the wind. Also rebuilds shapes when their size is edited.

use std::collections::BTreeMap;

use bevy::{platform::collections::{HashMap, HashSet}, prelude::*, render::primitives::Aabb};
use serde::{Deserialize, Serialize};

use crate::{
    bake::{bake_vertex_lighting, BakeCountdown, LightBaked, StaticGeometry},
    copies::{CopyChoices, ModelCopies, ModelCopy},
    level::{primitive_material, LevelObject, ObjectKind, Shape},
    render::{
        convert_gltf_materials,
        texture_layers::{self, OwnMesh, SurfaceLayers, LAYERS, PAINTED_WEIGHTS},
        wind::{SurfaceSway, Sway, Sways},
        NosMaterial,
    },
};

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        // A model's parts get their look the frame their materials are made, and
        // a changed look has its layers the same frame: else they'd be gone for
        // a frame at each step of a drag.
        app.add_systems(
            Update,
            (rebuild_shapes, apply_looks)
                .chain()
                .after(convert_gltf_materials)
                .before(texture_layers::build_layers)
                .before(bake_vertex_lighting),
        );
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
    /// Textures blended over its own where they're painted in Blender.
    #[serde(skip_serializing_if = "TextureLayers::is_default")]
    pub layers: TextureLayers,
    /// How it sways in the level's wind ([`crate::render::wind`]); copies of one
    /// mesh can have their own ([`crate::copies::CopySettings::sway`]).
    #[serde(skip_serializing_if = "Sway::is_default")]
    pub sway: Sway,
}

/// Textures blended over an object's own where red, green and blue are painted
/// on it in Blender: in the mesh's vertex colours (a Colour Attribute), or in a
/// mask. Where nothing is painted its own texture shows. Unreal: the layers of
/// a landscape material.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextureLayers {
    #[serde(skip_serializing_if = "TextureLayer::is_default")]
    pub red: TextureLayer,
    #[serde(skip_serializing_if = "TextureLayer::is_default")]
    pub green: TextureLayer,
    #[serde(skip_serializing_if = "TextureLayer::is_default")]
    pub blue: TextureLayer,
    /// An image painted in red, green and blue, stretched once over the mesh's
    /// UV map; `None` reads the mesh's vertex colours.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mask: Option<String>,
}

/// One texture of [`TextureLayers`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextureLayer {
    /// A path in `assets/`; `None` for no layer.
    pub texture: Option<String>,
    /// How often it repeats, times the mesh's own coordinates.
    pub tiling: [f32; 2],
}

impl Default for TextureLayer {
    fn default() -> Self {
        Self { texture: None, tiling: [1.0; 2] }
    }
}

impl TextureLayer {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl TextureLayers {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The files it uses.
    pub(crate) fn files_mut(&mut self) -> impl Iterator<Item = &mut String> {
        [&mut self.red.texture, &mut self.green.texture, &mut self.blue.texture, &mut self.mask].into_iter().flatten()
    }

    /// As a material has them; `None` if none has a texture.
    fn surface(&self, server: &AssetServer) -> Option<SurfaceLayers> {
        let layers: [&TextureLayer; LAYERS] = [&self.red, &self.green, &self.blue];
        layers.iter().any(|layer| layer.texture.is_some()).then(|| SurfaceLayers {
            textures: layers.map(|layer| layer.texture.clone().map(|path| server.load(path))),
            tiling: layers.map(|layer| layer.tiling.into()),
            mask: self.mask.clone().map(|path| server.load(path)),
        })
    }
}

/// On an object whose [`TextureLayers`] can't be shown: why.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct TextureLayersProblem(pub String);

/// On an object that should sway as it's painted, with nothing painted on it: it
/// stays still. `None` is the object itself, a name the copies of that mesh.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct SwayProblem(pub Vec<Option<String>>);

impl SwayProblem {
    /// What's wrong with the object itself, or the copies of `mesh`.
    pub fn of(&self, mesh: Option<&str>) -> Option<&'static str> {
        self.0.iter().any(|of| of.as_deref() == mesh).then_some(NO_SWAY_PAINTED)
    }
}

impl Default for Look {
    fn default() -> Self {
        Self { tint: [1.0; 4], texture: None, tiling: [1.0; 2], scroll: [0.0; 2], glow: false, glow_brightness: 1.0, layers: default(), sway: default() }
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
            commands.entity(entity).remove::<(Aabb, OwnMesh)>().insert(Mesh3d(meshes.add(shape.mesh())));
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
    (choices, new_choices, mut gone_choices): (Query<(&CopyChoices, &ModelCopies)>, Query<Entity, Or<(Changed<CopyChoices>, Changed<ModelCopies>)>>, RemovedComponents<CopyChoices>),
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    parts: Query<(&MeshMaterial3d<NosMaterial>, Option<&OwnMaterial>, Option<&Mesh3d>, Option<&OwnMesh>, Has<LightBaked>, Option<&ModelCopy>, Has<Sways>)>,
    (problems, sway_problems): (Query<&TextureLayersProblem>, Query<&SwayProblem>),
    names: Query<&Name>,
    mut materials: ResMut<Assets<NosMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    server: Res<AssetServer>,
    mut copies_swayed: Local<HashMap<Entity, Vec<Option<Sway>>>>,
) {
    let mut roots: HashSet<Entity> = changed.iter().chain(removed.read()).collect();
    // How copies of each mesh sway, where that's set for them.
    let set_for_copies = |root: Entity| -> Vec<Option<Sway>> {
        let Ok((choices, found)) = choices.get(root) else { return Vec::new() };
        let set: Vec<Option<Sway>> = found.0.iter().map(|kind| choices.of(&kind.mesh).sway).collect();
        if set.iter().any(Option::is_some) { set } else { Vec::new() }
    };
    for root in new_choices.iter().chain(gone_choices.read()) {
        // Not for another setting of theirs.
        if copies_swayed.get(&root).map_or(&[] as &[_], Vec::as_slice) != set_for_copies(root) {
            roots.insert(root);
        }
    }
    let of_new = new_meshes.iter().map(|e| parents.root_ancestor(e));
    roots.extend(of_new.filter(|root| looks.contains(*root) || !set_for_copies(*root).is_empty()));
    let plain = Look::default();
    for root in roots {
        let look = looks.get(root).ok();
        let layers = look.and_then(|look| look.layers.surface(&server));
        let by_paint = layers.as_ref().is_some_and(|layers| layers.mask.is_none());
        let set_for_copies = set_for_copies(root);
        let (mut meshes_seen, mut layered) = (0, 0);
        // What should sway as painted, and whether any of it is.
        let mut painted_sway: BTreeMap<Option<usize>, bool> = BTreeMap::new();
        // Copies of a mesh keep one mesh and one material together.
        let mut of_copies: HashMap<_, (Handle<NosMaterial>, Handle<Mesh>, Option<Sway>)> = HashMap::default();
        for part in std::iter::once(root).chain(children.iter_descendants(root)) {
            let Ok((now, own, mesh, own_mesh, baked, copy, swayed)) = parts.get(part) else { continue };
            let is_copy = copy.is_some();
            let kind = copy.map(|copy| copy.kind);
            let set_for_it = kind.and_then(|kind| *set_for_copies.get(kind)?);
            let sway = set_for_it.or(look.map(|look| look.sway)).filter(Sway::is_on);
            let has_look = own.is_some();
            let own = own.map_or(&now.0, |own| &own.0).clone();
            if look.is_none() && sway.is_none() {
                if swayed {
                    commands.entity(part).remove::<Sways>();
                }
                if has_look {
                    commands.entity(part).remove::<OwnMaterial>().insert(MeshMaterial3d(own));
                }
                if !is_copy {
                    show_own_mesh(&mut commands, part, own_mesh, baked);
                }
                continue;
            }
            let look = look.unwrap_or(&plain);
            let key = mesh.filter(|_| is_copy).map(|mesh| (own.id(), mesh.0.id()));
            if let Some((material, mesh, sway)) = key.and_then(|key| of_copies.get(&key)) {
                commands.entity(part).insert((MeshMaterial3d(material.clone()), Mesh3d(mesh.clone()), OwnMaterial(own)));
                set_swaying(&mut commands, part, *sway, root, kind, swayed);
                continue;
            }
            let Some(mut material) = materials.get(&own).cloned() else { continue };
            look.apply(&mut material, &server);
            meshes_seen += 1;
            let mut shown = mesh.map(|mesh| mesh.0.clone());
            let sways_by_paint = sway.is_some_and(|sway| sway.painted);
            let mut is_painted = false;
            if let Some(mesh) = mesh.filter(|_| by_paint || sways_by_paint) {
                let painted = show_painted_mesh(&mut commands, &mut meshes, part, &mesh.0, own_mesh, baked);
                is_painted = painted.is_some();
                shown = painted.or(shown);
            }
            if sways_by_paint {
                *painted_sway.entry(set_for_it.and(kind)).or_default() |= is_painted;
            }
            // A part nothing is painted on stays still.
            let sway = sway.filter(|_| !sways_by_paint || is_painted);
            material.sway = sway.map(|sway| SurfaceSway::new(sway, is_copy));
            set_swaying(&mut commands, part, sway, root, kind, swayed);
            if layers.is_some() && (!by_paint || is_painted) {
                layered += 1;
                material.layers.clone_from(&layers);
            }
            // A copy's own mesh may have colours that would be taken for light.
            if !by_paint && !sways_by_paint && !is_copy {
                show_own_mesh(&mut commands, part, own_mesh, baked);
            }
            let material = materials.add(material);
            if let (Some(key), Some(shown)) = (key, shown) {
                of_copies.insert(key, (material.clone(), shown, sway));
            }
            commands.entity(part).insert((MeshMaterial3d(material), OwnMaterial(own)));
        }
        if layers.is_some() && meshes_seen > 0 && layered == 0 {
            if !problems.contains(root) {
                let name = names.get(root).map_or("An object", Name::as_str);
                warn!("{name}: its texture layers can't be shown: {NOTHING_PAINTED}");
            }
            commands.entity(root).insert(TextureLayersProblem(NOTHING_PAINTED.into()));
        } else if problems.contains(root) {
            commands.entity(root).remove::<TextureLayersProblem>();
        }
        let of_kind = |kind: usize| choices.get(root).ok().and_then(|(_, found)| Some(found.0.get(kind)?.mesh.clone()));
        let unpainted: Vec<Option<String>> =
            painted_sway.into_iter().filter(|(_, painted)| !painted).map(|(kind, _)| kind.and_then(of_kind)).collect();
        if unpainted.is_empty() {
            if sway_problems.contains(root) {
                commands.entity(root).remove::<SwayProblem>();
            }
        } else if sway_problems.get(root).map(|problem| &problem.0) != Ok(&unpainted) {
            let name = names.get(root).map_or("An object", Name::as_str);
            warn!("{name}: it doesn't sway as painted: {NO_SWAY_PAINTED}");
            commands.entity(root).insert(SwayProblem(unpainted));
        }
        copies_swayed.remove(&root);
        if !set_for_copies.is_empty() {
            copies_swayed.insert(root, set_for_copies);
        }
    }
    copies_swayed.retain(|root, _| choices.contains(*root));
}

/// Notes on a part that it sways, and as part of what; or that it no longer does.
fn set_swaying(commands: &mut Commands, part: Entity, sway: Option<Sway>, object: Entity, kind: Option<usize>, swayed: bool) {
    match sway {
        Some(sway) => drop(commands.entity(part).insert(Sways::new(sway, object, kind))),
        None if swayed => drop(commands.entity(part).remove::<Sways>()),
        None => {}
    }
}

const NOTHING_PAINTED: &str = "no colours are painted on it, or they weren't exported, so only its own texture shows. In Blender, \
    paint a Color Attribute on the mesh and export it again with Export All Vertex Colors on (it is unless it was turned off), \
    or choose a Mask here";

const NO_SWAY_PAINTED: &str = "no colours are painted on it, or they weren't exported, so it stays still. In Blender, paint a \
    Color Attribute on the mesh, black where it's held and white where it moves, and export it again with Export All Vertex \
    Colors on (it is unless it was turned off), or turn As painted off here";

/// Gives a part the colours painted on its mesh as texture layers' weights, on a
/// copy, and gives that; `None` if none are painted.
fn show_painted_mesh(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    part: Entity,
    shown: &Handle<Mesh>,
    own: Option<&OwnMesh>,
    baked: bool,
) -> Option<Handle<Mesh>> {
    let mesh = meshes.get(shown)?;
    if mesh.contains_attribute(PAINTED_WEIGHTS) {
        return Some(shown.clone());
    }
    let source = match own {
        Some(own) => meshes.get(&own.0),
        // Its vertex colours are light, and nothing was painted before.
        None if baked => None,
        None => Some(mesh),
    };
    let painted = meshes.add(source.and_then(|own| texture_layers::with_weights(mesh, own, baked))?);
    let mut part = commands.entity(part);
    part.insert(Mesh3d(painted.clone()));
    if own.is_none() {
        part.insert(OwnMesh(shown.clone()));
    }
    Some(painted)
}

/// Back to the mesh as it came, when its layers are gone. With light baked into
/// it, it stays: without layers the weights aren't read.
fn show_own_mesh(commands: &mut Commands, part: Entity, own: Option<&OwnMesh>, baked: bool) {
    if let Some(own) = own.filter(|_| !baked) {
        commands.entity(part).remove::<OwnMesh>().insert(Mesh3d(own.0.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        level::{apply_object, object_data},
        render::NosRenderSettings,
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

    fn grass_and_dirt() -> Look {
        let dirt = TextureLayer { texture: Some("dirt.png".into()), tiling: [4.0, 8.0] };
        Look { layers: TextureLayers { red: dirt, ..default() }, ..default() }
    }

    #[test]
    fn texture_layers_are_saved_only_when_set() {
        assert!(!ron::to_string(&Look { glow: true, ..default() }).unwrap().contains("layers"));
        let mut look = grass_and_dirt();
        let written = ron::to_string(&look).unwrap();
        assert!(written.contains("red") && !written.contains("green") && !written.contains("mask"), "{written}");
        assert_eq!(ron::from_str::<Look>(&written).unwrap(), look);
        assert!(!look.is_default());
        look.layers.mask = Some("paths.png".into());
        assert_eq!(look.layers.files_mut().map(|f| f.clone()).collect::<Vec<_>>(), ["dirt.png", "paths.png"], "renamed with the files");
        let mut object = solid(Shape::Cuboid { size: [1.0; 3] }, Transform::IDENTITY);
        object.look = look;
        assert!(object.asset_paths_mut().iter().any(|p| *p == "paths.png"));
    }

    /// The layers are there in the frame a look changes, whether its part has
    /// its material already or comes from a model just now.
    #[test]
    fn layers_are_there_the_frame_a_look_changes() {
        let mut app = test_app_with(60.0, |app: &mut App| {
            app.init_asset::<StandardMaterial>()
                .insert_resource(NosRenderSettings::default())
                .init_resource::<BakeCountdown>()
                .add_systems(Update, (texture_layers::build_layers, convert_gltf_materials))
                .add_plugins(LookPlugin);
        });
        let dirt = app.world().resource::<AssetServer>().load::<Image>("dirt.png");
        app.world_mut().resource_mut::<Assets<Image>>().insert(&dirt, Image::default());
        let mut painted = Mesh::from(Cuboid::from_length(1.0));
        painted.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32, 0.0, 0.0, 1.0]; 24]);
        let mesh = Mesh3d(app.world_mut().resource_mut::<Assets<Mesh>>().add(painted));
        let standard = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let root = app.world_mut().spawn(grass_and_dirt()).id();
        let part = app.world_mut().spawn((mesh, MeshMaterial3d(standard), ChildOf(root))).id();
        for tiling in [4.0, 5.0, 6.0] {
            app.world_mut().get_mut::<Look>(root).unwrap().layers.red.tiling[0] = tiling;
            app.update();
            let material = &app.world().get::<MeshMaterial3d<NosMaterial>>(part).expect("its material").0;
            let material = app.world().resource::<Assets<NosMaterial>>().get(material).unwrap();
            assert_eq!(material.layers.as_ref().unwrap().tiling[0].x, tiling);
            assert!(material.layer_textures.is_some(), "a frame without layers at {tiling}");
        }
    }

    /// A model's part with painted colours, whichever way round its light is
    /// baked and its layers are chosen.
    #[test]
    fn painted_colours_and_baked_light_are_kept_apart() {
        use bevy::render::mesh::VertexAttributeValues as Values;
        let mut app = test_app_with(60.0, LookPlugin);
        app.init_resource::<BakeCountdown>();
        let mut painted = Mesh::from(Cuboid::from_length(1.0));
        painted.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32, 0.0, 0.0, 1.0]; 24]);
        let handle = app.world_mut().resource_mut::<Assets<Mesh>>().add(painted);
        let material = app.world_mut().resource_mut::<Assets<NosMaterial>>().add(NosMaterial::default());
        let part = |app: &mut App, root: Entity| {
            app.world_mut().spawn((Mesh3d(handle.clone()), MeshMaterial3d(material.clone()), ChildOf(root))).id()
        };
        let shown = |app: &App, part: Entity| {
            let mesh = app.world().resource::<Assets<Mesh>>().get(&app.world().get::<Mesh3d>(part).unwrap().0).unwrap();
            let light = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
                Some(Values::Float32x4(colors)) => Some(colors[0][0]),
                _ => None,
            };
            let red = match mesh.attribute(PAINTED_WEIGHTS) {
                Some(Values::Unorm8x4(weights)) => Some(weights[0][0]),
                _ => None,
            };
            let material = &app.world().get::<MeshMaterial3d<NosMaterial>>(part).unwrap().0;
            let layers = app.world().resource::<Assets<NosMaterial>>().get(material).unwrap().layers.clone();
            (light, red, layers.is_some())
        };
        // As the baker does: a copy with light for colours.
        let bake = |app: &mut App, part: Entity| {
            let world = app.world_mut();
            let now = world.get::<Mesh3d>(part).unwrap().0.clone();
            let mut mesh = world.resource::<Assets<Mesh>>().get(&now).unwrap().clone();
            let own = texture_layers::painted_weights(&mesh).is_some();
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.25f32; 4]; 24]);
            let copy = world.resource_mut::<Assets<Mesh>>().add(mesh);
            world.entity_mut(part).insert((Mesh3d(copy), LightBaked));
            if own {
                world.entity_mut(part).insert(OwnMesh(now));
            }
        };

        let root = app.world_mut().spawn(grass_and_dirt()).id();
        let first = part(&mut app, root);
        app.update();
        assert_eq!(shown(&app, first), (None, Some(255), true), "not taken for light");
        app.world_mut().entity_mut(root).remove::<Look>();
        app.update();
        assert_eq!(shown(&app, first), (Some(1.0), None, false), "as it came");
        app.world_mut().entity_mut(root).insert(grass_and_dirt());
        app.update();
        bake(&mut app, first);
        app.update();
        assert_eq!(shown(&app, first), (Some(0.25), Some(255), true), "layers, then light");

        // Light first, the layers chosen after.
        let root = app.world_mut().spawn(Look { glow: true, ..default() }).id();
        let second = part(&mut app, root);
        app.update();
        assert_eq!(shown(&app, second), (Some(1.0), None, false), "without layers nothing changes");
        bake(&mut app, second);
        app.world_mut().entity_mut(root).insert(grass_and_dirt());
        app.update();
        assert_eq!(shown(&app, second), (Some(0.25), Some(255), true), "light, then layers");

        // Nothing painted on it: it says so, until there's a mask.
        let bare = app.world_mut().resource_mut::<Assets<Mesh>>().add(Cuboid::from_length(1.0));
        let root = app.world_mut().spawn((grass_and_dirt(), Mesh3d(bare), MeshMaterial3d(material.clone()))).id();
        app.update();
        assert_eq!(shown(&app, root), (None, None, false));
        assert!(app.world().get::<TextureLayersProblem>(root).unwrap().0.contains("Blender"));
        app.world_mut().get_mut::<Look>(root).unwrap().layers.mask = Some("paths.png".into());
        app.update();
        assert!(app.world().get::<TextureLayersProblem>(root).is_none() && shown(&app, root).2);
    }
}
