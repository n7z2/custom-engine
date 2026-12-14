//! Widgets made from game code, element by element, like building UMG widgets
//! in Unreal C++: a root over the player's view (`widgets.create_on_screen`,
//! Unreal `CreateWidget` + `AddToViewport`), on a panel in the level
//! (`widgets.create_on_panel`, a Widget Component in World space) or over a
//! placed camera's picture (`widgets.create_on_camera`, a widget drawn into a
//! render target); elements added to it and to each other (`widgets.add`,
//! Unreal `ConstructWidget` + `AddChild`), then changed while playing
//! (`widgets.set_text`, `set_anchor`...). Guide: `docs/manual/ActorContext.md`,
//! "widgets".
//!
//! Each element is an entity with a [`WidgetElement`], which is its handle; its
//! children point at it with [`ElementOf`]. Once a frame the tree of each root
//! that changed is gathered into a [`Widget`] and drawn with [`ShownWidget`],
//! like a widget file. Text, visibility and a bar's value are changed in the
//! nodes already drawn; anything else draws the root again.
//!
//! Buttons call a function of the actor that asked (`widgets.on_clicked`,
//! Unreal `UButton::OnClicked`). Everything made goes when play stops.

use std::{any::Any, collections::HashSet, sync::Arc};

use bevy::{ecs::event::EventCursor, log::warn_once, prelude::*};

use super::{
    build::{show_widgets, ProgressFill, ShownWidget, WidgetPart},
    Align, Anchor, ButtonLook, Element, ElementKind, Length, Rgba, Shadow, TextLook, Widget, WidgetEvent, WidgetSays,
};
use crate::{
    actor::{call_actor, ActorContext, Call, PlaySet, StopSet},
    cctv::Lens,
    level::{LevelObject, ObjectKind},
    render::Ps2ScreenCamera,
    widget::world::WidgetPanel,
    EngineMode,
};

pub(super) fn build(app: &mut App) {
    app.init_resource::<WidgetClicks>()
        .add_systems(
            Update,
            tell_clicks.in_set(PlaySet::Input).after(super::WidgetSet::Controls).run_if(in_state(EngineMode::Playing)),
        )
        .add_systems(PostUpdate, show_roots.before(show_widgets))
        .add_systems(OnExit(EngineMode::Playing), remove_all.after(StopSet::EndPlay).before(StopSet::Restore));
}

/// One element made by game code; its entity is its handle. Its `children` stay
/// empty: those are the entities [`ElementOf`] it.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct WidgetElement(pub Element);

/// The element this one is in.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[relationship(relationship_target = ElementChildren)]
pub struct ElementOf(pub Entity);

/// The elements in this one, in the order they were added (the first at the
/// back, or first in a row).
#[derive(Component, Debug, Default)]
#[relationship_target(relationship = ElementOf, linked_spawn)]
pub struct ElementChildren(Vec<Entity>);

impl ElementChildren {
    pub fn list(&self) -> &[Entity] {
        &self.0
    }
}

/// A root made by `widgets.create_on_screen`: drawn over the player's view, in
/// front of those with a lower `z_order`.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenRoot {
    pub z_order: i32,
}

/// A root made by `widgets.create_on_panel`: drawn on the panel of this level
/// object ([`ObjectKind::Panel`]), in the panel's own pixels.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelRoot(pub Entity);

/// A root made by `widgets.create_on_camera`: drawn over the picture of this
/// placed camera ([`ObjectKind::Camera`]), so it shows on the TVs tuned to it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CameraRoot(pub Entity);

/// What `widgets.add` makes. In C: `PS2_WIDGET_*`, the same order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum WidgetType {
    /// Children placed freely, each by its anchor and position (Unreal `UCanvasPanel`).
    Canvas,
    /// Children side by side (`UHorizontalBox`).
    Row,
    /// Children one under the other (`UVerticalBox`).
    Column,
    /// Children on top of each other, the last on top (`UOverlay`).
    Overlay,
    /// Children in rows of `set_columns` cells (`UUniformGridPanel`).
    Grid,
    /// A column the mouse wheel scrolls when it doesn't fit (`UScrollBox`).
    ScrollBox,
    /// Writing (`UTextBlock`).
    Text,
    /// A picture from `assets/`, or a plain block of its colour (`UImage`).
    Image,
    /// A background behind what it holds (`UBorder`).
    Box,
    /// Clicked with the mouse; holds what it shows (`UButton`).
    Button,
    /// A bar filled from the left (`UProgressBar`).
    ProgressBar,
    /// Empty room of its size (`USpacer`).
    Spacer,
}

