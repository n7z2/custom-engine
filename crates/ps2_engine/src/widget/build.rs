//! Turning a [`Widget`] into Bevy UI nodes over a camera's picture.

use bevy::{prelude::*, render::camera::RenderTarget, text::FontSmoothing};

use super::{colour, Align, Element, ElementKind, Length, TextLook, Widget};

/// Draws `widget` over `camera`'s picture, until this entity goes. Built again
/// when the widget or the picture's height changes.
#[derive(Component, Clone, Debug)]
pub struct ShownWidget {
    pub widget: Widget,
    pub camera: Entity,
}

/// The node a widget is drawn in, on the [`ShownWidget`]'s entity.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct WidgetRoot {
    pub camera: Entity,
    /// The picture's height it was built for.
    pub height: u32,
}

/// An element of a shown widget, by its name in the widget.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct WidgetPart {
    pub name: String,
}

/// A copy of text drawn behind it, making its outline.
#[derive(Component, Clone, Copy, Debug)]
pub struct Outline;

/// The filled part of a progress bar.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct ProgressFill;

pub(super) fn show_widgets(
    mut commands: Commands,
    assets: Res<AssetServer>,
    images: Res<Assets<Image>>,
    shown: Query<(Entity, Ref<ShownWidget>, Option<&WidgetRoot>)>,
    cameras: Query<&Camera>,
) {
    for (entity, shown, root) in &shown {
        let height = cameras.get(shown.camera).ok().and_then(|camera| picture_height(camera, &images));
        let fresh = root.is_some_and(|r| Some(r.height) == height && r.camera == shown.camera);
        if fresh && !shown.is_changed() {
            continue;
        }
        commands.entity(entity).despawn_related::<Children>();
        match height {
            Some(height) => build_widget(&mut commands, &assets, &shown.widget, entity, shown.camera, height),
            None => {
                commands.entity(entity).remove::<WidgetRoot>();
            }
        }
    }
}

/// The picture's height, also before the first frame is drawn.
fn picture_height(camera: &Camera, images: &Assets<Image>) -> Option<u32> {
    camera.physical_target_size().map(|s| s.y).or_else(|| match &camera.target {
        RenderTarget::Image(image) => images.get(&image.handle).map(|i| i.height()),
        _ => None,
    })
}

/// Makes `root` the widget's node, over `camera`'s picture, `height` lines high,
/// and spawns its elements inside.
pub fn build_widget(commands: &mut Commands, assets: &AssetServer, widget: &Widget, root: Entity, camera: Entity, height: u32) {
    let all = Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        position_type: PositionType::Absolute,
        ..default()
    };
    commands.entity(root).insert((WidgetRoot { camera, height }, all, UiTargetCamera(camera), Pickable::IGNORE));
    let mut builder = Builder { commands, assets, scale: widget.scale(height) };
    builder.element(&widget.root, root, Slot::Root);
}

/// The kind of panel an element is in.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Slot {
    /// The widget's root: fills the picture.
    Root,
    Canvas,
    Row,
    Column,
    /// On top of the others in the same place: in an overlay, border, image or bar.
    Stack,
}

struct Builder<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    assets: &'a AssetServer,
    scale: f32,
}

