//! Security cameras: a camera placed in the level whose picture shows live on
//! the TVs that are tuned to it (`ObjectKind::Tv { camera: Some(name) }`).
//!
//! Each Camera object gets a child `Lens` that renders the scene into a small
//! image. A lens only renders while some screen shows it. Game code can draw
//! widgets over its picture (`widgets.create_on_camera`).

use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    prelude::*,
    render::{
        camera::RenderTarget,
        render_asset::RenderAssetUsages,
        render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
        view::RenderLayers,
    },
};
use serde::{Deserialize, Serialize};

use crate::{
    level::{LevelObject, ObjectKind},
    render::{
        sky::SKY_LAYER,
        vhs::{Vhs, VhsLook},
        Ps2Environment, Ps2Material,
    },
};

pub struct CctvPlugin;

impl Plugin for CctvPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, (build_lenses, show_feeds).chain().before(TransformSystem::TransformPropagate));
    }
}

/// Settings of a placed camera. It looks along its forward direction (-Z).
/// Older level files may still name a widget file for its picture (`widget`);
/// that's skipped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SecurityCamera {
    /// Degrees, from top to bottom.
    pub fov: f32,
    /// Pixels across; the picture is 4:3.
    pub width: u32,
    /// Metres it can see.
    pub far: f32,
    /// How its picture looks: grainy, with a clock. `None` is a clean picture.
    pub vhs: Option<VhsLook>,
}

impl Default for SecurityCamera {
    fn default() -> Self {
        Self { fov: 70.0, width: 192, far: 80.0, vhs: Some(VhsLook::security()) }
    }
}

impl SecurityCamera {
    pub fn size(&self) -> UVec2 {
        let w = self.width.clamp(32, 1024);
        UVec2::new(w, (w * 3 / 4).max(24))
    }
}

/// The child of a Camera object that does the rendering.
#[derive(Component)]
pub struct Lens {
    pub image: Handle<Image>,
    settings: SecurityCamera,
}

/// On a TV screen: the name of the camera it shows.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct CameraFeed(pub String);

/// The lens a screen is showing now, if it found one.
#[derive(Component)]
struct Showing(Option<Entity>);

fn build_lenses(
    mut commands: Commands,
    cameras: Query<(Entity, &LevelObject, Option<&Children>), Changed<LevelObject>>,
    lenses: Query<&Lens>,
    env: Res<Ps2Environment>,
    mut images: ResMut<Assets<Image>>,
) {
    for (entity, object, children) in &cameras {
        let ObjectKind::Camera(settings) = &object.0 else { continue };
        let old: Vec<Entity> = children.into_iter().flatten().copied().filter(|c| lenses.contains(*c)).collect();
        if old.len() == 1 && lenses.get(old[0]).is_ok_and(|l| l.settings == *settings) {
            continue;
        }
        for lens in old {
            commands.entity(lens).despawn();
        }
        let size = settings.size();
        let mut image = Image::new_fill(
            Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
            TextureDimension::D2,
            &[0, 0, 0, 255],
            TextureFormat::Bgra8UnormSrgb,
            RenderAssetUsages::default(),
        );
        image.texture_descriptor.usage =
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
        let image = images.add(image);
        let lens = commands
            .spawn((
                Name::new("Lens"),
                Lens { image: image.clone(), settings: settings.clone() },
                Camera3d::default(),
                Camera {
                    target: RenderTarget::Image(image.into()),
                    clear_color: ClearColorConfig::Custom(env.fog_color),
                    // Before the game camera, so screens show this frame.
                    order: -1,
                    is_active: false,
                    ..default()
                },
                Projection::from(PerspectiveProjection {
                    fov: settings.fov.clamp(5.0, 170.0).to_radians(),
                    near: 0.05,
                    far: settings.far.max(1.0),
                    aspect_ratio: size.x as f32 / size.y as f32,
                }),
                Msaa::Off,
                Tonemapping::None,
                RenderLayers::from_layers(&[0, SKY_LAYER]),
            ))
            .id();
        if let Some(look) = &settings.vhs {
            commands.entity(lens).insert(Vhs(look.clone()));
        }
        commands.entity(entity).add_child(lens);
    }
}