impl WidgetType {
    pub const ALL: [WidgetType; 12] = [
        WidgetType::Canvas,
        WidgetType::Row,
        WidgetType::Column,
        WidgetType::Overlay,
        WidgetType::Grid,
        WidgetType::ScrollBox,
        WidgetType::Text,
        WidgetType::Image,
        WidgetType::Box,
        WidgetType::Button,
        WidgetType::ProgressBar,
        WidgetType::Spacer,
    ];

    /// From its number in C; none for one it doesn't know.
    pub fn from_index(index: u32) -> Option<Self> {
        Self::ALL.get(index as usize).copied()
    }

    /// A new element of this type, as `widgets.add` makes it.
    pub fn kind(self) -> ElementKind {
        match self {
            WidgetType::Canvas => ElementKind::Canvas,
            WidgetType::Row => ElementKind::HorizontalBox { gap: 0.0 },
            WidgetType::Column => ElementKind::VerticalBox { gap: 0.0 },
            WidgetType::Overlay => ElementKind::Overlay,
            WidgetType::Grid => ElementKind::Grid { columns: 2, gap: [0.0; 2] },
            WidgetType::ScrollBox => ElementKind::ScrollBox { gap: 0.0 },
            WidgetType::Text => ElementKind::Text(TextLook::default()),
            WidgetType::Image => ElementKind::Image { path: String::new(), tint: [1.0; 4] },
            WidgetType::Box => ElementKind::Border { background: [0.0, 0.0, 0.0, 0.6], edge: [1.0; 4], edge_width: 0.0, corners: 0.0 },
            WidgetType::Button => ElementKind::Button(ButtonLook::default()),
            WidgetType::ProgressBar => {
                ElementKind::ProgressBar { value: 0.0, fill: [1.0; 4], background: [0.2, 0.2, 0.2, 1.0] }
            }
            WidgetType::Spacer => ElementKind::Spacer,
        }
    }
}

impl Anchor {
    pub const ALL: [Anchor; 10] = [
        Anchor::TopLeft,
        Anchor::Top,
        Anchor::TopRight,
        Anchor::Left,
        Anchor::Centre,
        Anchor::Right,
        Anchor::BottomLeft,
        Anchor::Bottom,
        Anchor::BottomRight,
        Anchor::Stretch,
    ];

    /// From its number in C (`PS2_ANCHOR_*`, this order); none for one it doesn't know.
    pub fn from_index(index: u32) -> Option<Self> {
        Self::ALL.get(index as usize).copied()
    }
}

impl Align {
    /// From its number in C (`PS2_ALIGN_*`: start, centre, end, fill).
    pub fn from_index(index: u32) -> Option<Self> {
        [Align::Start, Align::Centre, Align::End, Align::Fill].get(index as usize).copied()
    }
}

/// A colour as the widgets keep it.
pub(crate) fn rgba(colour: Color) -> Rgba {
    colour.to_srgba().to_f32_array()
}

/// A function of class `T` that a button calls: `Self::pressed` for
/// `fn pressed(&mut self, ctx: &mut ActorContext, button: Entity)`.
pub type ClickFunction<T> = for<'a, 'b, 'w> fn(&'a mut T, &'b mut ActorContext<'w>, Entity);

/// What a button calls: a Rust class's [`ClickFunction`], or nothing for a C++
/// class, whose header keeps the function and is told the button.
pub(crate) type Callback = Arc<dyn Any + Send + Sync>;

struct Binding {
    button: Entity,
    owner: Entity,
    callback: Option<Callback>,
}

/// Which actors' functions each button calls.
#[derive(Resource, Default)]
pub(crate) struct WidgetClicks(Vec<Binding>);

impl WidgetClicks {
    /// An actor ended: its buttons call it no more.
    pub(crate) fn clear_for(&mut self, owner: Entity) {
        self.0.retain(|b| b.owner != owner);
    }
}

