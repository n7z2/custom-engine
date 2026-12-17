//! Volumetric fog drawn for real: small pictures rendered on the graphics card,
//! with no window, and read back. The other tests check that fog is asked for
//! and its numbers; only these that it's seen. They need a graphics card, as the
//! engine does.

use bevy::{
    asset::RenderAssetUsages,
    core_pipeline::tonemapping::Tonemapping,
    log::LogPlugin,
    prelude::*,
    render::{
        camera::{RenderTarget, Viewport},
        pipelined_rendering::PipelinedRenderingPlugin,
        render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
        view::screenshot::{Screenshot, ScreenshotCaptured},
        RenderPlugin,
    },
    window::ExitCondition,
    winit::WinitPlugin,
};
use nos_engine::{
    prelude::*,
    project::ProjectSettings,
    render::{lighting::LightingMethodOverride, NosRenderPlugin},
    settings::UserSettings,
};

const SIZE: UVec2 = UVec2::new(160, 120);

#[derive(Resource, Default)]
struct Taken(Option<Image>);

/// A dark place: a spot lamp 2 m up and 5 m away shines down past the view. A
/// wall stands behind it to the right, nothing to the left.
struct Scene {
    app: App,
    picture: Handle<Image>,
    lamp: Entity,
    camera: Entity,
}

