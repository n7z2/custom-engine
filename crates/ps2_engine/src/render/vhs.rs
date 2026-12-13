//! The VHS look: put [`Vhs`] on a camera and its picture looks taped. Smeared
//! colour, wobbling lines, a band of bad tracking, snow, scanlines, and on top
//! "REC", a label, the date, a running clock and a battery.
//!
//! Security cameras get it from their settings; game code can put it on the
//! player's view with `screen.set_vhs`.

use bevy::{
    asset::embedded_asset,
    core_pipeline::{
        core_3d::graph::{Core3d, Node3d},
        fullscreen_vertex_shader::fullscreen_shader_vertex_state,
    },
    ecs::query::QueryItem,
    prelude::*,
    render::{
        extract_component::{
            ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
            UniformComponentPlugin,
        },
        render_graph::{
            NodeRunError, RenderGraphApp, RenderGraphContext, RenderLabel, ViewNode, ViewNodeRunner,
        },
        render_resource::{
            binding_types::{sampler, texture_2d, uniform_buffer},
            *,
        },
        camera::RenderTarget,
        renderer::{RenderContext, RenderDevice},
        view::ViewTarget,
        RenderApp,
    },
    text::FontSmoothing,
};
use serde::{Deserialize, Serialize};

const SHADER_PATH: &str = "embedded://ps2_engine/render/vhs.wgsl";

pub struct VhsPlugin;

impl Plugin for VhsPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "vhs.wgsl");
        app.add_plugins((ExtractComponentPlugin::<Vhs>::default(), UniformComponentPlugin::<VhsUniform>::default()))
            .add_systems(PostUpdate, (run_clocks, update_overlays).chain());
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .add_render_graph_node::<ViewNodeRunner<VhsNode>>(Core3d, VhsLabel)
            .add_render_graph_edges(Core3d, (Node3d::Tonemapping, VhsLabel, Node3d::EndMainPassPostProcessing));
    }

    fn finish(&self, app: &mut App) {
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.init_resource::<VhsPipeline>();
        }
    }
}

/// Settings of the look. Amounts go from 0 to 1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VhsLook {
    /// Dark lines between the bright ones.
    pub scanlines: f32,
    /// Snow.
    pub noise: f32,
    /// How far colour smears to the side.
    pub bleed: f32,
    /// Lines that sit a little off and sway.
    pub wobble: f32,
    /// A band of bad tracking that rolls down the picture.
    pub tracking: f32,
    /// 0 is black and white.
    pub colour: f32,
    /// "REC" with a blinking red dot, top right.
    pub rec: bool,
    /// Top left, such as "CAM 2".
    pub label: String,
    /// Bottom left, shown as written: "OCT. 31 1998".
    pub date: String,
    /// Under the date; counts up from this: "03:12:00". Empty for none.
    pub clock: String,
    /// A battery in the bottom right.
    pub battery: bool,
}

impl Default for VhsLook {
    fn default() -> Self {
        Self::camcorder()
    }
}

impl VhsLook {
    /// A home video camera: colour, REC, battery.
    pub fn camcorder() -> Self {
        Self {
            scanlines: 0.5,
            noise: 0.25,
            bleed: 0.6,
            wobble: 0.4,
            tracking: 0.2,
            colour: 0.85,
            rec: true,
            label: String::new(),
            date: "OCT. 31 1998".into(),
            clock: "11:42:00".into(),
            battery: true,
        }
    }

    /// A security camera: grey, grainy, a label and a clock.
    pub fn security() -> Self {
        Self {
            scanlines: 0.6,
            noise: 0.45,
            bleed: 0.3,
            wobble: 0.25,
            tracking: 0.1,
            colour: 0.15,
            rec: true,
            label: "CAM 1".into(),
            date: "12-12-1999".into(),
            clock: "03:14:00".into(),
            battery: false,
        }
    }

    /// A worn-out tape: heavy tracking trouble and smearing.
    pub fn old_tape() -> Self {
        Self {
            scanlines: 0.45,
            noise: 0.5,
            bleed: 1.0,
            wobble: 0.9,
            tracking: 0.9,
            colour: 0.6,
            rec: false,
            label: "PLAY".into(),
            date: String::new(),
            clock: String::new(),
            battery: false,
        }
    }

    /// The clock's text `seconds` after it started.
    pub fn clock_at(&self, seconds: f32) -> Option<String> {
        let mut parts = self.clock.split(':').map(|p| p.trim().parse::<u32>().ok());
        let (h, m, s) = (parts.next()??, parts.next()??, parts.next().flatten().unwrap_or(0));
        let total = (h * 3600 + m * 60 + s + seconds.max(0.0) as u32) % 86_400;
        Some(format!("{:02}:{:02}:{:02}", total / 3600, total / 60 % 60, total % 60))
    }
}