/// A new root over the player's view; its handle.
pub(crate) fn create_on_screen(world: &mut World, z_order: i32) -> Entity {
    let root = WidgetElement(Element::new("Root", ElementKind::Canvas));
    world.spawn((Name::new("Widget: Root"), root, ScreenRoot { z_order }, GlobalZIndex(z_order))).id()
}

fn new_root() -> (Name, WidgetElement) {
    (Name::new("Widget: Root"), WidgetElement(Element::new("Root", ElementKind::Canvas)))
}

/// A new root on the panel of `object`; none if it isn't a panel.
pub(crate) fn create_on_panel(world: &mut World, object: Entity) -> Option<Entity> {
    if !world.get::<LevelObject>(object).is_some_and(|o| matches!(o.0, ObjectKind::Panel(_))) {
        warn!("widgets.create_on_panel: that isn't a Panel placed in the level");
        return None;
    }
    Some(world.spawn((new_root(), PanelRoot(object))).id())
}

/// A new root over the picture of the placed camera `object`; none if it isn't one.
pub(crate) fn create_on_camera(world: &mut World, object: Entity) -> Option<Entity> {
    if !world.get::<LevelObject>(object).is_some_and(|o| matches!(o.0, ObjectKind::Camera(_))) {
        warn!("widgets.create_on_camera: that isn't a Security Camera placed in the level");
        return None;
    }
    Some(world.spawn((new_root(), CameraRoot(object))).id())
}

/// A new element of type `kind` in `parent`, last; none if `parent` isn't an
/// element made from code, or holds nothing (text).
pub(crate) fn add(world: &mut World, parent: Entity, kind: WidgetType, name: &str) -> Option<Entity> {
    let holder = &world.get::<WidgetElement>(parent)?.0;
    if !holder.kind.holds_children() {
        warn!("widgets.add: {} \"{}\" can't hold other elements", holder.kind.label(), holder.name);
        return None;
    }
    let element = WidgetElement(Element::new(name, kind.kind()));
    Some(world.spawn((Name::new(format!("Widget: {name}")), element, ElementOf(parent))).id())
}

/// Takes an element away with everything in it; a root leaves the screen.
pub(crate) fn remove(world: &mut World, element: Entity) {
    if world.get::<WidgetElement>(element).is_none() {
        return;
    }
    if let Some(parent) = world.get::<ElementOf>(element).map(|p| p.0) {
        // Drawn again without it.
        if let Some(mut parent) = world.get_mut::<WidgetElement>(parent) {
            parent.set_changed();
        }
    }
    let mut gone = vec![element];
    let mut at = 0;
    while let Some(&e) = gone.get(at) {
        gone.extend(world.get::<ElementChildren>(e).map(|c| c.0.clone()).unwrap_or_default());
        at += 1;
    }
    if let Some(mut clicks) = world.get_resource_mut::<WidgetClicks>() {
        clicks.0.retain(|b| !gone.contains(&b.button));
    }
    world.despawn(element);
}

/// The first element called `name`: `under` itself, or in it, parents before
/// their children.
pub(crate) fn find(world: &World, under: Entity, name: &str) -> Option<Entity> {
    if world.get::<WidgetElement>(under)?.0.name == name {
        return Some(under);
    }
    let children = world.get::<ElementChildren>(under).map(|c| c.0.clone()).unwrap_or_default();
    children.into_iter().find_map(|child| find(world, child, name))
}

/// Changes an element with `change`, which says false if the element has no
/// such thing. Drawn again if that changed it.
pub(crate) fn edit(world: &mut World, element: Entity, what: &str, change: impl FnOnce(&mut Element) -> bool) {
    let Some(mut held) = world.get_mut::<WidgetElement>(element) else { return };
    let mut new = held.0.clone();
    if !change(&mut new) {
        warn_once!("widgets.{what}: a {} has nothing to change for it", held.0.kind.label());
        return;
    }
    if new != held.0 {
        held.0 = new;
    }
}