/// Puts each camera's picture on the screens tuned to it, and only lets
/// cameras render that someone can see.
fn show_feeds(
    mut commands: Commands,
    mut screens: Query<(Entity, &CameraFeed, Option<&mut Showing>)>,
    objects: Query<(&Name, &LevelObject, &Children)>,
    mut lenses: Query<(Entity, &Lens, &mut Camera)>,
    mut materials: ResMut<Assets<Ps2Material>>,
) {
    let find = |name: &str| {
        objects
            .iter()
            .filter(|(n, object, _)| n.as_str() == name && matches!(object.0, ObjectKind::Camera(_)))
            .flat_map(|(_, _, children)| children.iter())
            .find(|child| lenses.contains(*child))
    };
    let mut watched = Vec::new();
    for (screen, feed, showing) in &mut screens {
        let lens = find(&feed.0);
        watched.extend(lens);
        if showing.as_ref().is_some_and(|s| s.0 == lens) {
            continue;
        }
        let image = lens.and_then(|l| lenses.get(l).ok()).map(|(_, l, _)| l.image.clone());
        let material = materials.add(Ps2Material {
            // No signal: a dark blue screen.
            base_color: if image.is_some() { Color::linear_rgb(1.3, 1.3, 1.3) } else { Color::srgb(0.02, 0.03, 0.12) },
            texture: image,
            unlit: true,
            ..default()
        });
        commands.entity(screen).insert((MeshMaterial3d(material), Showing(lens)));
        if let Some(mut showing) = showing {
            showing.0 = lens;
        }
    }
    for (entity, _, mut camera) in &mut lenses {
        let active = watched.contains(&entity);
        if camera.is_active != active {
            camera.is_active = active;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        level::{spawn_object, LevelObjectData},
        testing::test_app_with,
    };

    fn object(name: &str, kind: ObjectKind) -> LevelObjectData {
        LevelObjectData::new(name, Transform::IDENTITY, kind)
    }

    fn screen_of(app: &mut App) -> Option<Entity> {
        app.world_mut().query_filtered::<Entity, With<CameraFeed>>().iter(app.world()).next()
    }

    #[test]
    fn a_tv_shows_the_camera_it_is_tuned_to() {
        let mut app = test_app_with(60.0, CctvPlugin);
        let tv = ObjectKind::Tv { video: None, camera: Some("Hall Camera".into()) };
        spawn_object(app.world_mut(), &object("Monitor", tv));
        app.update();
        let screen = screen_of(&mut app).expect("the TV has a screen for the camera");
        let showing = |app: &App| app.world().get::<Showing>(screen).and_then(|s| s.0);
        assert_eq!(showing(&app), None, "no such camera yet: no signal");

        spawn_object(app.world_mut(), &object("Hall Camera", ObjectKind::Camera(SecurityCamera::default())));
        app.update();
        app.update();
        let lens = showing(&app).expect("it found the camera");
        assert!(app.world().get::<Camera>(lens).unwrap().is_active, "a watched camera renders");
        let image = &app.world().get::<Lens>(lens).unwrap().image;
        let material = app.world().get::<MeshMaterial3d<Ps2Material>>(screen).unwrap();
        let material = app.world().resource::<Assets<Ps2Material>>().get(&material.0).unwrap();
        assert_eq!(material.texture.as_ref(), Some(image));
    }

    #[test]
    fn nobody_watching_means_no_rendering() {
        let mut app = test_app_with(60.0, CctvPlugin);
        spawn_object(app.world_mut(), &object("Cam", ObjectKind::Camera(SecurityCamera::default())));
        app.update();
        app.update();
        let mut cameras = app.world_mut().query_filtered::<&Camera, With<Lens>>();
        let cameras: Vec<_> = cameras.iter(app.world()).collect();
        assert_eq!(cameras.len(), 1);
        assert!(!cameras[0].is_active);
    }

    #[test]
    fn older_level_files_with_a_camera_widget_still_load() {
        // Before part 5 of roadmap item 16 a camera could show a widget file; skipped now.
        let old: ObjectKind = ron::from_str(r#"Camera((fov: 50.0, widget: Some("widgets/cctv.widget.ron")))"#).unwrap();
        assert_eq!(old, ObjectKind::Camera(SecurityCamera { fov: 50.0, ..default() }));
        let saved = ron::to_string(&old).unwrap();
        assert!(!saved.contains("widget"), "{saved}");
    }

    #[test]
    fn picture_is_four_by_three() {
        assert_eq!(SecurityCamera { width: 160, ..default() }.size(), UVec2::new(160, 120));
        assert_eq!(SecurityCamera { width: 1, ..default() }.size(), UVec2::new(32, 24));
    }
}