/// On a camera: its picture gets this look.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(VhsTime)]
pub struct Vhs(pub VhsLook);

/// Seconds since the look was put on.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct VhsTime(pub f32);

pub use uniform::VhsUniform;

mod uniform {
    #![allow(dead_code)] // from the derive
    use bevy::{prelude::Component, render::render_resource::ShaderType};

    /// Must match `Vhs` in `vhs.wgsl`.
    #[derive(Component, Clone, Copy, Debug, Default, ShaderType)]
    pub struct VhsUniform {
        pub scanlines: f32,
        pub noise: f32,
        pub bleed: f32,
        pub wobble: f32,
        pub tracking: f32,
        pub colour: f32,
        pub time: f32,
        pub _pad: f32,
    }
}

impl ExtractComponent for Vhs {
    type QueryData = (&'static Vhs, &'static VhsTime);
    type QueryFilter = ();
    type Out = VhsUniform;

    fn extract_component((vhs, time): QueryItem<'_, Self::QueryData>) -> Option<VhsUniform> {
        Some(uniform(&vhs.0, time.0))
    }
}

fn uniform(look: &VhsLook, time: f32) -> VhsUniform {
    let part = |v: f32| v.clamp(0.0, 1.0);
    VhsUniform {
        scanlines: part(look.scanlines),
        noise: part(look.noise),
        bleed: part(look.bleed),
        wobble: part(look.wobble),
        tracking: part(look.tracking),
        colour: part(look.colour),
        // Wraps, so the shader's numbers stay small.
        time: time % 1000.0,
        _pad: 0.0,
    }
}

fn run_clocks(time: Res<Time>, mut clocks: Query<&mut VhsTime>) {
    for mut clock in &mut clocks {
        clock.0 += time.delta_secs();
    }
}

// --- What's written on top ---

/// The text and signs over a camera with [`Vhs`].
#[derive(Component)]
pub struct VhsOverlay {
    pub camera: Entity,
    look: VhsLook,
    height: u32,
}
#[derive(Component)]
struct RecSign;
#[derive(Component)]
struct ClockText;

const OSD: Color = Color::srgb(0.95, 0.95, 0.9);

fn update_overlays(
    mut commands: Commands,
    cameras: Query<(Entity, &Vhs, &VhsTime, &Camera)>,
    overlays: Query<(Entity, &VhsOverlay)>,
    mut recs: Query<(&ChildOf, &mut BackgroundColor), With<RecSign>>,
    mut clocks: Query<(&ChildOf, &mut Text), With<ClockText>>,
    parents: Query<&ChildOf>,
    images: Res<Assets<Image>>,
) {
    // The picture's height, also before the first frame is drawn.
    let height_of = |camera: &Camera| {
        camera.physical_target_size().map(|s| s.y).or_else(|| match &camera.target {
            RenderTarget::Image(image) => images.get(&image.handle).map(|i| i.height()),
            _ => None,
        })
    };
    // Gone, or the look or size changed: build again.
    for (overlay, on) in &overlays {
        let current = cameras.get(on.camera).ok();
        let height = current.and_then(|(_, _, _, c)| height_of(c));
        if current.is_none_or(|(_, vhs, _, _)| vhs.0 != on.look) || height != Some(on.height) {
            commands.entity(overlay).despawn();
        }
    }
    for (camera, vhs, _, lens) in &cameras {
        let Some(height) = height_of(lens) else { continue };
        let fresh = |(_, on): &(Entity, &VhsOverlay)| on.camera == camera && on.look == vhs.0 && on.height == height;
        if !overlays.iter().any(|o| fresh(&o)) {
            spawn_overlay(&mut commands, camera, &vhs.0, height);
        }
    }

    // Which camera a sign belongs to: its overlay is a few parents up.
    let camera_of = |mut entity: Entity| {
        for _ in 0..4 {
            if let Ok((_, on)) = overlays.get(entity) {
                return Some(on.camera);
            }
            entity = parents.get(entity).ok()?.parent();
        }
        None
    };
    // The red dot blinks, by colour: UI hidden and shown again isn't always
    // drawn again.
    for (parent, mut dot) in &mut recs {
        let Some(time) = camera_of(parent.parent()).and_then(|c| cameras.get(c).ok()).map(|c| c.2 .0) else {
            continue;
        };
        let alpha = if time % 1.0 < 0.6 { 1.0 } else { 0.0 };
        if dot.0.alpha() != alpha {
            dot.0.set_alpha(alpha);
        }
    }
    for (parent, mut text) in &mut clocks {
        let Some((_, vhs, time, _)) = camera_of(parent.parent()).and_then(|c| cameras.get(c).ok()) else {
            continue;
        };
        if let Some(clock) = vhs.0.clock_at(time.0) {
            text.set_if_neq(Text(clock));
        }
    }
}