/// Like [`edit`], but changes the nodes that already show it with `nodes`
/// instead of drawing its root again.
fn edit_in_place(
    world: &mut World,
    element: Entity,
    what: &str,
    change: impl Fn(&mut Element) -> bool,
    nodes: impl Fn(&mut World, Entity),
) {
    let Some(held) = world.get::<WidgetElement>(element) else { return };
    let mut new = held.0.clone();
    if !change(&mut new) {
        warn_once!("widgets.{what}: a {} has nothing to change for it", held.0.kind.label());
        return;
    }
    if new == held.0 {
        return;
    }
    let mut parts = world.query::<(Entity, &WidgetPart)>();
    let shown: Vec<(Entity, Vec<usize>)> =
        parts.iter(world).filter(|(_, p)| p.element == Some(element)).map(|(e, p)| (e, p.path.clone())).collect();
    let Some(mut held) = world.get_mut::<WidgetElement>(element) else { return };
    if shown.is_empty() {
        // Not drawn yet: it will be, as it is now.
        held.0 = new;
        return;
    }
    held.bypass_change_detection().0 = new;
    let root = root_of(world, element);
    for (node, path) in shown {
        // The root's copy too, for when it's drawn again at another size.
        if let Some(mut root) = world.get_mut::<ShownWidget>(root) {
            if let Some(copy) = root.bypass_change_detection().widget.get_mut(&path) {
                change(copy);
            }
        }
        nodes(world, node);
    }
}

fn root_of(world: &World, mut element: Entity) -> Entity {
    while let Some(parent) = world.get::<ElementOf>(element) {
        element = parent.0;
    }
    element
}

/// The node and the pieces it's drawn with (a text's outline copies, a bar's fill).
fn node_and_pieces(world: &World, node: Entity) -> Vec<Entity> {
    let mut all = vec![node];
    all.extend(world.get::<Children>(node).into_iter().flatten().copied());
    all
}

pub(crate) fn set_text(world: &mut World, element: Entity, text: &str) {
    let change = |e: &mut Element| match &mut e.kind {
        ElementKind::Text(look) => {
            look.text = text.to_owned();
            true
        }
        _ => false,
    };
    edit_in_place(world, element, "set_text", change, |world, node| {
        for piece in node_and_pieces(world, node) {
            if let Some(mut words) = world.get_mut::<Text>(piece) {
                words.0 = text.to_owned();
            }
        }
    });
}

pub(crate) fn set_visible(world: &mut World, element: Entity, visible: bool) {
    let change = |e: &mut Element| {
        e.visible = visible;
        true
    };
    edit_in_place(world, element, "set_visible", change, |world, node| {
        if let Some(mut shown) = world.get_mut::<Visibility>(node) {
            *shown = if visible { Visibility::Inherited } else { Visibility::Hidden };
        }
    });
}

pub(crate) fn set_progress(world: &mut World, element: Entity, value: f32) {
    let value = if value.is_nan() { 0.0 } else { value.clamp(0.0, 1.0) };
    let change = |e: &mut Element| match &mut e.kind {
        ElementKind::ProgressBar { value: old, .. } => {
            *old = value;
            true
        }
        _ => false,
    };
    edit_in_place(world, element, "set_progress", change, |world, node| {
        for piece in node_and_pieces(world, node) {
            if world.get::<ProgressFill>(piece).is_some() {
                if let Some(mut fill) = world.get_mut::<Node>(piece) {
                    fill.width = Val::Percent(value * 100.0);
                }
            }
        }
    });
}

pub(crate) fn set_colour(world: &mut World, element: Entity, colour: Color) {
    let c = rgba(colour);
    edit(world, element, "set_colour", |e| {
        match &mut e.kind {
            ElementKind::Text(look) => look.colour = c,
            ElementKind::Image { tint, .. } => *tint = c,
            ElementKind::Border { background, .. } => *background = c,
            ElementKind::ProgressBar { fill, .. } => *fill = c,
            ElementKind::Button(look) => look.normal = c,
            _ => return false,
        }
        true
    });
}

pub(crate) fn set_image(world: &mut World, element: Entity, image: &str) {
    edit(world, element, "set_image", |e| match &mut e.kind {
        ElementKind::Image { path, .. } => {
            *path = image.to_owned();
            true
        }
        _ => false,
    });
}

pub(crate) fn set_layout(world: &mut World, element: Entity, what: &str, change: impl FnOnce(&mut super::Layout)) {
    edit(world, element, what, |e| {
        change(&mut e.layout);
        true
    });
}

/// A size in design pixels, or as big as what it holds for 0 or less.
pub(crate) fn length(size: f32) -> Length {
    if size > 0.0 { Length::Px(size) } else { Length::Content }
}

