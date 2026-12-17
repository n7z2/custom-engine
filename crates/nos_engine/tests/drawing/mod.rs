//! Small pictures lit per pixel and drawn for real: rendered on the graphics
//! card, with no window, and read back. Such tests need a graphics card, as the
//! engine does.

use bevy::{
    asset::RenderAssetUsages,
    core_pipeline::tonemapping::Tonemapping,
    log::LogPlugin,
    prelude::*,
    render::{
        camera::RenderTarget,
        pipelined_rendering::PipelinedRenderingPlugin,
        render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages, WgpuLimits},
        settings::WgpuSettings,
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

pub const SIZE: UVec2 = UVec2::new(160, 120);

#[derive(Resource, Default)]
struct Taken(Option<Image>);

/// A view from the middle of nothing along -Z, on black.
pub struct Drawing {
    pub app: App,
    #[allow(dead_code)] // not every test file's
    pub camera: Entity,
    picture: Handle<Image>,
}

impl Drawing {
    pub fn new(environment: NosEnvironment) -> Self {
        Self::made(environment, None)
    }

    /// On a graphics card that allows no more than `limits`, however much this
    /// one does.
    #[allow(dead_code)] // not every test file's
    pub fn with_limits(environment: NosEnvironment, limits: WgpuLimits) -> Self {
        Self::made(environment, Some(limits))
    }

    fn made(environment: NosEnvironment, constrained_limits: Option<WgpuLimits>) -> Self {
        let render_creation = WgpuSettings { constrained_limits, ..default() }.into();
        let mut app = App::new();
        let plugins = default_plugins("test")
            .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, close_when_requested: false })
            .set(RenderPlugin { render_creation, synchronous_pipeline_compilation: true, ..default() })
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
        *app.world_mut().resource_mut::<NosEnvironment>() = environment;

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
        Self { app, camera, picture }
    }

    #[allow(dead_code)] // not every test file's
    pub fn solid(&mut self, size: Vec3, at: Vec3, material: NosMaterial) -> Entity {
        let world = self.app.world_mut();
        let mesh = world.resource_mut::<Assets<Mesh>>().add(Cuboid::from_size(size));
        let material = world.resource_mut::<Assets<NosMaterial>>().add(material);
        world.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::from_translation(at))).id()
    }

    pub fn look(&mut self, change: impl FnOnce(&mut PictureSettings)) {
        change(&mut self.app.world_mut().resource_mut::<NosEnvironment>().picture);
    }

    /// The picture once what changed is drawn.
    pub fn draw(&mut self) -> Image {
        for _ in 0..4 {
            self.app.update();
        }
        self.next_frame()
    }

    /// The very next frame, whatever isn't ready in it.
    pub fn next_frame(&mut self) -> Image {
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
}

/// The colour (linear) the picture has there, in shares of it from its top left.
#[allow(dead_code)] // not every test file's
pub fn color_at(image: &Image, x: f32, y: f32) -> Vec3 {
    let color = image.get_color_at((x * SIZE.x as f32) as u32, (y * SIZE.y as f32) as u32).unwrap().to_linear();
    Vec3::new(color.red, color.green, color.blue)
}