impl Scene {
    fn new() -> Self {
        let mut app = App::new();
        let plugins = default_plugins("test")
            .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, close_when_requested: false })
            .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
            .disable::<PipelinedRenderingPlugin>()
            .disable::<LogPlugin>()
            .disable::<WinitPlugin>();
        app.add_plugins(plugins)
            .insert_state(EngineMode::Editing)
            .insert_resource(LightingMethodOverride(Some(LightingMethod::PerPixel)))
            .insert_resource(ProjectSettings::default())
            .insert_resource(UserSettings::for_editor(&ProjectSettings::default()))
            .init_resource::<Taken>()
            .add_plugins(NosRenderPlugin);
        while app.plugins_state() == bevy::app::PluginsState::Adding {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        app.finish();
        app.cleanup();
        *app.world_mut().resource_mut::<NosEnvironment>() = NosEnvironment {
            ambient_intensity: 0.0,
            sun_intensity: 0.0,
            fog_enabled: false,
            color_levels: 0.0,
            picture: PictureSettings { volumetric_fog: Some(0.3), bloom: Some(0.0), ambient_occlusion: Some(0.0), ..default() },
            ..default()
        };

        let size = Extent3d { width: SIZE.x, height: SIZE.y, depth_or_array_layers: 1 };
        let mut image =
            Image::new_fill(size, TextureDimension::D2, &[0, 0, 0, 255], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
        image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
        let world = app.world_mut();
        let picture = world.resource_mut::<Assets<Image>>().add(image);
        let camera = world.spawn((
            Camera3d::default(),
            Camera { target: RenderTarget::Image(picture.clone().into()), clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() },
            Projection::from(PerspectiveProjection { fov: 60f32.to_radians(), near: 0.05, far: 100.0, ..default() }),
            Msaa::Off,
            Tonemapping::None,
        )).id();
        let down = Transform::from_xyz(0.0, 2.0, -5.0).looking_to(Vec3::NEG_Y, Vec3::X);
        let lamp = world.spawn((NosSpotLight { color: Color::WHITE, intensity: 40.0, range: 8.0, angle: 20.0, ..default() }, down)).id();
        let mut scene = Self { app, picture, lamp, camera };
        // Dark, so that only fog is seen on it.
        scene.solid(Vec3::new(4.0, 10.0, 0.1), Vec3::new(2.0, 0.0, -9.0));
        scene
    }

    fn solid(&mut self, size: Vec3, at: Vec3) -> Entity {
        let world = self.app.world_mut();
        let mesh = world.resource_mut::<Assets<Mesh>>().add(Cuboid::from_size(size));
        let black = NosMaterial { base_color: Color::BLACK, ..default() };
        let material = world.resource_mut::<Assets<NosMaterial>>().add(black);
        world.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::from_translation(at))).id()
    }

    fn look(&mut self, change: impl FnOnce(&mut PictureSettings)) {
        change(&mut self.app.world_mut().resource_mut::<NosEnvironment>().picture);
    }

    fn lamp(&mut self) -> Mut<'_, NosSpotLight> {
        self.app.world_mut().get_mut::<NosSpotLight>(self.lamp).unwrap()
    }

    /// The picture once what changed is drawn.
    fn draw(&mut self) -> Image {
        for _ in 0..4 {
            self.app.update();
        }
        self.app.world_mut().resource_mut::<Taken>().0 = None;
        self.app.world_mut().spawn(Screenshot::image(self.picture.clone())).observe(
            |shot: Trigger<ScreenshotCaptured>, mut taken: ResMut<Taken>| taken.0 = Some(shot.event().0.clone()),
        );
        for _ in 0..200 {
            self.app.update();
            if let Some(image) = self.app.world_mut().resource_mut::<Taken>().0.take() {
                return image;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("no picture came back");
    }

    /// How bright (0 to 1, linear) the picture is there, in shares of it from its
    /// top left.
    fn bright(image: &Image, x: f32, y: f32) -> f32 {
        let color = image.get_color_at((x * SIZE.x as f32) as u32, (y * SIZE.y as f32) as u32).unwrap().to_linear();
        assert!(color.red.is_finite());
        color.green
    }
}

/// In the lamp's cone just above the view's middle, with nothing behind it and
/// with the wall; the same height beside it.
const OPEN: (f32, f32) = (0.47, 0.35);
const WALL: (f32, f32) = (0.53, 0.35);
const BESIDE: (f32, f32) = (0.9, 0.35);

fn at(image: &Image, (x, y): (f32, f32)) -> f32 {
    Scene::bright(image, x, y)
}

#[test]
fn a_lamps_cone_shows_in_fog_and_whats_in_its_way_cuts_it() {
    let mut scene = Scene::new();
    let fog = scene.draw();
    let (open, wall, beside) = (at(&fog, OPEN), at(&fog, WALL), at(&fog, BESIDE));
    assert!(open > 0.02 && wall > 0.02, "over the background {open} and the wall {wall}");
    assert!(beside < open * 0.2, "a cone, not everywhere: {beside} beside {open}");
    assert!((open - wall).abs() < open * 0.35, "as much over either: {open}, {wall}");

    // How much the light shows, and which way it goes on: seen from the side.
    scene.lamp().fog_glow = 0.0;
    assert!(at(&scene.draw(), OPEN) < 0.002, "a light that doesn't show");
    scene.lamp().fog_glow = 2.0;
    let doubled = at(&scene.draw(), OPEN);
    assert!(doubled > open * 1.6, "{doubled} from {open}");
    scene.lamp().fog_glow = 1.0;
    scene.look(|p| p.fog_brightness = Some(0.0));
    assert!(at(&scene.draw(), OPEN) < 0.002, "black smoke");
    scene.look(|p| p.fog_brightness = None);

    // Something under the lamp: dark under it, lit above. Its shadows off, the
    // light goes through.
    let plate = scene.solid(Vec3::new(3.0, 0.05, 3.0), Vec3::new(0.0, 1.2, -5.0));
    let cut = scene.draw();
    assert!(at(&cut, OPEN) < open * 0.2, "in its shadow: {} of {open}", at(&cut, OPEN));
    scene.lamp().shadows = false;
    let through = at(&scene.draw(), OPEN);
    assert!(through > open * 0.6, "no shadows: {through} of {open}");
    scene.lamp().shadows = true;
    scene.app.world_mut().despawn(plate);

    // Something nearer than the fog's light hides it.
    let near = scene.solid(Vec3::new(1.0, 1.0, 0.05), Vec3::new(0.0, 0.3, -1.0));
    let hidden = at(&scene.draw(), OPEN);
    assert!(hidden < open * 0.2, "only the fog in front of it: {hidden} of {open}");
    scene.app.world_mut().despawn(near);

    // None of it left without any, and with the player's choice.
    scene.look(|p| p.volumetric_fog = None);
    assert!(at(&scene.draw(), OPEN) < 0.002);
    scene.look(|p| p.volumetric_fog = Some(0.3));
    assert!(at(&scene.draw(), OPEN) > 0.02, "back");
    let mut settings = UserSettings::for_editor(&ProjectSettings::default());
    settings.choose(|s| s.volumetric_fog_quality = EffectQuality::Off);
    settings.apply();
    scene.app.insert_resource(settings);
    let off = scene.draw();
    assert!(at(&off, OPEN) < 0.002 && at(&off, WALL) < 0.002, "nor with quality Off");
}

#[test]
fn every_quality_shows_about_the_same_fog_and_glass_is_in_it_too() {
    let mut scene = Scene::new();
    let mut seen = Vec::new();
    for quality in [EffectQuality::Low, EffectQuality::Medium, EffectQuality::High] {
        let mut settings = UserSettings::for_editor(&ProjectSettings::default());
        settings.choose(|s| s.volumetric_fog_quality = quality);
        settings.apply();
        scene.app.insert_resource(settings);
        seen.push(at(&scene.draw(), OPEN));
    }
    for value in &seen {
        assert!((value - seen[2]).abs() < seen[2] * 0.2, "Low, Medium, High: {seen:?}");
    }

    // Glass behind the fog's light: the light is seen over it, once.
    let glass = scene.solid(Vec3::new(3.0, 3.0, 0.05), Vec3::new(0.0, 0.5, -8.0));
    let material = scene.app.world().get::<MeshMaterial3d<NosMaterial>>(glass).unwrap().0.clone();
    let mut materials = scene.app.world_mut().resource_mut::<Assets<NosMaterial>>();
    let see_through = materials.get_mut(&material).unwrap();
    (see_through.base_color, see_through.alpha_mode) = (Color::BLACK.with_alpha(0.5), AlphaMode::Blend);
    let value = at(&scene.draw(), OPEN);
    assert!((value - seen[2]).abs() < seen[2] * 0.25, "{value} over glass, {} without", seen[2]);
}

#[test]
fn the_sun_makes_a_shaft_through_a_gap() {
    let mut scene = Scene::new();
    scene.lamp().intensity = 0.0;
    // Overhead, with a roof but for a gap 0.8 m wide down the middle, from 2 m
    // in front of the view on.
    scene.solid(Vec3::new(1.0, 0.1, 7.0), Vec3::new(0.0, 3.0, 1.5));
    for side in [-1.0, 1.0] {
        scene.solid(Vec3::new(10.0, 0.1, 20.0), Vec3::new(side * 5.4, 3.0, -5.0));
    }
    let sun = |scene: &mut Scene, change: fn(&mut NosEnvironment)| {
        change(&mut scene.app.world_mut().resource_mut::<NosEnvironment>());
        let image = scene.draw();
        (at(&image, OPEN), at(&image, BESIDE))
    };
    let (shaft, beside) = sun(&mut scene, |env| (env.sun_direction, env.sun_intensity) = (Vec3::NEG_Y, 3.0));
    assert!(shaft > 0.02 && beside < shaft * 0.2, "{shaft} in the shaft, {beside} beside it");
    let (stronger, _) = sun(&mut scene, |env| env.sun_fog_glow = 2.0);
    assert!(stronger > shaft * 1.6, "{stronger} from {shaft}");
    let (_, beside) = sun(&mut scene, |env| (env.sun_fog_glow, env.sun_shadows) = (1.0, false));
    assert!(beside > shaft * 0.6, "shadows off, it shines through the roof: {beside}");
    let (shaft, beside) = sun(&mut scene, |env| env.sun_fog_glow = 0.0);
    assert!(shaft < 0.002 && beside < 0.002, "a sun that doesn't show");
}

#[test]
fn switched_while_it_runs_and_in_a_part_of_the_screen() {
    let mut scene = Scene::new();
    let whole = at(&scene.draw(), OPEN);
    assert!(whole > 0.02);

    // Per vertex, a view mode without fog, Show > Fog off, and back each time.
    let method = |method| move |world: &mut World| world.insert_resource(LightingMethodOverride(Some(method)));
    let mode = |mode: DrawMode| move |world: &mut World| world.insert_resource(mode);
    let fog = |fog| move |world: &mut World| world.insert_resource(ShowFlags { fog, ..default() });
    let switches: [(&str, Box<dyn Fn(&mut World)>, Box<dyn Fn(&mut World)>); 3] = [
        ("per vertex", Box::new(method(LightingMethod::PerVertex)), Box::new(method(LightingMethod::PerPixel))),
        ("Unlit", Box::new(mode(DrawMode::Unlit)), Box::new(mode(DrawMode::Lit))),
        ("Show > Fog", Box::new(fog(false)), Box::new(fog(true))),
    ];
    for (name, away, back) in switches {
        away(scene.app.world_mut());
        let image = scene.draw();
        assert!(at(&image, OPEN) < 0.002 && at(&image, WALL) < 0.002, "{name}");
        back(scene.app.world_mut());
        let again = at(&scene.draw(), OPEN);
        assert!((again - whole).abs() < whole * 0.05, "back from {name}: {again}, {whole} before");
    }

    // The right half of the picture, as one of the editor's four views.
    let half = Viewport { physical_position: UVec2::new(SIZE.x / 2, 0), physical_size: UVec2::new(SIZE.x / 2, SIZE.y), ..default() };
    let camera = scene.camera;
    scene.app.world_mut().get_mut::<Camera>(camera).unwrap().viewport = Some(half);
    let image = scene.draw();
    // As high and as wide as before, cut off at both sides: the middle is a
    // quarter from the right.
    let (open, wall) = ((0.75 + (OPEN.0 - 0.5), OPEN.1), (0.75 + (WALL.0 - 0.5), WALL.1));
    for (name, place) in [("open", open), ("wall", wall)] {
        let value = at(&image, place);
        assert!((value - whole).abs() < whole * 0.35, "{name} in half the screen: {value}, {whole} in all of it");
    }
    let beside = (0.25, OPEN.1);
    scene.look(|p| p.volumetric_fog = None);
    assert_eq!(at(&image, beside), at(&scene.draw(), beside), "the other half is left alone");
}

/// A tube light is a row of lights with one shadow map; a bulb has its own.
#[test]
fn tubes_and_bulbs_glow_and_are_cut_too() {
    for length in [0.0, 1.6] {
        let mut scene = Scene::new();
        scene.lamp().intensity = 0.0;
        let world = scene.app.world_mut();
        let light = NosPointLight { color: Color::WHITE, intensity: 0.5, range: 8.0, length, ..default() };
        let bulb = world.spawn((light, Transform::from_xyz(0.0, 2.0, -5.0))).id();
        let open = at(&scene.draw(), OPEN);
        assert!(open > 0.02, "length {length}: {open}");
        scene.solid(Vec3::new(3.0, 0.05, 3.0), Vec3::new(0.0, 1.2, -5.0));
        let cut = at(&scene.draw(), OPEN);
        assert!(cut < open * 0.35, "length {length}: {cut} of {open} under a plate");
        let mut light = scene.app.world_mut().get_mut::<NosPointLight>(bulb).unwrap();
        (light.shadows, light.fog_glow) = (false, 3.0);
        let through = at(&scene.draw(), OPEN);
        assert!(through > open * 1.8, "length {length}: {through} from {open}, shining three times as much through it");
    }
}