pub(crate) fn set_gap(world: &mut World, element: Entity, across: f32, down: f32) {
    edit(world, element, "set_gap", |e| {
        match &mut e.kind {
            ElementKind::HorizontalBox { gap } => *gap = across,
            ElementKind::VerticalBox { gap } | ElementKind::ScrollBox { gap } => *gap = down,
            ElementKind::Grid { gap, .. } => *gap = [across, down],
            _ => return false,
        }
        true
    });
}

pub(crate) fn set_columns(world: &mut World, element: Entity, count: u32) {
    edit(world, element, "set_columns", |e| match &mut e.kind {
        ElementKind::Grid { columns, .. } => {
            *columns = count.clamp(1, u16::MAX as u32) as u16;
            true
        }
        _ => false,
    });
}

pub(crate) fn set_font(world: &mut World, element: Entity, font: &str, size: f32) {
    edit(world, element, "set_font", |e| match &mut e.kind {
        ElementKind::Text(look) => {
            look.font = font.to_owned();
            if size > 0.0 {
                look.size = size;
            }
            true
        }
        _ => false,
    });
}

pub(crate) fn set_shadow(world: &mut World, element: Entity, x: f32, y: f32, colour: Color) {
    let c = rgba(colour);
    edit(world, element, "set_shadow", |e| match &mut e.kind {
        ElementKind::Text(look) => {
            look.shadow = (c[3] > 0.0).then_some(Shadow { offset: [x, y], colour: c });
            true
        }
        _ => false,
    });
}

/// `owner`'s `callback` (none for C++) is called when `button` is clicked,
/// instead of any it had for it. False if `button` isn't a button made from code.
pub(crate) fn bind_click(world: &mut World, button: Entity, owner: Entity, callback: Option<Callback>) -> bool {
    let is_button = world.get::<WidgetElement>(button).is_some_and(|e| matches!(e.0.kind, ElementKind::Button(_)));
    if !is_button {
        warn!("widgets.on_clicked: that isn't a button made with widgets.add");
        return false;
    }
    let mut clicks = world.get_resource_or_init::<WidgetClicks>();
    clicks.0.retain(|b| !(b.button == button && b.owner == owner));
    clicks.0.push(Binding { button, owner, callback });
    true
}

/// Calls what each clicked button was given, in the actors that gave it.
fn tell_clicks(world: &mut World, mut cursor: Local<EventCursor<WidgetEvent>>) {
    let Some(events) = world.get_resource::<Events<WidgetEvent>>() else { return };
    let clicked: Vec<Entity> =
        cursor.read(events).filter(|e| e.says == WidgetSays::Clicked).filter_map(|e| e.element).collect();
    for button in clicked {
        let calls: Vec<(Entity, Option<Callback>)> = world
            .resource::<WidgetClicks>()
            .0
            .iter()
            .filter(|b| b.button == button)
            .map(|b| (b.owner, b.callback.clone()))
            .collect();
        for (owner, callback) in calls {
            call_actor(world, owner, Call::Clicked(button, callback.as_deref()));
        }
    }
}

/// Draws each root where it belongs, once that's there, again when the camera
/// drawing that place changes, and when anything in the root changed: a screen
/// root on the screen (at the screen's own size whatever the render scale, in
/// pixels of a 480-line picture), a panel's on its panel (in the panel's own
/// pixels, as Unreal lays a widget component out at its draw size), a camera's
/// over its picture (in pixels of a 480-line picture). A root whose object went
/// goes with it.
#[allow(clippy::type_complexity)]
fn show_roots(
    mut commands: Commands,
    screens: Query<Entity, With<Ps2ScreenCamera>>,
    roots: Query<(Entity, Option<&ShownWidget>, Option<&PanelRoot>, Option<&CameraRoot>), (With<WidgetElement>, Without<ElementOf>)>,
    objects: Query<Option<&Children>, With<LevelObject>>,
    panels: Query<&WidgetPanel>,
    lenses: Query<(), With<Lens>>,
    changed: Query<Entity, Changed<WidgetElement>>,
    parents: Query<&ElementOf>,
    elements: Query<(&WidgetElement, Option<&ElementChildren>)>,
) {
    let mut dirty = HashSet::new();
    for mut element in &changed {
        while let Ok(parent) = parents.get(element) {
            element = parent.0;
        }
        dirty.insert(element);
    }
    let screen = screens.iter().next();
    // The camera drawing an object's panel or picture, and its design height.
    let part_of = |object: Entity, design: &dyn Fn(Entity) -> Option<f32>| -> Result<Option<(Entity, f32)>, ()> {
        let children = objects.get(object).map_err(|_| ())?;
        Ok(children.into_iter().flatten().find_map(|c| design(*c).map(|height| (*c, height))))
    };
    for (root, shown, panel, camera) in &roots {
        let place = match (panel, camera) {
            (Some(panel), _) => part_of(panel.0, &|c| panels.get(c).ok().map(|p| p.settings.picture().y as f32)),
            (_, Some(camera)) => part_of(camera.0, &|c| lenses.contains(c).then_some(480.0)),
            _ => Ok(screen.map(|s| (s, 480.0))),
        };
        let Ok(place) = place else {
            commands.entity(root).despawn();
            continue;
        };
        let Some((camera, design_height)) = place else { continue };
        if !dirty.contains(&root) && shown.is_some_and(|s| s.camera == camera) {
            continue;
        }
        let widget = Widget { design_height, root: gather(root, &elements), animations: Vec::new() };
        commands.entity(root).insert(ShownWidget { widget, camera });
    }
}