impl Builder<'_, '_, '_> {
    fn px(&self, v: f32) -> Val {
        Val::Px(v * self.scale)
    }

    /// Design pixels, or no limit for 0.
    fn limit(&self, v: f32) -> Val {
        if v > 0.0 { self.px(v) } else { Val::Auto }
    }

    fn element(&mut self, element: &Element, parent: Entity, slot: Slot) -> Entity {
        let layout = &element.layout;
        let parent = if slot == Slot::Canvas { self.canvas_slot(element, parent) } else { parent };
        let (across, down) = match slot {
            Slot::Root => (Align::Fill, Align::Fill),
            Slot::Canvas => layout.anchor.sides(),
            _ => (layout.align_h, layout.align_v),
        };
        let across = if layout.width == Length::Fill { Align::Fill } else { across };
        let down = if layout.height == Length::Fill { Align::Fill } else { down };

        let size = |length: Length| match length {
            Length::Px(v) => self.px(v),
            _ => Val::Auto,
        };
        let mut node = Node {
            width: size(layout.width),
            height: size(layout.height),
            min_width: self.limit(layout.min[0]),
            min_height: self.limit(layout.min[1]),
            max_width: self.limit(layout.max[0]),
            max_height: self.limit(layout.max[1]),
            padding: UiRect::new(
                self.px(layout.padding[0]),
                self.px(layout.padding[2]),
                self.px(layout.padding[1]),
                self.px(layout.padding[3]),
            ),
            ..default()
        };
        place(&mut node, slot, across, down);

        let name = if element.name.is_empty() { kind_name(&element.kind) } else { element.name.clone() };
        let visibility = if element.visible { Visibility::Inherited } else { Visibility::Hidden };
        let common = (WidgetPart { name: element.name.clone() }, Name::new(name), visibility, Pickable::IGNORE, ChildOf(parent));

        let mut holds = Some(Slot::Stack);
        let entity = match &element.kind {
            ElementKind::Canvas => {
                holds = Some(Slot::Canvas);
                self.commands.spawn((node, common)).id()
            }
            ElementKind::HorizontalBox { gap } => {
                holds = Some(Slot::Row);
                node.flex_direction = FlexDirection::Row;
                node.align_items = AlignItems::FlexStart;
                node.column_gap = self.px(*gap);
                self.commands.spawn((node, common)).id()
            }
            ElementKind::VerticalBox { gap } => {
                holds = Some(Slot::Column);
                node.flex_direction = FlexDirection::Column;
                node.align_items = AlignItems::FlexStart;
                node.row_gap = self.px(*gap);
                self.commands.spawn((node, common)).id()
            }
            ElementKind::Overlay | ElementKind::Spacer => self.commands.spawn((stack(node), common)).id(),
            ElementKind::Image { path, tint } => {
                let node = stack(node);
                if path.is_empty() {
                    self.commands.spawn((node, BackgroundColor(colour(*tint)), common)).id()
                } else {
                    let image = ImageNode { image: self.assets.load(path), color: colour(*tint), ..default() };
                    self.commands.spawn((node, image, common)).id()
                }
            }
            ElementKind::Border { background, edge, edge_width, corners } => {
                let mut node = stack(node);
                node.border = UiRect::all(self.px(*edge_width));
                self.commands
                    .spawn((
                        node,
                        BackgroundColor(colour(*background)),
                        BorderColor(colour(*edge)),
                        BorderRadius::all(self.px(*corners)),
                        common,
                    ))
                    .id()
            }
            ElementKind::ProgressBar { value, fill, background } => {
                let bar = self.commands.spawn((stack(node), BackgroundColor(colour(*background)), common)).id();
                let mut part = Node { width: Val::Percent(value.clamp(0.0, 1.0) * 100.0), ..default() };
                place(&mut part, Slot::Stack, Align::Start, Align::Fill);
                self.commands.spawn((ProgressFill, part, BackgroundColor(colour(*fill)), Pickable::IGNORE, ChildOf(bar)));
                bar
            }
            ElementKind::Text(look) => {
                // Text holds nothing else.
                holds = None;
                self.text(look, node, common)
            }
        };
        if let Some(holds) = holds {
            for child in &element.children {
                self.element(child, entity, holds);
            }
        } else if !element.children.is_empty() {
            warn!("Widget: text \"{}\" can't hold other elements", element.name);
        }
        entity
    }

    /// In a canvas, each child sits in a node the canvas's size, moved by its
    /// offset, which puts it at its anchor.
    fn canvas_slot(&mut self, element: &Element, canvas: Entity) -> Entity {
        let [x, y] = element.layout.offset;
        let (across, down) = element.layout.anchor.sides();
        let node = Node {
            position_type: PositionType::Absolute,
            left: self.px(x),
            right: self.px(-x),
            top: self.px(y),
            bottom: self.px(-y),
            flex_direction: FlexDirection::Row,
            justify_content: match across {
                Align::Start | Align::Fill => JustifyContent::FlexStart,
                Align::Centre => JustifyContent::Center,
                Align::End => JustifyContent::FlexEnd,
            },
            align_items: match down {
                Align::Start => AlignItems::FlexStart,
                Align::Centre => AlignItems::Center,
                Align::End => AlignItems::FlexEnd,
                Align::Fill => AlignItems::Stretch,
            },
            ..default()
        };
        self.commands.spawn((node, Name::new("Canvas Slot"), Pickable::IGNORE, ChildOf(canvas))).id()
    }

    fn text(&mut self, look: &TextLook, node: Node, common: impl Bundle) -> Entity {
        let font = TextFont {
            font: if look.font.is_empty() { default() } else { self.assets.load(&look.font) },
            font_size: look.size * self.scale,
            font_smoothing: FontSmoothing::None,
            ..default()
        };
        let shadow = look.shadow.as_ref().map(|s| TextShadow {
            offset: Vec2::from(s.offset) * self.scale,
            color: colour(s.colour),
        });
        let words = (Text(look.text.clone()), font.clone(), TextColor(colour(look.colour)));
        let Some(outline) = look.outline else {
            let text = self.commands.spawn((node, words, common)).id();
            if let Some(shadow) = shadow {
                self.commands.entity(text).insert(shadow);
            }
            return text;
        };
        // An outline: the same text in its colour, a pixel off each way, behind.
        let holder = self.commands.spawn((stack(node), common)).id();
        let step = self.scale.round().max(1.0);
        for (x, y) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
            let mut node = Node { left: Val::Px(x as f32 * step), top: Val::Px(y as f32 * step), ..default() };
            place(&mut node, Slot::Stack, Align::Start, Align::Start);
            let copy = (Text(look.text.clone()), font.clone(), TextColor(colour(outline)));
            self.commands.spawn((Outline, node, copy, Pickable::IGNORE, ChildOf(holder)));
        }
        let mut node = Node::default();
        place(&mut node, Slot::Stack, Align::Start, Align::Start);
        let text = self.commands.spawn((node, words, Pickable::IGNORE, ChildOf(holder))).id();
        if let Some(shadow) = shadow {
            self.commands.entity(text).insert(shadow);
        }
        holder
    }
}

