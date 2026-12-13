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

use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};

use super::{ShownWidget, WidgetEvent, WidgetLibrary, WidgetPointer, WidgetSays, WidgetValue};
use crate::{
    actor::ActorEvents,
    character::{Character, CharacterMotion, Pawn},
    level::{LevelObject, ObjectKind},
    player::PlayerController,
    render::Ps2Material,
};

pub(super) fn build(app: &mut App) {
    app.add_systems(Update, (reread_widgets, tell_objects.after(super::WidgetSet::Controls)))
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
    pub settings: PlacedWidget,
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

/// Where a ray from `eye` along `forward` meets a placed widget's panel: how far,
/// and where in its picture (pixels from the top left). `None` if it misses, or
/// comes from behind.
pub(crate) fn aim_at_panel(eye: Vec3, forward: Vec3, panel: &GlobalTransform, settings: &PlacedWidget) -> Option<(f32, Vec2)> {
    // The panel's middle is half its height above the object's origin.
    let [w, h] = settings.size.map(|s| s.max(0.01));
    let to_panel = panel.affine().inverse();
    let middle = Vec3::Y * h / 2.0;
    let from = to_panel.transform_point3(eye) - middle;
    let along = to_panel.transform_vector3(forward);
    if along.z >= 0.0 || from.z <= 0.0 {
        return None;
    }
    let distance = -from.z / along.z;
    let at = from + along * distance;
    if at.x.abs() > w / 2.0 || at.y.abs() > h / 2.0 {
        return None;
    }
    let uv = Vec2::new(at.x / w + 0.5, 0.5 - at.y / h);
    Some((distance * forward.length(), uv * settings.picture().as_vec2()))
}

/// While playing: when the player looks at a placed widget within reach, the
/// widget pointer is there, and E clicks.
#[allow(clippy::type_complexity)]
pub(crate) fn aim_at_widgets(
    keys: Res<ButtonInput<KeyCode>>,
    solid: SpatialQuery,
    players: Query<(&Transform, &PlayerController, &Character, &Pawn, Option<&CharacterMotion>)>,
    placed: Query<(&LevelObject, &GlobalTransform, &Children)>,
    panels: Query<Entity, With<WidgetPanel>>,
    pointer: Option<ResMut<WidgetPointer>>,
    mut aimed: Local<Option<Entity>>,
) {
    let Some(mut pointer) = pointer else { return };
    // Looked away: let go, unless the mouse already took the pointer elsewhere.
    if let Some(was) = aimed.take() {
        if pointer.camera == Some(was) {
            *pointer = WidgetPointer { released: pointer.held, ..default() };
        }
    }
    let Some((player, controller, character, pawn, motion)) = players.iter().next() else { return };
    let body = motion.map(|m| m.body);
    let eye = player.translation + Vec3::Y * character.eye_height;
    let forward = Quat::from_euler(EulerRot::YXZ, pawn.yaw, pawn.pitch, 0.0) * Vec3::NEG_Z;
    let nearest = placed
        .iter()
        .filter_map(|(object, at, children)| {
            let ObjectKind::Widget(settings) = &object.0 else { return None };
            let camera = children.iter().find(|c| panels.contains(*c))?;
            let (distance, point) = aim_at_panel(eye, forward, at, settings)?;
            Some((distance, point, camera))
        })
        .filter(|(distance, ..)| *distance <= controller.reach)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((distance, point, camera)) = nearest else { return };
    // Something solid in front of it hides it; the wall it hangs on doesn't.
    let filter = SpatialQueryFilter::from_excluded_entities(body);
    let hidden = Dir3::new(forward).ok().and_then(|dir| solid.cast_ray(eye, dir, distance, true, &filter)).is_some_and(|hit| hit.distance < distance - 0.02);
    if hidden {
        return;
    }
    *aimed = Some(camera);
    *pointer = WidgetPointer {
        camera: Some(camera),
        position: Some(point),
        held: keys.pressed(KeyCode::KeyE),
        pressed: keys.just_pressed(KeyCode::KeyE),
        released: keys.just_released(KeyCode::KeyE),
        scroll: 0.0,
    };
}

/// The name an object's class gets in `on_event` when a control of its placed
/// widget is used: "Clicked Key1", "Checked Sound", "Unchecked Sound",
/// "Changed Volume", "Sent Name".
pub(crate) fn event_name(event: &WidgetEvent) -> String {
    let what = match &event.says {
        WidgetSays::Clicked => "Clicked",
        WidgetSays::Changed(WidgetValue::Checked(true)) => "Checked",
        WidgetSays::Changed(WidgetValue::Checked(false)) => "Unchecked",
        WidgetSays::Changed(_) => "Changed",
        WidgetSays::Sent(_) => "Sent",
    };
    format!("{what} {}", event.part)
}

/// Sends what a placed widget's controls do to the class on its object, Rust or
/// C++ alike, as an event from the object itself.
fn tell_objects(
    mut events: EventReader<WidgetEvent>,
    files: Query<&WidgetFile>,
    panels: Query<&ChildOf, With<WidgetPanel>>,
    actor_events: Option<ResMut<ActorEvents>>,
) {
    let Some(mut actor_events) = actor_events else {
        events.clear();
        return;
    };
    for event in events.read() {
        let object = files.get(event.widget).ok().and_then(|file| panels.get(file.camera).ok()).map(ChildOf::parent);
        if let Some(object) = object {
            actor_events.send(object, object, &event_name(event));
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
    use std::f32::consts::FRAC_PI_2;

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
    fn aiming_finds_the_point_on_the_panel() {
        let settings = PlacedWidget { size: [1.0, 0.5], lines: 100, ..default() };
        let panel = GlobalTransform::IDENTITY;
        let hit = aim_at_panel(Vec3::new(0.0, 0.25, 2.0), Vec3::NEG_Z, &panel, &settings);
        assert_eq!(hit, Some((2.0, Vec2::new(100.0, 50.0))), "the middle, 2 m away");
        let (_, corner) = aim_at_panel(Vec3::new(-0.4, 0.45, 1.0), Vec3::NEG_Z, &panel, &settings).unwrap();
        assert!(corner.distance(Vec2::new(20.0, 10.0)) < 0.01, "{corner}");
        assert_eq!(aim_at_panel(Vec3::new(0.0, 0.25, -2.0), Vec3::Z, &panel, &settings), None, "from behind");
        assert_eq!(aim_at_panel(Vec3::new(0.8, 0.25, 2.0), Vec3::NEG_Z, &panel, &settings), None, "beside it");
        // Turned and moved with its object.
        let turned = GlobalTransform::from(Transform::from_xyz(5.0, 0.0, 0.0).with_rotation(Quat::from_rotation_y(-FRAC_PI_2)));
        let (distance, middle) = aim_at_panel(Vec3::new(3.0, 0.25, 0.0), Vec3::X, &turned, &settings).unwrap();
        assert!((distance - 2.0).abs() < 1e-4 && middle.distance(Vec2::new(100.0, 50.0)) < 0.01);
    }

    #[test]
    fn looking_at_a_placed_widget_points_at_it_and_e_presses() {
        let mut app = test_app_with(60.0, WidgetPlugin);
        app.world_mut().resource_mut::<WidgetLibrary>().insert("w.widget.ron", Widget::default());
        spawn_object(app.world_mut(), &crate::testing::floor());
        spawn_object(app.world_mut(), &LevelObjectData::new("Player", Transform::IDENTITY, ObjectKind::Player));
        // 2 m wide and high, 1.5 m ahead, from the floor up: the eyes look at
        // its middle across, 1.6 m up.
        let settings = PlacedWidget { path: "w.widget.ron".into(), size: [2.0, 2.0], lines: 100, glow: true };
        let at = Transform::from_xyz(0.0, 0.0, -1.5);
        let object = spawn_object(app.world_mut(), &LevelObjectData::new("Sign", at, ObjectKind::Widget(settings)));
        app.update();
        app.update();
        let camera = part::<WidgetPanel>(&app, object).unwrap();
        let pointer = app.world().resource::<WidgetPointer>().clone();
        assert_eq!(pointer.camera, Some(camera));
        let point = pointer.position.unwrap();
        assert!((point.x - 50.0).abs() < 1.0 && (point.y - 20.0).abs() < 2.0, "{point}");
        assert!(!pointer.held);
        crate::testing::key(&mut app, KeyCode::KeyE, bevy::input::ButtonState::Pressed);
        app.update();
        assert!(app.world().resource::<WidgetPointer>().held, "E holds");

        // Too far away: the pointer isn't on it.
        let far = Transform::from_xyz(0.0, 0.0, -4.0);
        app.world_mut().entity_mut(object).insert(far);
        app.update();
        app.update();
        assert_ne!(app.world().resource::<WidgetPointer>().camera, Some(camera));
    }

    #[test]
    fn controls_of_a_placed_widget_tell_its_object() {
        let mut app = test_app_with(60.0, WidgetPlugin);
        app.world_mut().resource_mut::<WidgetLibrary>().insert("w.widget.ron", Widget::default());
        let object = sign(&mut app, PlacedWidget { path: "w.widget.ron".into(), ..default() });
        app.update();
        let [(widget, _)]: [_; 1] = shown(&mut app).try_into().expect("shown");
        let says = [
            (WidgetSays::Clicked, "Clicked Key1"),
            (WidgetSays::Changed(WidgetValue::Checked(false)), "Unchecked Key1"),
        ];
        for (says, name) in says {
            app.world_mut().send_event(WidgetEvent { widget, part: "Key1".into(), says, element: None });
            let mut arrived = false;
            for _ in 0..3 {
                app.update();
                arrived |= crate::actor::due_events(app.world()).contains(&(object, name.to_owned()));
            }
            assert!(arrived, "{name} reaches the object");
        }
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