/// The element and everything in it, as a widget file would have it.
fn gather(element: Entity, elements: &Query<(&WidgetElement, Option<&ElementChildren>)>) -> Element {
    let Ok((held, children)) = elements.get(element) else { return Element::default() };
    let mut gathered = held.0.clone();
    gathered.handle = Some(element);
    gathered.children = children.map(|c| c.0.iter().map(|child| gather(*child, elements)).collect()).unwrap_or_default();
    gathered
}

/// Play stopped: everything made from code goes.
fn remove_all(
    mut commands: Commands,
    roots: Query<Entity, (With<WidgetElement>, Without<ElementOf>)>,
    mut clicks: ResMut<WidgetClicks>,
) {
    for root in &roots {
        commands.entity(root).despawn();
    }
    clicks.0.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        actor::{Actor, ActorAppExt, ActorData},
        level::{spawn_object, LevelObjectData, ObjectKind},
        testing::{run, stop, test_app_with},
        widget::WidgetPlugin,
    };
    use bevy::{
        asset::RenderAssetUsages,
        render::{
            camera::RenderTarget,
            render_resource::{Extent3d, TextureDimension, TextureFormat},
        },
    };
    use serde::{Deserialize, Serialize};

    fn picture(app: &mut App, width: u32, height: u32) -> RenderTarget {
        let size = Extent3d { width, height, depth_or_array_layers: 1 };
        let picture = Image::new_fill(size, TextureDimension::D2, &[0; 4], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
        RenderTarget::Image(app.world_mut().resource_mut::<Assets<Image>>().add(picture).into())
    }

    /// The player's 3D picture at a render scale of 0.4, and the screen at 1920 x 1080.
    fn screen(app: &mut App) -> Entity {
        let target = picture(app, 768, 432);
        app.world_mut().spawn((crate::player::PlayerCamera, crate::render::Ps2Camera, Camera { target, ..default() }));
        let target = picture(app, 1920, 1080);
        app.world_mut().spawn((Ps2ScreenCamera, Camera { target, order: 5, ..default() })).id()
    }

    /// The node drawing `element`, if it's drawn.
    fn node(app: &mut App, element: Entity) -> Option<Entity> {
        let mut parts = app.world_mut().query::<(Entity, &WidgetPart)>();
        parts.iter(app.world()).find(|(_, p)| p.element == Some(element)).map(|(e, _)| e)
    }

    fn words(app: &App, node: Entity) -> String {
        app.world().get::<Text>(node).map(|t| t.0.clone()).unwrap_or_default()
    }

    #[test]
    fn elements_made_from_code_are_drawn_and_changed() {
        let mut app = test_app_with(60.0, WidgetPlugin);
        let world = app.world_mut();
        let root = create_on_screen(world, 3);
        let prompt = add(world, root, WidgetType::Text, "Prompt").unwrap();
        set_text(world, prompt, "[E] Open");
        let column = add(world, root, WidgetType::Column, "Menu").unwrap();
        let bar = add(world, column, WidgetType::ProgressBar, "Battery").unwrap();
        assert_eq!(add(world, prompt, WidgetType::Text, "Inside"), None, "text holds nothing");
        assert_eq!(add(world, Entity::PLACEHOLDER, WidgetType::Text, "Lost"), None);
        assert_eq!(find(world, root, "Battery"), Some(bar));
        assert_eq!(find(world, column, "Prompt"), None, "only under it");
        app.update();
        assert!(node(&mut app, prompt).is_none(), "no screen yet");

        let camera = screen(&mut app);
        app.update();
        assert_eq!(app.world().get::<ShownWidget>(root).map(|s| s.camera), Some(camera));
        let drawn = app.world().get::<super::super::WidgetRoot>(root).map(|r| r.height);
        assert_eq!(drawn, Some(1080), "at the screen's own size, not the 3D picture's 432 lines");
        assert_eq!(app.world().get::<GlobalZIndex>(root), Some(&GlobalZIndex(3)));
        let text = node(&mut app, prompt).expect("drawn");
        assert_eq!(words(&app, text), "[E] Open");

        // Text, visibility and a bar's value change in place.
        set_text(app.world_mut(), prompt, "[E] Close");
        set_visible(app.world_mut(), column, false);
        set_progress(app.world_mut(), bar, 0.25);
        app.update();
        assert_eq!(node(&mut app, prompt), Some(text), "not drawn again");
        assert_eq!(words(&app, text), "[E] Close");
        let menu = node(&mut app, column).unwrap();
        assert_eq!(app.world().get::<Visibility>(menu), Some(&Visibility::Hidden));
        let mut fills = app.world_mut().query_filtered::<&Node, With<ProgressFill>>();
        assert_eq!(fills.single(app.world()).unwrap().width, Val::Percent(25.0));
        let copy = &app.world().get::<ShownWidget>(root).unwrap().widget;
        assert_eq!(copy.find("Prompt").and_then(|p| copy.get(&p)).map(|e| &e.kind), Some(&ElementKind::Text(TextLook::new("[E] Close"))));

        // Where it goes: drawn again, still with its text.
        set_layout(app.world_mut(), prompt, "set_anchor", |l| l.anchor = Anchor::Centre);
        set_layout(app.world_mut(), prompt, "set_position", |l| l.offset = [0.0, 56.0]);
        set_shadow(app.world_mut(), prompt, 2.0, 2.0, Color::BLACK);
        app.update();
        let moved = node(&mut app, prompt).unwrap();
        assert_ne!(moved, text, "drawn again");
        assert_eq!(words(&app, moved), "[E] Close");
        assert!(app.world().get::<TextShadow>(moved).is_some());

        // Nothing changed, nothing drawn again.
        set_text(app.world_mut(), prompt, "[E] Close");
        set_layout(app.world_mut(), prompt, "set_anchor", |l| l.anchor = Anchor::Centre);
        app.update();
        assert_eq!(node(&mut app, prompt), Some(moved));

        // Removed with what's in it; Stop takes the rest.
        remove(app.world_mut(), column);
        app.update();
        assert!(app.world().get_entity(bar).is_err());
        assert!(node(&mut app, prompt).is_some() && node(&mut app, column).is_none());
        stop(&mut app);
        assert!(app.world().get_entity(root).is_err() && app.world().get_entity(prompt).is_err());
    }

    #[test]
    fn roots_on_panels_and_cameras_are_drawn_on_their_pictures() {
        use crate::{cctv::CctvPlugin, widget::{PlacedWidget, WidgetRoot}};
        let mut app = test_app_with(60.0, (WidgetPlugin, CctvPlugin));
        let settings = PlacedWidget { size: [1.0, 0.5], lines: 120, ..default() };
        let panel = spawn_object(app.world_mut(), &LevelObjectData::new("Sign", Transform::IDENTITY, ObjectKind::Panel(settings)));
        let kind = ObjectKind::Camera(crate::cctv::SecurityCamera::default());
        let camera = spawn_object(app.world_mut(), &LevelObjectData::new("Cam", Transform::IDENTITY, kind));
        let world = app.world_mut();
        assert_eq!(create_on_panel(world, camera), None, "not a panel");
        assert_eq!(create_on_camera(world, panel), None, "not a camera");
        let on_panel = create_on_panel(world, panel).unwrap();
        let label = add(world, on_panel, WidgetType::Text, "Label").unwrap();
        set_text(world, label, "OPEN");
        let on_camera = create_on_camera(world, camera).unwrap();
        add(world, on_camera, WidgetType::Text, "Rec").unwrap();
        app.update();
        app.update();

        let child = |app: &App, of: Entity, wanted: fn(&App, Entity) -> bool| {
            app.world().get::<Children>(of).unwrap().iter().find(|c| wanted(app, *c)).unwrap()
        };
        let panel_camera = child(&app, panel, |app, c| app.world().get::<super::super::WidgetPanel>(c).is_some());
        let lens = child(&app, camera, |app, c| app.world().get::<Lens>(c).is_some());
        let shown = |app: &App, root: Entity| app.world().get::<ShownWidget>(root).map(|s| (s.camera, s.widget.design_height));
        assert_eq!(shown(&app, on_panel), Some((panel_camera, 120.0)), "in the panel's own pixels");
        assert_eq!(shown(&app, on_camera), Some((lens, 480.0)));
        assert_eq!(app.world().get::<WidgetRoot>(on_panel).map(|r| r.height), Some(120));
        assert_eq!(app.world().get::<WidgetRoot>(on_camera).map(|r| r.height), Some(144), "the camera's picture");
        let text = node(&mut app, label).expect("drawn");
        assert_eq!(words(&app, text), "OPEN");

        // The panel built again (another sharpness): drawn on the new one.
        let sharper = PlacedWidget { size: [1.0, 0.5], lines: 200, ..default() };
        app.world_mut().entity_mut(panel).insert(LevelObject(ObjectKind::Panel(sharper)));
        app.update();
        app.update();
        let new_camera = child(&app, panel, |app, c| app.world().get::<super::super::WidgetPanel>(c).is_some());
        assert_ne!(new_camera, panel_camera);
        assert_eq!(shown(&app, on_panel), Some((new_camera, 200.0)));

        // It goes with its panel; Stop takes the rest.
        app.world_mut().entity_mut(panel).despawn();
        app.update();
        assert!(app.world().get_entity(on_panel).is_err() && app.world().get_entity(label).is_err());
        stop(&mut app);
        assert!(app.world().get_entity(on_camera).is_err());
    }

    /// Makes a button when it begins, and counts its clicks.
    #[derive(Component, Default, Serialize, Deserialize)]
    #[serde(default)]
    struct Menu {
        #[serde(skip)]
        button: Option<Entity>,
        #[serde(skip)]
        clicks: Vec<Entity>,
    }

    impl Actor for Menu {
        const TICKS: bool = false;
        fn on_begin(&mut self, ctx: &mut ActorContext) {
            let root = ctx.widgets().create_on_screen(0);
            let button = ctx.widgets().add(root, WidgetType::Button, "Ok").unwrap();
            ctx.widgets().on_clicked(button, Self::clicked);
            self.button = Some(button);
        }
    }

    impl Menu {
        fn clicked(&mut self, _ctx: &mut ActorContext, button: Entity) {
            self.clicks.push(button);
        }
    }

    #[test]
    fn buttons_call_the_actor_that_made_them() {
        let mut app = test_app_with(60.0, (WidgetPlugin, |app: &mut App| {
            app.add_actor::<Menu>();
        }));
        let data = LevelObjectData::new("Menu", Transform::IDENTITY, ObjectKind::Empty).with_actor(ActorData::new("Menu"));
        let menu = spawn_object(app.world_mut(), &data);
        run(&mut app, 0.1);
        let button = app.world().get::<Menu>(menu).unwrap().button.unwrap();
        let click = |app: &mut App, element: Option<Entity>| {
            let says = WidgetSays::Clicked;
            app.world_mut().send_event(WidgetEvent { widget: Entity::PLACEHOLDER, part: "Ok".into(), says, element });
            app.update();
        };
        click(&mut app, Some(button));
        click(&mut app, None); // a widget file's button: not this one's
        assert_eq!(app.world().get::<Menu>(menu).unwrap().clicks, [button]);

        // Only buttons can be clicked.
        let text = add(app.world_mut(), button, WidgetType::Text, "Label").unwrap();
        assert!(!bind_click(app.world_mut(), text, menu, None));

        // Removed: no more calls.
        remove(app.world_mut(), button);
        app.update();
        assert!(app.world().resource::<WidgetClicks>().0.is_empty());
        stop(&mut app);
    }
}