/// Text height for a picture `height` lines high: a 28th of it at every size
/// (24 px on 672 lines, 39 on 1080, 77 on 4K, 14 at a render scale of 0.4 on
/// 1080), so it keeps its share of the screen; never under 8 px, the fewest a
/// letter can be drawn with (only pictures under 224 lines, small security
/// cameras, get a bigger share).
fn text_size(height: u32) -> f32 {
    (height as f32 / 28.0).max(8.0)
}

fn spawn_overlay(commands: &mut Commands, camera: Entity, look: &VhsLook, height: u32) {
    let px = text_size(height);
    let font = TextFont { font_size: px, font_smoothing: FontSmoothing::None, ..default() };
    let text = |s: &str| {
        (
            Text(s.to_owned()),
            font.clone(),
            TextColor(OSD),
            TextShadow { offset: Vec2::splat((px / 12.0).max(1.0)), color: Color::BLACK.with_alpha(0.8) },
            Pickable::IGNORE,
        )
    };
    let margin = Val::Px(px * 0.9);
    let corner = |top: bool, left: bool| Node {
        position_type: PositionType::Absolute,
        top: if top { margin } else { Val::Auto },
        bottom: if top { Val::Auto } else { margin },
        left: if left { margin } else { Val::Auto },
        right: if left { Val::Auto } else { margin },
        flex_direction: FlexDirection::Column,
        align_items: if left { AlignItems::Start } else { AlignItems::End },
        column_gap: Val::Px(px * 0.3),
        row_gap: Val::Px(px * 0.15),
        ..default()
    };
    let all = Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        position_type: PositionType::Absolute,
        ..default()
    };
    commands
        .spawn((
            VhsOverlay { camera, look: look.clone(), height },
            Name::new("VHS Overlay"),
            all,
            UiTargetCamera(camera),
            Pickable::IGNORE,
        ))
        .with_children(|ui| {
            if !look.label.is_empty() {
                ui.spawn((corner(true, true), Pickable::IGNORE)).with_child(text(&look.label));
            }
            if look.rec {
                let row = Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(px * 0.35), ..default() };
                ui.spawn((corner(true, false), Pickable::IGNORE)).with_children(|right| {
                    right.spawn((row, Pickable::IGNORE)).with_children(|rec| {
                        let dot = Node { width: Val::Px(px * 0.7), height: Val::Px(px * 0.7), ..default() };
                        rec.spawn((RecSign, dot, BackgroundColor(Color::srgb(0.9, 0.08, 0.05)), BorderRadius::MAX, Pickable::IGNORE));
                        rec.spawn(text("REC"));
                    });
                });
            }
            if !look.date.is_empty() || !look.clock.is_empty() {
                ui.spawn((corner(false, true), Pickable::IGNORE)).with_children(|left| {
                    if !look.clock.is_empty() {
                        left.spawn((ClockText, text(&look.clock_at(0.0).unwrap_or_default())));
                    }
                    if !look.date.is_empty() {
                        left.spawn(text(&look.date));
                    }
                });
            }
            if look.battery {
                ui.spawn((corner(false, false), Pickable::IGNORE)).with_children(|right| {
                    let body = Node {
                        width: Val::Px(px * 1.8),
                        height: Val::Px(px * 0.8),
                        border: UiRect::all(Val::Px((px / 10.0).max(1.0))),
                        padding: UiRect::all(Val::Px((px / 10.0).max(1.0))),
                        column_gap: Val::Px((px / 10.0).max(1.0)),
                        flex_direction: FlexDirection::Row,
                        ..default()
                    };
                    right.spawn((body, BorderColor(OSD), Pickable::IGNORE)).with_children(|cells| {
                        for _ in 0..3 {
                            let cell = Node { flex_grow: 1.0, height: Val::Percent(100.0), ..default() };
                            cells.spawn((cell, BackgroundColor(OSD), Pickable::IGNORE));
                        }
                    });
                });
            }
        });
}

// --- Rendering ---

#[derive(Debug, Hash, PartialEq, Eq, Clone, RenderLabel)]
struct VhsLabel;

#[derive(Default)]
struct VhsNode;

impl ViewNode for VhsNode {
    type ViewQuery = (&'static ViewTarget, &'static DynamicUniformIndex<VhsUniform>);

