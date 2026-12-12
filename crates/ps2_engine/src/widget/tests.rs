use bevy::{
    asset::RenderAssetUsages,
    render::{
        camera::RenderTarget,
        render_resource::{Extent3d, TextureDimension, TextureFormat},
    },
};

use super::{build::ProgressFill, *};

fn sample() -> Widget {
    let text = |name: &str, words: &str| Element::new(name, ElementKind::Text(TextLook::new(words)));
    let corner = Element::new("Corner", ElementKind::HorizontalBox { gap: 4.0 })
        .with_layout(Layout::at(Anchor::BottomRight, [-10.0, -10.0]))
        .with_children([
            Element::new("Dot", ElementKind::Border { background: [1.0, 0.0, 0.0, 1.0], edge: [1.0; 4], edge_width: 0.0, corners: 8.0 })
                .with_layout(Layout::sized(16.0, 16.0)),
            text("Rec", "REC"),
        ]);
    let bar = Element::new("Battery", ElementKind::ProgressBar { value: 0.25, fill: [1.0; 4], background: [0.0; 4] })
        .with_layout(Layout::sized(40.0, 10.0));
    let root = Element::new("Root", ElementKind::Canvas)
        .with_children([corner, bar, text("Label", "CAM 1").with_layout(Layout::at(Anchor::TopLeft, [10.0, 10.0]))]);
    Widget { design_height: 480.0, root }
}

/// An app that runs widgets without a graphics card, and a camera drawing a
/// picture `height` lines high.
fn app(height: u32) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), WidgetPlugin)).init_asset::<Image>();
    let size = Extent3d { width: height * 4 / 3, height, depth_or_array_layers: 1 };
    let picture = Image::new_fill(size, TextureDimension::D2, &[0; 4], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
    let picture = app.world_mut().resource_mut::<Assets<Image>>().add(picture);
    let camera = app.world_mut().spawn(Camera { target: RenderTarget::Image(picture.into()), ..default() }).id();
    (app, camera)
}

fn part(app: &mut App, name: &str) -> Entity {
    let mut parts = app.world_mut().query::<(Entity, &WidgetPart)>();
    parts.iter(app.world()).find(|(_, p)| p.name == name).map(|(e, _)| e).unwrap_or_else(|| panic!("no part {name}"))
}

#[test]
fn files_round_trip() {
    let widget = sample();
    let text = ron::ser::to_string_pretty(&widget, ron::ser::PrettyConfig::default().struct_names(false)).unwrap();
    assert_eq!(Widget::from_ron(&text).unwrap(), widget);

    // Anything left out takes its default.
    let short = Widget::from_ron(r#"(root: (kind: Text((text: "Hi"))))"#).unwrap();
    assert_eq!(short.design_height, 480.0);
    assert!(short.root.visible);
    assert_eq!(short.root.kind, ElementKind::Text(TextLook::new("Hi")));
    let image = Widget::from_ron("(root: (kind: Image()))").unwrap();
    assert_eq!(image.root.kind, ElementKind::Image { path: String::new(), tint: [1.0; 4] });
}

#[test]
fn a_shown_widget_is_built_and_goes() {
    let (mut app, camera) = app(480);
    let widget = sample();
    let shown = app.world_mut().spawn(ShownWidget { widget: widget.clone(), camera }).id();
    app.update();
    let mut parts = app.world_mut().query::<&WidgetPart>();
    assert_eq!(parts.iter(app.world()).count(), widget.root.count());
    let root = app.world().get::<WidgetRoot>(shown).copied();
    assert_eq!(root, Some(WidgetRoot { camera, height: 480 }));
    assert!(app.world().get::<UiTargetCamera>(shown).is_some());

    app.update();
    assert_eq!(parts.iter(app.world()).count(), widget.root.count(), "built once");

    app.world_mut().entity_mut(shown).despawn();
    app.update();
    let mut nodes = app.world_mut().query::<&Node>();
    assert_eq!(nodes.iter(app.world()).count(), 0);
}

#[test]
fn anchors_place_from_the_canvas_sides() {
    let (mut app, camera) = app(480);
    app.world_mut().spawn(ShownWidget { widget: sample(), camera });
    app.update();
    let corner = part(&mut app, "Corner");
    let slot = app.world().get::<ChildOf>(corner).unwrap().parent();
    let node = app.world().get::<Node>(slot).unwrap();
    assert_eq!((node.right, node.bottom), (Val::Px(10.0), Val::Px(10.0)));
    assert_eq!((node.justify_content, node.align_items), (JustifyContent::FlexEnd, AlignItems::FlexEnd));
    // The root fills the picture.
    let root = part(&mut app, "Root");
    let root = app.world().get::<Node>(root).unwrap();
    assert_eq!((root.width, root.height), (Val::Percent(100.0), Val::Percent(100.0)));
}

#[test]
fn sizes_follow_the_pictures_height() {
    let font_size = |height: u32| {
        let (mut app, camera) = app(height);
        app.world_mut().spawn(ShownWidget { widget: sample(), camera });
        app.update();
        let label = part(&mut app, "Label");
        let dot = part(&mut app, "Dot");
        let dot = app.world().get::<Node>(dot).unwrap().width;
        (app.world().get::<TextFont>(label).unwrap().font_size, dot)
    };
    assert_eq!(font_size(480), (16.0, Val::Px(16.0)));
    let (small, dot) = font_size(144);
    assert!((small - 16.0 * 0.3).abs() < 1e-4, "{small}");
    assert_eq!(dot, Val::Px(16.0 * 0.3));
}

#[test]
fn the_widget_is_built_again_when_it_changes() {
    let (mut app, camera) = app(480);
    let shown = app.world_mut().spawn(ShownWidget { widget: sample(), camera }).id();
    app.update();
    app.world_mut().get_mut::<ShownWidget>(shown).unwrap().widget.root.children.clear();
    app.update();
    let mut parts = app.world_mut().query::<&WidgetPart>();
    assert_eq!(parts.iter(app.world()).count(), 1);
}

#[test]
fn progress_bars_fill_part_way() {
    let fill_of = |value: f32| {
        let root = Element::new("Bar", ElementKind::ProgressBar { value, fill: [1.0; 4], background: [0.0; 4] });
        let (mut app, camera) = app(480);
        app.world_mut().spawn(ShownWidget { widget: Widget { root, ..default() }, camera });
        app.update();
        let mut fills = app.world_mut().query_filtered::<&Node, With<ProgressFill>>();
        fills.single(app.world()).unwrap().width
    };
    assert_eq!(fill_of(0.25), Val::Percent(25.0));
    assert_eq!(fill_of(1.5), Val::Percent(100.0));
    assert_eq!(fill_of(-1.0), Val::Percent(0.0));
}

#[test]
fn outlined_text_has_copies_behind() {
    let look = TextLook { outline: Some([0.0, 0.0, 0.0, 1.0]), ..TextLook::new("REC") };
    let root = Element::new("Rec", ElementKind::Text(look));
    let (mut app, camera) = app(480);
    app.world_mut().spawn(ShownWidget { widget: Widget { root, ..default() }, camera });
    app.update();
    let mut outlines = app.world_mut().query_filtered::<&Text, With<Outline>>();
    assert_eq!(outlines.iter(app.world()).count(), 8);
    let mut texts = app.world_mut().query::<&Text>();
    assert_eq!(texts.iter(app.world()).count(), 9);
}
