//! Widgets in the world: drawn from a file over a camera's picture
//! ([`WidgetFile`]), and placed in the level on a flat panel ([`PlacedWidget`]).

use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    image::ImageSampler,
    prelude::*,
    render::{
        camera::RenderTarget,
        render_asset::RenderAssetUsages,
        render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
    },
};
use serde::{Deserialize, Serialize};

use super::{ShownWidget, WidgetLibrary};
use crate::{
    level::{LevelObject, ObjectKind},
    render::Ps2Material,
};

pub(super) fn build(app: &mut App) {
    app.add_systems(Update, reread_widgets)
        .add_systems(PostUpdate, build_panels.before(super::build::show_widgets));
}

/// A shown widget read from a file, over `camera`'s picture. It goes when the
/// camera goes, and is read again when the file is saved.
#[derive(Component, Clone, Debug)]
#[relationship(relationship_target = WidgetFiles)]
pub struct WidgetFile {
    #[relationship]
    pub camera: Entity,
    /// In `assets/`.
    pub path: String,
}

/// On a camera: the widgets from files over its picture.
#[derive(Component, Debug)]
#[relationship_target(relationship = WidgetFile, linked_spawn)]
pub struct WidgetFiles(Vec<Entity>);

/// Shows `path` over `camera`'s picture until the camera goes. Empty until the
/// file can be read.
pub fn show_widget_file(commands: &mut Commands, library: &mut WidgetLibrary, camera: Entity, path: &str) -> Entity {
    let widget = library.get(path).unwrap_or_default();
    commands
        .spawn((Name::new("Widget"), ShownWidget { widget, camera }, WidgetFile { camera, path: path.to_owned() }))
        .id()
}

/// Shows a widget's file again once it's saved, so it can be designed while
/// watching it in the level. Looks once a second, or when a widget is put in
/// the library by code.
fn reread_widgets(
    time: Res<Time<Real>>,
    mut wait: Local<f32>,
    mut library: ResMut<WidgetLibrary>,
    mut shown: Query<(&WidgetFile, &mut ShownWidget)>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 && !library.is_changed() {
        return;
    }
    *wait = 1.0;
    for (file, mut shown) in &mut shown {
        if let Some(widget) = library.get(&file.path) {
            if shown.widget != widget {
                shown.widget = widget;
            }
        }
    }
}

/// A widget placed in the level: a flat panel facing forward (+Z), standing on
/// the object's origin. A sign, a screen, a keypad on a wall.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlacedWidget {
    /// The widget file in `assets/`.
    pub path: String,
    /// Metres across and high.
    pub size: [f32; 2],
    /// Pixels from top to bottom; across follows from the size.
    pub lines: u32,
    /// Shows its full colour whatever the lighting, like a screen. Otherwise
    /// the room's lights light it, like a poster.
    pub glow: bool,
}

impl Default for PlacedWidget {
    fn default() -> Self {
        Self { path: String::new(), size: [0.8, 0.6], lines: 240, glow: true }
    }
}

impl PlacedWidget {
    /// The picture's size in pixels, the panel's shape.
    pub fn picture(&self) -> UVec2 {
        let [w, h] = self.size.map(|s| s.max(0.01));
        let lines = self.lines.clamp(16, 1024);
        UVec2::new(((lines as f32 * w / h).round() as u32).clamp(16, 2048), lines)
    }
}

/// On a placed widget's child camera: what it was built from.
#[derive(Component)]
pub struct WidgetPanel {
    pub image: Handle<Image>,
    settings: PlacedWidget,
}

/// The panel's mesh, a child of a placed widget.
#[derive(Component)]
pub struct WidgetFace;