/// A node whose children all sit in the same place, the last on top: a grid of
/// one cell.
fn stack(node: Node) -> Node {
    Node {
        display: Display::Grid,
        grid_template_columns: vec![RepeatedGridTrack::fr(1, 1.0)],
        grid_template_rows: vec![RepeatedGridTrack::fr(1, 1.0)],
        ..node
    }
}

/// Where a node goes in its panel, across and down.
fn place(node: &mut Node, slot: Slot, across: Align, down: Align) {
    match slot {
        Slot::Root => (node.width, node.height) = (Val::Percent(100.0), Val::Percent(100.0)),
        // The canvas slot places it; filling the slot is all that's left.
        Slot::Canvas => {
            if across == Align::Fill {
                (node.flex_grow, node.flex_basis) = (1.0, Val::Px(0.0));
                // It may shrink below what it holds, unless it has a minimum.
                if node.min_width == Val::Auto {
                    node.min_width = Val::ZERO;
                }
            }
            if down == Align::Fill {
                node.align_self = AlignSelf::Stretch;
            }
        }
        Slot::Row | Slot::Column => {
            let (along, side) = if slot == Slot::Row { (across, down) } else { (down, across) };
            // Along the box: share its room, or be pushed by space that's left.
            let (before, after) = match along {
                Align::Fill => {
                    node.flex_grow = 1.0;
                    node.flex_basis = Val::Px(0.0);
                    (Val::ZERO, Val::ZERO)
                }
                Align::Start => (Val::ZERO, Val::ZERO),
                Align::Centre => (Val::Auto, Val::Auto),
                Align::End => (Val::Auto, Val::ZERO),
            };
            node.align_self = match side {
                Align::Start => AlignSelf::FlexStart,
                Align::Centre => AlignSelf::Center,
                Align::End => AlignSelf::FlexEnd,
                Align::Fill => AlignSelf::Stretch,
            };
            if slot == Slot::Row {
                (node.margin.left, node.margin.right) = (before, after);
            } else {
                (node.margin.top, node.margin.bottom) = (before, after);
            }
        }
        Slot::Stack => {
            node.grid_row = GridPlacement::start(1);
            node.grid_column = GridPlacement::start(1);
            node.justify_self = match across {
                Align::Start => JustifySelf::Start,
                Align::Centre => JustifySelf::Center,
                Align::End => JustifySelf::End,
                Align::Fill => JustifySelf::Stretch,
            };
            node.align_self = match down {
                Align::Start => AlignSelf::Start,
                Align::Centre => AlignSelf::Center,
                Align::End => AlignSelf::End,
                Align::Fill => AlignSelf::Stretch,
            };
        }
    }
}

fn kind_name(kind: &ElementKind) -> String {
    match kind {
        ElementKind::Canvas => "Canvas",
        ElementKind::HorizontalBox { .. } => "Horizontal Box",
        ElementKind::VerticalBox { .. } => "Vertical Box",
        ElementKind::Overlay => "Overlay",
        ElementKind::Text(_) => "Text",
        ElementKind::Image { .. } => "Image",
        ElementKind::Border { .. } => "Border",
        ElementKind::Spacer => "Spacer",
        ElementKind::ProgressBar { .. } => "Progress Bar",
    }
    .into()
}