    fn run(
        &self,
        _graph: &mut RenderGraphContext,
        render_context: &mut RenderContext,
        (target, index): QueryItem<Self::ViewQuery>,
        world: &World,
    ) -> Result<(), NodeRunError> {
        let pipeline = world.resource::<VhsPipeline>();
        let Some(render_pipeline) = world.resource::<PipelineCache>().get_render_pipeline(pipeline.id) else {
            return Ok(());
        };
        let Some(settings) = world.resource::<ComponentUniforms<VhsUniform>>().uniforms().binding() else {
            return Ok(());
        };
        let post = target.post_process_write();
        let bind_group = render_context.render_device().create_bind_group(
            "vhs_bind_group",
            &pipeline.layout,
            &BindGroupEntries::sequential((post.source, &pipeline.sampler, settings.clone())),
        );
        let mut pass = render_context.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("vhs_pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: post.destination,
                resolve_target: None,
                ops: Operations::default(),
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_render_pipeline(render_pipeline);
        pass.set_bind_group(0, &bind_group, &[index.index()]);
        pass.draw(0..3, 0..1);
        Ok(())
    }
}

#[derive(Resource)]
struct VhsPipeline {
    layout: BindGroupLayout,
    sampler: Sampler,
    id: CachedRenderPipelineId,
}

impl FromWorld for VhsPipeline {
    fn from_world(world: &mut World) -> Self {
        let device = world.resource::<RenderDevice>();
        let layout = device.create_bind_group_layout(
            "vhs_bind_group_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    uniform_buffer::<VhsUniform>(true),
                ),
            ),
        );
        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        });
        let shader = world.load_asset(SHADER_PATH);
        let id = world.resource_mut::<PipelineCache>().queue_render_pipeline(RenderPipelineDescriptor {
            label: Some("vhs_pipeline".into()),
            layout: vec![layout.clone()],
            vertex: fullscreen_shader_vertex_state(),
            fragment: Some(FragmentState {
                shader,
                shader_defs: vec![],
                entry_point: "fragment".into(),
                targets: vec![Some(ColorTargetState {
                    format: TextureFormat::bevy_default(),
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            push_constant_ranges: vec![],
            zero_initialize_workgroup_memory: false,
        });
        Self { layout, sampler, id }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::render_asset::RenderAssetUsages;

    #[test]
    fn the_writing_grows_with_the_picture() {
        assert_eq!(text_size(672), 24.0, "as before on the old 672 lines");
        for lines in [224, 300, 432, 540, 1080, 2160] {
            assert_eq!(text_size(lines) / lines as f32, 1.0 / 28.0, "the same share on {lines} lines");
        }
        assert_eq!(text_size(120), 8.0, "still readable on a small camera's");
    }

    #[test]
    fn the_clock_runs() {
        let look = VhsLook { clock: "23:59:50".into(), ..VhsLook::camcorder() };
        assert_eq!(look.clock_at(0.0).as_deref(), Some("23:59:50"));
        assert_eq!(look.clock_at(15.5).as_deref(), Some("00:00:05"));
        let short = VhsLook { clock: "3:07".into(), ..VhsLook::camcorder() };
        assert_eq!(short.clock_at(60.0).as_deref(), Some("03:08:00"));
        let none = VhsLook { clock: String::new(), ..VhsLook::camcorder() };
        assert_eq!(none.clock_at(1.0), None);
    }

    #[test]
    fn amounts_stay_between_0_and_1() {
        let wild = VhsLook { noise: 7.0, bleed: -2.0, ..VhsLook::camcorder() };
        let u = uniform(&wild, 1234.5);
        assert_eq!((u.noise, u.bleed), (1.0, 0.0));
        assert!(u.time < 1000.0);
    }

    #[test]
    fn writing_comes_and_goes_with_the_look() {
        let mut app = App::new();
        // Only what runs in the game world; drawing needs a graphics card.
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .add_systems(Update, (run_clocks, update_overlays).chain());
        let overlays = |app: &mut App| app.world_mut().query::<&VhsOverlay>().iter(app.world()).count();
        // Without a window or picture there's nothing to write on.
        app.world_mut().spawn((Camera::default(), Vhs(VhsLook::security())));
        app.update();
        assert_eq!(overlays(&mut app), 0);

        let size = Extent3d { width: 192, height: 144, depth_or_array_layers: 1 };
        let picture = Image::new_fill(size, TextureDimension::D2, &[0; 4], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
        let picture = app.world_mut().resource_mut::<Assets<Image>>().add(picture);
        let target = RenderTarget::Image(picture.into());
        let camera = app.world_mut().spawn((Camera { target, ..default() }, Vhs(VhsLook::security()))).id();
        app.update();
        assert_eq!(overlays(&mut app), 1);
        app.update();
        assert_eq!(overlays(&mut app), 1, "built once");
        let mut dots = app.world_mut().query_filtered::<&BackgroundColor, With<RecSign>>();
        let alphas: Vec<f32> = dots.iter(app.world()).map(|d| d.0.alpha()).collect();
        assert_eq!(alphas, [1.0], "the red dot shows at first");

        app.world_mut().entity_mut(camera).remove::<Vhs>();
        app.update();
        assert_eq!(overlays(&mut app), 0);
    }
}