fn build_panels(
    mut commands: Commands,
    objects: Query<(Entity, &LevelObject, Option<&Children>), Changed<LevelObject>>,
    panels: Query<&WidgetPanel>,
    faces: Query<(), With<WidgetFace>>,
    mut images: ResMut<Assets<Image>>,
    // Not there in an app without 3D drawing, where nothing is placed.
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<Ps2Material>>>,
    mut library: ResMut<WidgetLibrary>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
    for (entity, object, children) in &objects {
        let ObjectKind::Widget(settings) = &object.0 else { continue };
        let children: Vec<Entity> = children.into_iter().flatten().copied().collect();
        let old: Vec<Entity> = children.iter().copied().filter(|c| panels.contains(*c) || faces.contains(*c)).collect();
        if children.iter().any(|c| panels.get(*c).is_ok_and(|p| p.settings == *settings)) {
            continue;
        }
        for child in old {
            commands.entity(child).despawn();
        }
        let size = settings.picture();
        let mut image = Image::new_fill(
            Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
            TextureDimension::D2,
            &[0; 4],
            TextureFormat::Bgra8UnormSrgb,
            RenderAssetUsages::default(),
        );
        image.texture_descriptor.usage =
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
        image.sampler = ImageSampler::nearest();
        let image = images.add(image);
        let camera = commands
            .spawn((
                Name::new("Widget Camera"),
                WidgetPanel { image: image.clone(), settings: settings.clone() },
                Camera2d,
                Camera {
                    target: RenderTarget::Image(image.clone().into()),
                    clear_color: ClearColorConfig::Custom(Color::NONE),
                    // Before the cameras that film the level.
                    order: -2,
                    ..default()
                },
                Msaa::Off,
                Tonemapping::None,
                ChildOf(entity),
            ))
            .id();
        let [w, h] = settings.size.map(|s| s.max(0.01));
        let material = materials.add(Ps2Material {
            texture: Some(image),
            unlit: settings.glow,
            vertex_color_is_lighting: false,
            alpha_mode: AlphaMode::Blend,
            ..default()
        });
        commands.spawn((
            Name::new("Widget Face"),
            WidgetFace,
            Mesh3d(meshes.add(Rectangle::new(w, h))),
            MeshMaterial3d(material),
            Transform::from_xyz(0.0, h / 2.0, 0.0),
            ChildOf(entity),
        ));
        if !settings.path.is_empty() {
            show_widget_file(&mut commands, &mut library, camera, &settings.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        level::{spawn_object, LevelObjectData},
        testing::test_app_with,
        widget::{Widget, WidgetPlugin, WidgetRoot},
    };

    fn sign(app: &mut App, settings: PlacedWidget) -> Entity {
        let data = LevelObjectData::new("Sign", Transform::IDENTITY, ObjectKind::Widget(settings));
        spawn_object(app.world_mut(), &data)
    }

    fn part<C: Component>(app: &App, of: Entity) -> Option<Entity> {
        app.world().get::<Children>(of)?.iter().find(|c| app.world().get::<C>(*c).is_some())
    }

    fn shown(app: &mut App) -> Vec<(Entity, ShownWidget)> {
        let mut query = app.world_mut().query_filtered::<(Entity, &ShownWidget), With<WidgetFile>>();
        query.iter(app.world()).map(|(e, s)| (e, s.clone())).collect()
    }

    #[test]
    fn picture_follows_the_panels_shape() {
        let wide = PlacedWidget { size: [2.0, 1.0], lines: 100, ..default() };
        assert_eq!(wide.picture(), UVec2::new(200, 100));
        assert_eq!(PlacedWidget { size: [0.0, 0.0], lines: 0, ..default() }.picture(), UVec2::new(16, 16));
    }

    #[test]
    fn a_placed_widget_is_drawn_on_its_panel() {
        let mut app = test_app_with(60.0, WidgetPlugin);
        let notice = Widget::from_ron(r#"(root: (kind: Text((text: "NOTICE"))))"#).unwrap();
        app.world_mut().resource_mut::<WidgetLibrary>().insert("widgets/notice.widget.ron", notice.clone());
        let settings = PlacedWidget { path: "widgets/notice.widget.ron".into(), size: [1.0, 0.5], lines: 120, glow: true };
        let object = sign(&mut app, settings.clone());
        app.update();
        app.update();

        let camera = part::<WidgetPanel>(&app, object).expect("a camera draws the widget");
        let image = app.world().get::<WidgetPanel>(camera).unwrap().image.clone();
        assert_eq!(app.world().resource::<Assets<Image>>().get(&image).unwrap().size(), UVec2::new(240, 120));
        let face = part::<WidgetFace>(&app, object).expect("a panel to show it on");
        let material = app.world().get::<MeshMaterial3d<Ps2Material>>(face).unwrap().0.clone();
        let material = app.world().resource::<Assets<Ps2Material>>().get(&material).unwrap();
        assert_eq!(material.texture.as_ref(), Some(&image));
        assert!(material.unlit, "it glows");
        let [(widget, on)]: [_; 1] = shown(&mut app).try_into().expect("one widget shown");
        assert_eq!((on.camera, &on.widget), (camera, &notice));
        assert_eq!(app.world().get::<WidgetRoot>(widget).unwrap().height, 120);

        // Lit by the room instead: built again, the old one gone.
        let lit = PlacedWidget { glow: false, ..settings };
        app.world_mut().entity_mut(object).insert(LevelObject(ObjectKind::Widget(lit)));
        app.update();
        app.update();
        let face = part::<WidgetFace>(&app, object).unwrap();
        let material = app.world().get::<MeshMaterial3d<Ps2Material>>(face).unwrap().0.clone();
        assert!(!app.world().resource::<Assets<Ps2Material>>().get(&material).unwrap().unlit);
        assert_eq!(app.world().get::<Children>(object).unwrap().len(), 2, "one camera, one panel");
        assert!(app.world().get_entity(widget).is_err());
        assert_eq!(shown(&mut app).len(), 1);

        app.world_mut().entity_mut(object).despawn();
        app.update();
        assert!(shown(&mut app).is_empty(), "the widget goes with the object");
    }
}
