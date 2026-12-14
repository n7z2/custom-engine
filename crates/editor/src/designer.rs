//! The widget designer: a window to make and change `.widget.ron` files, like
//! Unreal's UMG Designer. The palette and the hierarchy are on the left, the widget
//! at the game's resolution in the middle, and Details for the chosen element on
//! the right.
//!
//! Open a widget by double-clicking it in the Content Browser, or with
//! `--design widgets/hud.widget.ron` (and `--design-select Clock` to choose one
//! of its elements). The preview is drawn by the engine (`ShownWidget`) on a
//! camera of its own.

use bevy::{
    asset::RenderAssetUsages,
    core_pipeline::tonemapping::Tonemapping,
    image::ImageSampler,
    prelude::*,
    render::{
        camera::RenderTarget,
        render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
    },
};
use bevy_egui::{egui, EguiContexts};
use ps2_engine::{
    prelude::Ps2RenderTarget,
    widget::{
        Align, Anchor, Change, Ease, Element, ElementKind, Layout, Length, ShownWidget, TextLook, Track, Widget,
        WidgetAnimation, WidgetPart, WidgetPlayer, WIDGET_EXTENSION,
    },
};

use crate::{
    content::{file_name, kind_of, ContentKind, DraggedAsset},
    theme::{self, icons, Row},
    ui::{assets_root, EditorHidden, EditorState, ViewportTexture},
};

#[derive(Resource)]
pub struct Designer {
    design: Option<Design>,
    /// From `--design`, opened once the editor is ready.
    pending: Option<String>,
    /// From `--design-select`.
    select_name: Option<String>,
}

impl Default for Designer {
    fn default() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
        Self { design: None, pending: after("--design"), select_name: after("--design-select") }
    }
}

/// The widget being designed.
struct Design {
    /// In `assets/`.
    path: String,
    widget: Widget,
    selected: Option<Vec<usize>>,
    undo: Vec<Widget>,
    redo: Vec<Widget>,
    unsaved: bool,
    /// A drag or some typing is going on: its changes are one step to undo.
    gesture: bool,
    /// Undo (`false`) or redo (`true`), after this frame's changes are kept.
    step: Option<bool>,
    /// The preview picture's size.
    size: UVec2,
    /// The level's picture behind the widget, or plain grey.
    over_level: bool,
    /// Asking whether to save before closing.
    closing: bool,
    preview: Preview,
    /// The animation shown in the Animations section.
    animation: Option<usize>,
    /// The animations playing in the preview.
    playing: Vec<String>,
    /// Play (`true`) or stop an animation in the preview.
    play: Option<(String, bool)>,
}

/// What draws the preview: a camera with only the widget on it.
struct Preview {
    camera: Entity,
    shown: Entity,
    image: Handle<Image>,
    texture: egui::TextureId,
}

impl Preview {
    fn spawn(commands: &mut Commands, images: &mut Assets<Image>, contexts: &mut EguiContexts, widget: &Widget, size: UVec2) -> Self {
        let extent = Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 };
        let mut image =
            Image::new_fill(extent, TextureDimension::D2, &[0; 4], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
        image.texture_descriptor.usage =
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
        image.sampler = ImageSampler::nearest();
        let image = images.add(image);
        let camera = commands
            .spawn((
                Name::new("Widget Designer Camera"),
                Camera2d,
                Camera {
                    target: RenderTarget::Image(image.clone().into()),
                    clear_color: ClearColorConfig::Custom(Color::NONE),
                    order: -5,
                    ..default()
                },
                Msaa::Off,
                Tonemapping::None,
                EditorHidden,
            ))
            .id();
        let shown = commands
            .spawn((Name::new("Widget Designer Preview"), ShownWidget { widget: widget.clone(), camera }, EditorHidden))
            .id();
        let texture = contexts.add_image(image.clone_weak());
        Self { camera, shown, image, texture }
    }

    fn remove(self, commands: &mut Commands, images: &mut Assets<Image>, contexts: &mut EguiContexts) {
        commands.entity(self.shown).despawn();
        commands.entity(self.camera).despawn();
        contexts.remove_image(&self.image);
        images.remove(&self.image);
    }
}

/// Something dragged in the designer.
#[derive(Clone, Debug, PartialEq)]
enum Drag {
    /// An element of the widget, moved.
    Element(Vec<usize>),
    /// From the palette: the kind's place in [`ElementKind::every_kind`].
    New(usize),
}

/// Where a part of the shown widget is, in pixels of the preview picture.
struct PartRect {
    path: Vec<usize>,
    rect: Rect,
    stack: u32,
}

/// The game's screen, an older console's, and a small security camera's picture.
fn sizes(game: UVec2) -> [(String, UVec2); 3] {
    [
        (format!("Game {} × {}", game.x, game.y), game),
        ("640 × 448".into(), UVec2::new(640, 448)),
        ("Camera 192 × 144".into(), UVec2::new(192, 144)),
    ]
}

#[allow(clippy::too_many_arguments)]
pub fn ui_designer(
    mut contexts: EguiContexts,
    mut designer: ResMut<Designer>,
    mut state: ResMut<EditorState>,
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    viewport: Res<ViewportTexture>,
    target: Res<Ps2RenderTarget>,
    parts: Query<(Entity, &WidgetPart, &ComputedNode, &GlobalTransform, Option<&InheritedVisibility>)>,
    parents: Query<&ChildOf>,
    mut shown: Query<&mut ShownWidget>,
    mut players: Query<&mut WidgetPlayer>,
) {
    let designer = &mut *designer;
    if let Some(path) = state.open_widget.take().or_else(|| designer.pending.take()) {
        open(designer, path, &mut state, &mut commands, &mut images, &mut contexts, target.screen_size());
    }
    state.designing = designer.design.is_some();
    let Some(design) = designer.design.as_mut() else { return };
    let Some(ctx) = contexts.try_ctx_mut().cloned() else { return };

    // Where the preview's parts were laid out.
    let root_of = |mut entity: Entity| {
        while let Ok(parent) = parents.get(entity) {
            entity = parent.parent();
        }
        entity
    };
    let rects: Vec<PartRect> = parts
        .iter()
        .filter(|(entity, _, _, _, shown)| shown.is_none_or(|v| v.get()) && root_of(*entity) == design.preview.shown)
        .map(|(_, part, node, at, _)| PartRect {
            // Parts of a widget shown inside this one count as the element showing it.
            path: known(&design.widget, &part.path),
            rect: Rect::from_center_size(at.translation().truncate(), node.size()),
            stack: node.stack_index,
        })
        .collect();

    design.playing = match players.get(design.preview.shown) {
        Ok(player) => design.widget.animations.iter().map(|a| a.name.clone()).filter(|n| player.is_playing(n)).collect(),
        Err(_) => Vec::new(),
    };
    let mut files = state.content.files_of(ContentKind::Widget);
    files.retain(|path| *path != design.path);
    let before = design.widget.clone();
    let mut keep_open = true;
    let title = format!("{}  {}{}", icons::LAYOUT, file_name(&design.path), if design.unsaved { " *" } else { "" });
    egui::Window::new(title)
        .id(egui::Id::new("widget_designer"))
        .default_size([1180.0, 660.0])
        .collapsible(false)
        .open(&mut keep_open)
        .show(&ctx, |ui| {
            toolbar(ui, design, target.screen_size(), &mut state.status);
            ui.separator();
            egui::SidePanel::left("designer_left").default_width(230.0).show_inside(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("designer_left_scroll").show(ui, |ui| {
                    palette(ui, design);
                    hierarchy(ui, design);
                });
            });
            egui::SidePanel::right("designer_right").default_width(310.0).show_inside(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("designer_right_scroll").show(ui, |ui| {
                    details(ui, design, &files);
                    animations(ui, design);
                });
            });
            egui::CentralPanel::default().show_inside(ui, |ui| preview(ui, design, &rects, viewport.0));
        });

    // Keys, unless they're typing into a field.
    if !ctx.wants_keyboard_input() {
        let key = |modifiers, key| ctx.input_mut(|i| i.consume_key(modifiers, key));
        if key(egui::Modifiers::COMMAND, egui::Key::S) {
            state.status = save(design);
        }
        if key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z) || key(egui::Modifiers::COMMAND, egui::Key::Y) {
            design.step = Some(true);
        } else if key(egui::Modifiers::COMMAND, egui::Key::Z) {
            design.step = Some(false);
        }
        if let Some(path) = design.selected.clone() {
            if key(egui::Modifiers::NONE, egui::Key::Delete) {
                remove(design, &path);
            }
            if key(egui::Modifiers::COMMAND, egui::Key::D) {
                duplicate(design, &path);
            }
        }
    }

    // Changes made this frame are one step to undo, or part of the one going on.
    if design.widget != before {
        if !design.gesture {
            design.undo.push(before);
            design.redo.clear();
        }
        design.gesture = true;
        design.unsaved = true;
    }
    if !ctx.input(|i| i.pointer.any_down()) && !ctx.wants_keyboard_input() {
        design.gesture = false;
    }
    if let Some(redo) = design.step.take() {
        let (from, to) = if redo { (&mut design.redo, &mut design.undo) } else { (&mut design.undo, &mut design.redo) };
        if let Some(widget) = from.pop() {
            to.push(std::mem::replace(&mut design.widget, widget));
            design.unsaved = true;
            design.selected = design.selected.take().filter(|path| design.widget.get(path).is_some());
        }
    }

    if let (Some((name, on)), Ok(mut player)) = (design.play.take(), players.get_mut(design.preview.shown)) {
        if on { player.play(&name) } else { player.stop(&name) }
    }

    // The preview follows.
    if let Ok(mut shown) = shown.get_mut(design.preview.shown) {
        if shown.widget != design.widget {
            shown.widget = design.widget.clone();
        }
    }
    if let Some(image) = images.get(&design.preview.image) {
        if image.size() != design.size {
            let size = Extent3d { width: design.size.x, height: design.size.y, depth_or_array_layers: 1 };
            images.get_mut(&design.preview.image).unwrap().resize(size);
        }
    }

    // Closing, after asking about unsaved changes.
    let mut close = !keep_open && !design.unsaved;
    if !keep_open && design.unsaved {
        design.closing = true;
    }
    if design.closing {
        egui::Window::new("Save the widget?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(&ctx, |ui| {
                ui.label(format!("{} has changes that aren't saved.", file_name(&design.path)));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(format!("{}  Save", icons::FLOPPY_DISK)).clicked() {
                        state.status = save(design);
                        close = !design.unsaved;
                    }
                    if ui.button("Don't save").clicked() {
                        close = true;
                    }
                    if ui.button("Cancel").clicked() {
                        design.closing = false;
                    }
                });
            });
    }
    if close {
        if let Some(design) = designer.design.take() {
            design.preview.remove(&mut commands, &mut images, &mut contexts);
        }
        state.designing = false;
    }
}

fn open(
    designer: &mut Designer,
    path: String,
    state: &mut EditorState,
    commands: &mut Commands,
    images: &mut Assets<Image>,
    contexts: &mut EguiContexts,
    size: UVec2,
) {
    if let Some(design) = &designer.design {
        if design.path == path {
            return;
        }
        if design.unsaved {
            state.status = format!("Save or close {} first", file_name(&design.path));
            return;
        }
    }
    let widget = match Widget::load(&assets_root().join(&path)) {
        Ok(widget) => widget,
        Err(e) => {
            state.status = format!("Can't open the widget: {e}");
            return;
        }
    };
    if let Some(old) = designer.design.take() {
        old.preview.remove(commands, images, contexts);
    }
    let preview = Preview::spawn(commands, images, contexts, &widget, size);
    let widget_has_none = widget.animations.is_empty();
    let selected = designer.select_name.take().and_then(|name| widget.find(&name));
    designer.design = Some(Design {
        path,
        widget,
        selected,
        undo: Vec::new(),
        redo: Vec::new(),
        unsaved: false,
        gesture: false,
        step: None,
        size,
        over_level: true,
        closing: false,
        preview,
        animation: (!widget_has_none).then_some(0),
        playing: Vec::new(),
        play: None,
    });
}

fn save(design: &mut Design) -> String {
    match design.widget.save(&assets_root().join(&design.path)) {
        Ok(()) => {
            design.unsaved = false;
            format!("Saved {}", design.path)
        }
        Err(e) => format!("Save failed: {e}"),
    }
}

fn remove(design: &mut Design, path: &[usize]) {
    if design.widget.remove(path).is_some() {
        design.selected = path.split_last().map(|(_, parent)| parent.to_vec());
    }
}

fn duplicate(design: &mut Design, path: &[usize]) {
    let Some((&index, parent)) = path.split_last() else { return };
    let Some(mut copy) = design.widget.get(path).cloned() else { return };
    copy.name = design.widget.unique_name(&copy.name);
    if let Some(new) = design.widget.insert(parent, index + 1, copy) {
        design.selected = Some(new);
    }
}

/// Where something dropped on the element at `onto` goes: into it, last, if it
/// holds children; else just before it.
fn destination(widget: &Widget, onto: &[usize]) -> Option<(Vec<usize>, usize)> {
    let element = widget.get(onto)?;
    if element.kind.holds_children() {
        return Some((onto.to_vec(), element.children.len()));
    }
    let (&index, parent) = onto.split_last()?;
    Some((parent.to_vec(), index))
}

/// The longest start of `path` that is an element of `widget`.
fn known(widget: &Widget, path: &[usize]) -> Vec<usize> {
    let mut path = path.to_vec();
    while widget.get(&path).is_none() {
        path.pop();
    }
    path
}

/// An element showing the widget file at `path`, named after it.
fn widget_element(widget: &Widget, path: &str) -> Element {
    let name = file_name(path).strip_suffix(&format!(".{WIDGET_EXTENSION}")).unwrap_or(file_name(path));
    let name: String = name.split(|c: char| !c.is_alphanumeric()).map(capitalised).collect();
    Element::new(&widget.unique_name(&name), ElementKind::Widget { path: path.into() }).with_layout(Layout::sized(100.0, 60.0))
}

fn capitalised(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// A widget file from the Content Browser, if it can go into this one.
fn droppable(design: &Design, asset: &DraggedAsset) -> Option<String> {
    (kind_of(&asset.0) == ContentKind::Widget && asset.0 != design.path).then(|| asset.0.clone())
}

/// Puts an element showing the widget at `path` at `place`.
fn drop_file(design: &mut Design, path: &str, (parent, index): (Vec<usize>, usize)) {
    let element = widget_element(&design.widget, path);
    if let Some(placed) = design.widget.insert(&parent, index, element) {
        design.selected = Some(placed);
    }
}

/// A new element of the palette's `kind`, named after it.
fn new_element(widget: &Widget, kind: usize) -> Option<Element> {
    let kind = ElementKind::every_kind().into_iter().nth(kind)?;
    let name = widget.unique_name(&kind.label().replace(' ', ""));
    Some(Element::new(&name, kind))
}

/// Puts `drag` at `place`, and chooses what ends up there.
fn drop(design: &mut Design, drag: &Drag, (parent, index): (Vec<usize>, usize)) {
    let placed = match drag {
        Drag::Element(from) => design.widget.move_to(from, &parent, index),
        Drag::New(kind) => new_element(&design.widget, *kind).and_then(|e| design.widget.insert(&parent, index, e)),
    };
    if placed.is_some() {
        design.selected = placed;
    }
}

// ---------------------------------------------------------------------------
// Panels
// ---------------------------------------------------------------------------

fn toolbar(ui: &mut egui::Ui, design: &mut Design, game: UVec2, status: &mut String) {
    ui.horizontal(|ui| {
        if ui.button(format!("{}  Save", icons::FLOPPY_DISK)).on_hover_text("Ctrl+S").clicked() {
            *status = save(design);
        }
        let undo = egui::Button::new(icons::ARROW_COUNTER_CLOCKWISE);
        if ui.add_enabled(!design.undo.is_empty(), undo).on_hover_text("Undo (Ctrl+Z)").clicked() {
            design.step = Some(false);
        }
        let redo = egui::Button::new(icons::ARROW_CLOCKWISE);
        if ui.add_enabled(!design.redo.is_empty(), redo).on_hover_text("Redo (Ctrl+Y)").clicked() {
            design.step = Some(true);
        }
        ui.separator();
        ui.label("Preview at");
        let sizes = sizes(game);
        let shown = sizes.iter().find(|(_, s)| *s == design.size).map_or("Other".into(), |(name, _)| name.clone());
        egui::ComboBox::from_id_salt("designer_size").selected_text(shown).show_ui(ui, |ui| {
            for (name, size) in sizes {
                ui.selectable_value(&mut design.size, size, name);
            }
        });
        let hint = "Show the level's picture behind the widget";
        if theme::toggle(ui, design.over_level, format!("{}  Over the level", icons::IMAGE_SQUARE), hint).clicked() {
            design.over_level = !design.over_level;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(&design.path).color(theme::TEXT_DIM));
        });
    });
}

fn icon_of(kind: &ElementKind) -> &'static str {
    match kind {
        ElementKind::Canvas => icons::FRAME_CORNERS,
        ElementKind::HorizontalBox { .. } => icons::COLUMNS,
        ElementKind::VerticalBox { .. } => icons::ROWS,
        ElementKind::Overlay => icons::STACK,
        ElementKind::Grid { .. } => icons::GRID_FOUR,
        ElementKind::ScrollBox { .. } => icons::SCROLL,
        ElementKind::Text(_) => icons::TEXT_T,
        ElementKind::Image { .. } => icons::IMAGE_SQUARE,
        ElementKind::Border { .. } => icons::SQUARE,
        ElementKind::Spacer => icons::ARROWS_OUT_LINE_HORIZONTAL,
        ElementKind::ProgressBar { .. } => icons::BATTERY_HIGH,
        ElementKind::Button(_) => icons::CURSOR_CLICK,
        ElementKind::CheckBox(_) => icons::CHECK_SQUARE,
        ElementKind::Slider(_) => icons::SLIDERS_HORIZONTAL,
        ElementKind::TextBox(_) => icons::TEXTBOX,
        ElementKind::Widget { .. } => icons::LAYOUT,
    }
}

fn colour_of(kind: &ElementKind) -> egui::Color32 {
    match kind {
        ElementKind::Widget { .. } => theme::kind::EFFECT,
        ElementKind::Button(_) | ElementKind::CheckBox(_) | ElementKind::Slider(_) | ElementKind::TextBox(_) => theme::ACCENT,
        k if k.holds_children() && !matches!(k, ElementKind::Border { .. } | ElementKind::Image { .. } | ElementKind::ProgressBar { .. } | ElementKind::Spacer) => {
            theme::kind::FOLDER
        }
        _ => theme::TEXT,
    }
}

fn palette(ui: &mut egui::Ui, design: &mut Design) {
    theme::section(ui, "Palette", |ui| {
        let hint = "Click to add, or drag into the hierarchy or the picture. Widgets from the Content Browser can be dragged in too.";
        ui.label(egui::RichText::new(hint).color(theme::TEXT_DIM).size(11.0));
        egui::Grid::new("designer_palette").num_columns(2).spacing([4.0, 2.0]).show(ui, |ui| {
            for (i, kind) in ElementKind::every_kind().iter().enumerate() {
                let text = egui::RichText::new(format!("{}  {}", icon_of(kind), kind.label())).color(theme::TEXT);
                let response = ui.add(egui::Button::new(text).frame(false).sense(egui::Sense::click_and_drag()));
                response.dnd_set_drag_payload(Drag::New(i));
                if response.dragged() {
                    theme::drag_label(ui, icon_of(kind), kind.label());
                }
                if response.clicked() {
                    // Into the chosen element, or after it.
                    let place = match design.selected.as_deref() {
                        Some(path) => match design.widget.get(path) {
                            Some(e) if e.kind.holds_children() => Some((path.to_vec(), e.children.len())),
                            _ => path.split_last().map(|(&i, parent)| (parent.to_vec(), i + 1)),
                        },
                        None => Some((Vec::new(), design.widget.root.children.len())),
                    };
                    if let Some(place) = place {
                        drop(design, &Drag::New(i), place);
                    }
                }
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    });
}

fn hierarchy(ui: &mut egui::Ui, design: &mut Design) {
    // Each element, parents first.
    fn walk(element: &Element, path: &mut Vec<usize>, out: &mut Vec<(Vec<usize>, usize)>) {
        out.push((path.clone(), path.len()));
        for (i, child) in element.children.iter().enumerate() {
            path.push(i);
            walk(child, path, out);
            path.pop();
        }
    }
    let mut rows = Vec::new();
    walk(&design.widget.root, &mut Vec::new(), &mut rows);

    enum Then {
        Select(Vec<usize>),
        Drop(Drag, Vec<usize>),
        DropFile(String, Vec<usize>),
        Remove(Vec<usize>),
        Duplicate(Vec<usize>),
    }
    let mut then = None;
    theme::section(ui, "Hierarchy", |ui| {
        for (path, depth) in rows {
            let Some(element) = design.widget.get(&path) else { continue };
            let text = if element.name.is_empty() { element.kind.label() } else { element.name.as_str() };
            let row = Row {
                depth,
                open: None,
                icon: icon_of(&element.kind),
                color: colour_of(&element.kind),
                text,
                note: element.kind.label(),
                selected: design.selected.as_ref() == Some(&path),
                faded: !element.visible,
                room: 0.0,
            };
            let (response, _) = row.show(ui, egui::Id::new(("designer_row", &path)));
            if response.clicked() || response.secondary_clicked() {
                then = Some(Then::Select(path.clone()));
            }
            if !path.is_empty() {
                response.dnd_set_drag_payload(Drag::Element(path.clone()));
                if response.dragged() {
                    theme::drag_label(ui, icon_of(&element.kind), text);
                }
            }
            let file = response.dnd_hover_payload::<DraggedAsset>().and_then(|a| droppable(design, &a));
            if response.dnd_hover_payload::<Drag>().is_some() || file.is_some() {
                theme::drop_mark(ui, response.rect);
            }
            if let Some(drag) = response.dnd_release_payload::<Drag>() {
                then = Some(Then::Drop((*drag).clone(), path.clone()));
            }
            if let Some(file) = response.dnd_release_payload::<DraggedAsset>().and_then(|a| droppable(design, &a)) {
                then = Some(Then::DropFile(file, path.clone()));
            }
            if !path.is_empty() {
                response.context_menu(|ui| {
                    if ui.button(format!("{}  Duplicate", icons::COPY)).on_hover_text("Ctrl+D").clicked() {
                        then = Some(Then::Duplicate(path.clone()));
                        ui.close_menu();
                    }
                    if ui.button(format!("{}  Delete", icons::TRASH)).on_hover_text("Delete").clicked() {
                        then = Some(Then::Remove(path.clone()));
                        ui.close_menu();
                    }
                });
            }
        }
    });
    match then {
        Some(Then::Select(path)) => design.selected = Some(path),
        Some(Then::Drop(drag, onto)) => {
            if let Some(place) = destination(&design.widget, &onto) {
                drop(design, &drag, place);
            }
        }
        Some(Then::DropFile(file, onto)) => {
            if let Some(place) = destination(&design.widget, &onto) {
                drop_file(design, &file, place);
            }
        }
        Some(Then::Remove(path)) => remove(design, &path),
        Some(Then::Duplicate(path)) => duplicate(design, &path),
        None => {}
    }
}

fn preview(ui: &mut egui::Ui, design: &mut Design, rects: &[PartRect], level: egui::TextureId) {
    let size = design.size.as_vec2();
    let (area, response) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click());
    let scale = (area.width() / size.x).min(area.height() / size.y);
    let picture = egui::Rect::from_center_size(area.center(), egui::vec2(size.x, size.y) * scale);
    let painter = ui.painter_at(area);
    let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    if design.over_level {
        painter.image(level, picture, whole, egui::Color32::WHITE);
    } else {
        painter.rect_filled(picture, 0.0, egui::Color32::from_gray(70));
    }
    painter.image(design.preview.texture, picture, whole, egui::Color32::WHITE);
    painter.text(
        picture.left_bottom() + egui::vec2(6.0, -6.0),
        egui::Align2::LEFT_BOTTOM,
        format!("{} × {}", design.size.x, design.size.y),
        egui::FontId::proportional(11.0),
        egui::Color32::from_white_alpha(140),
    );

    let on_screen = |r: &Rect| {
        egui::Rect::from_min_max(
            picture.min + egui::vec2(r.min.x, r.min.y) * scale,
            picture.min + egui::vec2(r.max.x, r.max.y) * scale,
        )
    };
    // The part on top under the mouse.
    let mouse = response.hover_pos().map(|p| (p - picture.min) / scale).map(|p| Vec2::new(p.x, p.y));
    let under = |holder: bool| {
        rects
            .iter()
            .filter(|part| mouse.is_some_and(|m| part.rect.contains(m)))
            .filter(|part| !holder || design.widget.get(&part.path).is_some_and(|e| e.kind.holds_children()))
            .max_by_key(|part| part.stack)
    };
    if let Some(part) = under(false) {
        painter.rect_stroke(on_screen(&part.rect), 0.0, egui::Stroke::new(1.0_f32, theme::ACCENT.gamma_multiply(0.6)), egui::StrokeKind::Outside);
        if response.clicked() {
            design.selected = Some(part.path.clone());
        }
    } else if response.clicked() {
        design.selected = None;
    }
    if let Some(selected) = &design.selected {
        if let Some(part) = rects.iter().find(|part| &part.path == selected) {
            painter.rect_stroke(on_screen(&part.rect), 0.0, egui::Stroke::new(2.0_f32, theme::ACCENT), egui::StrokeKind::Outside);
        }
    }
    // Dropped on the picture: into what's under the mouse that holds others.
    let file = response.dnd_hover_payload::<DraggedAsset>().and_then(|a| droppable(design, &a));
    if response.dnd_hover_payload::<Drag>().is_some() || file.is_some() {
        theme::drop_mark(ui, picture);
    }
    let onto = under(true).map_or_else(Vec::new, |part| part.path.clone());
    if let Some(drag) = response.dnd_release_payload::<Drag>() {
        if let Some(place) = destination(&design.widget, &onto) {
            drop(design, &drag, place);
        }
    }
    if let Some(file) = response.dnd_release_payload::<DraggedAsset>().and_then(|a| droppable(design, &a)) {
        if let Some(place) = destination(&design.widget, &onto) {
            drop_file(design, &file, place);
        }
    }
}

// ---------------------------------------------------------------------------
// Animations
// ---------------------------------------------------------------------------

/// The names given to the widget's elements, for tracks to change.
fn part_names(widget: &Widget) -> Vec<String> {
    fn walk(element: &Element, out: &mut Vec<String>) {
        if !element.name.is_empty() && !out.contains(&element.name) {
            out.push(element.name.clone());
        }
        element.children.iter().for_each(|child| walk(child, out));
    }
    let mut out = Vec::new();
    walk(&widget.root, &mut out);
    out
}

/// `base`, or with a number after it, such that no animation has that name.
fn unique_animation(widget: &Widget, base: &str) -> String {
    let taken = |name: &str| widget.animations.iter().any(|a| a.name == name);
    std::iter::once(base.to_owned()).chain((2..).map(|n| format!("{base}{n}"))).find(|n| !taken(n)).unwrap_or_default()
}

fn animations(ui: &mut egui::Ui, design: &mut Design) {
    let names = part_names(&design.widget);
    let chosen_part = design.selected.as_ref().and_then(|p| design.widget.get(p)).map(|e| e.name.clone());
    theme::section(ui, "Animations", |ui| {
        if ui.button(format!("{}  New animation", icons::PLUS)).clicked() {
            let name = unique_animation(&design.widget, "Animation");
            design.widget.animations.push(WidgetAnimation { name, ..default() });
            design.animation = Some(design.widget.animations.len() - 1);
        }
        for (i, animation) in design.widget.animations.iter().enumerate() {
            ui.horizontal(|ui| {
                let playing = design.playing.contains(&animation.name);
                let (icon, hint) = if playing { (icons::STOP, "Stop in the preview") } else { (icons::PLAY, "Play in the preview") };
                if theme::icon_button(ui, icon, hint).clicked() {
                    design.play = Some((animation.name.clone(), !playing));
                }
                let note = if animation.autoplay { "  (plays at once)" } else { "" };
                if ui.selectable_label(design.animation == Some(i), format!("{}{note}", animation.name)).clicked() {
                    design.animation = Some(i);
                }
            });
        }
        let Some(animation) = design.animation.and_then(|i| design.widget.animations.get_mut(i)) else { return };
        ui.separator();
        grid(ui, "designer_animation", |ui| {
            text_field(ui, "Name", &mut animation.name, "");
            field(ui, "Length", |ui| {
                ui.add(egui::DragValue::new(&mut animation.length).speed(0.05).range(0.0..=600.0).suffix(" s"));
            });
            field(ui, "Loops", |ui| {
                ui.checkbox(&mut animation.looping, "");
            });
            field(ui, "Plays at once", |ui| {
                ui.checkbox(&mut animation.autoplay, "").on_hover_text("When the widget is shown");
            });
        });
        let mut gone = None;
        for (t, track) in animation.tracks.iter_mut().enumerate() {
            ui.separator();
            grid(ui, &format!("designer_track_{t}"), |ui| track_fields(ui, t, track, &names));
            if ui.button(format!("{}  Remove track", icons::TRASH)).clicked() {
                gone = Some(t);
            }
        }
        if let Some(t) = gone {
            animation.tracks.remove(t);
        }
        ui.separator();
        let mut delete = false;
        ui.horizontal(|ui| {
            if ui.button(format!("{}  Add track", icons::PLUS)).on_hover_text("For the chosen element").clicked() {
                let part = chosen_part.clone().or_else(|| names.first().cloned()).unwrap_or_default();
                animation.tracks.push(Track { part, ..default() });
            }
            delete = ui.button(format!("{}  Delete animation", icons::TRASH)).clicked();
        });
        if delete {
            let i = design.animation.take().unwrap_or_default();
            design.widget.animations.remove(i);
        }
    });
}

fn track_fields(ui: &mut egui::Ui, t: usize, track: &mut Track, names: &[String]) {
    field(ui, "Part", |ui| {
        egui::ComboBox::from_id_salt(("designer_track_part", t)).selected_text(track.part.as_str()).show_ui(ui, |ui| {
            for name in names {
                ui.selectable_value(&mut track.part, name.clone(), name);
            }
        });
    });
    field(ui, "Change", |ui| {
        let mut which = match track.change {
            Change::Blink { .. } => 0,
            Change::Fade { .. } => 1,
            Change::Move { .. } => 2,
        };
        let was = which;
        choose(ui, &format!("designer_track_change_{t}"), &mut which, &[(0, "Blink"), (1, "Fade"), (2, "Move")]);
        if which != was {
            track.change = match which {
                0 => Change::Blink { every: 1.0, shown: 0.5 },
                1 => Change::Fade { from: 1.0, to: 0.0 },
                _ => Change::Move { from: [0.0, 0.0], to: [50.0, 0.0] },
            };
        }
    });
    match &mut track.change {
        Change::Blink { every, shown } => {
            field(ui, "Every", |ui| {
                ui.add(egui::DragValue::new(every).speed(0.05).range(0.01..=60.0).suffix(" s"));
            });
            field(ui, "Shown for", |ui| amount(ui, shown));
        }
        Change::Fade { from, to } => {
            field(ui, "From", |ui| amount(ui, from));
            field(ui, "To", |ui| amount(ui, to));
        }
        Change::Move { from, to } => {
            field(ui, "From", |ui| pair(ui, from));
            field(ui, "To", |ui| pair(ui, to));
        }
    }
    if !matches!(track.change, Change::Blink { .. }) {
        let eases = [(Ease::Linear, "Even"), (Ease::In, "Slow start"), (Ease::Out, "Slow end"), (Ease::InOut, "Slow both")];
        field(ui, "Ease", |ui| choose(ui, &format!("designer_track_ease_{t}"), &mut track.ease, &eases));
    }
}

// ---------------------------------------------------------------------------
// Details
// ---------------------------------------------------------------------------

/// `files`: the widget files that can be shown inside this one.
fn details(ui: &mut egui::Ui, design: &mut Design, files: &[String]) {
    theme::section(ui, "Whole widget", |ui| {
        grid(ui, "designer_widget", |ui| {
            field(ui, "Design height", |ui| {
                ui.add(egui::DragValue::new(&mut design.widget.design_height).range(16.0..=4096.0).suffix(" lines"))
                    .on_hover_text("Sizes are in pixels of a picture this many lines high");
            });
        });
    });
    let Some(path) = design.selected.clone() else {
        ui.label(egui::RichText::new("Choose an element in the hierarchy or the picture.").color(theme::TEXT_DIM));
        return;
    };
    let by_anchor = path
        .split_last()
        .and_then(|(_, parent)| design.widget.get(parent))
        .is_some_and(|parent| parent.kind.places_by_anchor());
    let Some(element) = design.widget.get_mut(&path) else { return };
    theme::section(ui, element.kind.label(), |ui| {
        grid(ui, "designer_element", |ui| {
            field(ui, "Name", |ui| {
                ui.text_edit_singleline(&mut element.name);
            });
            field(ui, "Visible", |ui| {
                ui.checkbox(&mut element.visible, "");
            });
            kind_fields(ui, &mut element.kind, files);
        });
    });
    theme::section(ui, "Layout", |ui| {
        grid(ui, "designer_layout", |ui| layout_fields(ui, &mut element.layout, by_anchor, path.is_empty()));
    });
}

fn grid(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id).num_columns(2).spacing([10.0, 6.0]).show(ui, add);
}

fn field(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.label(label);
    add(ui);
    ui.end_row();
}

fn number(ui: &mut egui::Ui, value: &mut f32) {
    ui.add(egui::DragValue::new(value).speed(0.5).max_decimals(2));
}

fn amount(ui: &mut egui::Ui, value: &mut f32) {
    ui.add(egui::Slider::new(value, 0.0..=1.0));
}

fn pair(ui: &mut egui::Ui, values: &mut [f32; 2]) {
    ui.horizontal(|ui| values.iter_mut().for_each(|v| number(ui, v)));
}

fn colour(ui: &mut egui::Ui, label: &str, value: &mut [f32; 4]) {
    field(ui, label, |ui| colour_button(ui, value));
}

/// Changes the colour only when it's picked: going through egui's colours and
/// back moves the numbers a little, which would count as a change.
fn colour_button(ui: &mut egui::Ui, value: &mut [f32; 4]) {
    let mut picked = *value;
    if ui.color_edit_button_rgba_unmultiplied(&mut picked).changed() {
        *value = picked;
    }
}

fn text_field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str) {
    field(ui, label, |ui| {
        ui.add(egui::TextEdit::singleline(value).hint_text(hint));
    });
}

fn choose<T: PartialEq + Copy>(ui: &mut egui::Ui, id: &str, value: &mut T, options: &[(T, &str)]) {
    let shown = options.iter().find(|(v, _)| v == value).map_or("", |(_, name)| *name);
    egui::ComboBox::from_id_salt(id).selected_text(shown).show_ui(ui, |ui| {
        for (option, name) in options {
            ui.selectable_value(value, *option, *name);
        }
    });
}

fn length(ui: &mut egui::Ui, id: &str, value: &mut Length) {
    ui.horizontal(|ui| {
        let mut which = match value {
            Length::Content => 0,
            Length::Px(_) => 1,
            Length::Fill => 2,
        };
        choose(ui, id, &mut which, &[(0, "Content"), (1, "Pixels"), (2, "Fill")]);
        *value = match (which, *value) {
            (0, _) => Length::Content,
            (1, Length::Px(v)) => Length::Px(v),
            (1, _) => Length::Px(100.0),
            _ => Length::Fill,
        };
        if let Length::Px(v) = value {
            number(ui, v);
        }
    });
}

fn text_look(ui: &mut egui::Ui, look: &mut TextLook, with_text: bool) {
    if with_text {
        text_field(ui, "Text", &mut look.text, "");
    }
    field(ui, "Size", |ui| number(ui, &mut look.size));
    colour(ui, "Colour", &mut look.colour);
    text_field(ui, "Font", &mut look.font, "The engine's own");
    field(ui, "Outline", |ui| {
        ui.horizontal(|ui| {
            let mut on = look.outline.is_some();
            ui.checkbox(&mut on, "");
            look.outline = on.then(|| look.outline.unwrap_or([0.0, 0.0, 0.0, 1.0]));
            if let Some(c) = &mut look.outline {
                colour_button(ui, c);
            }
        });
    });
    field(ui, "Shadow", |ui| {
        ui.horizontal(|ui| {
            let mut on = look.shadow.is_some();
            ui.checkbox(&mut on, "");
            look.shadow = on.then(|| look.shadow.clone().unwrap_or_default());
            if let Some(shadow) = &mut look.shadow {
                pair(ui, &mut shadow.offset);
                colour_button(ui, &mut shadow.colour);
            }
        });
    });
}

fn kind_fields(ui: &mut egui::Ui, kind: &mut ElementKind, files: &[String]) {
    match kind {
        ElementKind::Widget { path } => field(ui, "Widget", |ui| {
            let shown = if path.is_empty() { "None" } else { file_name(path) };
            egui::ComboBox::from_id_salt("designer_widget_file").selected_text(shown).show_ui(ui, |ui| {
                ui.selectable_value(path, String::new(), "None");
                for file in files {
                    ui.selectable_value(path, file.clone(), file);
                }
            });
        }),
        ElementKind::Canvas | ElementKind::Overlay | ElementKind::Spacer => {}
        ElementKind::HorizontalBox { gap } | ElementKind::VerticalBox { gap } | ElementKind::ScrollBox { gap } => {
            field(ui, "Gap", |ui| number(ui, gap));
        }
        ElementKind::Grid { columns, gap } => {
            field(ui, "Columns", |ui| {
                ui.add(egui::DragValue::new(columns).range(1..=32));
            });
            field(ui, "Gap", |ui| pair(ui, gap));
        }
        ElementKind::Text(look) => text_look(ui, look, true),
        ElementKind::Image { path, tint } => {
            text_field(ui, "Picture", path, "A file in assets/, or none");
            colour(ui, "Tint", tint);
        }
        ElementKind::Border { background, edge, edge_width, corners } => {
            colour(ui, "Background", background);
            colour(ui, "Edge", edge);
            field(ui, "Edge width", |ui| number(ui, edge_width));
            field(ui, "Corners", |ui| number(ui, corners));
        }
        ElementKind::ProgressBar { value, fill, background } => {
            field(ui, "Value", |ui| amount(ui, value));
            colour(ui, "Fill", fill);
            colour(ui, "Background", background);
        }
        ElementKind::Button(look) => {
            colour(ui, "Colour", &mut look.normal);
            colour(ui, "Mouse over", &mut look.hovered);
            colour(ui, "Pressed", &mut look.pressed);
            colour(ui, "Edge", &mut look.edge);
            field(ui, "Edge width", |ui| number(ui, &mut look.edge_width));
            field(ui, "Corners", |ui| number(ui, &mut look.corners));
        }
        ElementKind::CheckBox(look) => {
            field(ui, "Ticked", |ui| {
                ui.checkbox(&mut look.checked, "");
            });
            field(ui, "Size", |ui| number(ui, &mut look.size));
            colour(ui, "Background", &mut look.background);
            colour(ui, "Tick", &mut look.mark);
            colour(ui, "Edge", &mut look.edge);
            field(ui, "Edge width", |ui| number(ui, &mut look.edge_width));
        }
        ElementKind::Slider(look) => {
            field(ui, "Value", |ui| number(ui, &mut look.value));
            field(ui, "From", |ui| number(ui, &mut look.min));
            field(ui, "To", |ui| number(ui, &mut look.max));
            field(ui, "Step", |ui| number(ui, &mut look.step));
            colour(ui, "Bar", &mut look.bar);
            colour(ui, "Fill", &mut look.fill);
            colour(ui, "Handle", &mut look.handle);
            field(ui, "Handle width", |ui| number(ui, &mut look.handle_width));
        }
        ElementKind::TextBox(look) => {
            text_field(ui, "Text", &mut look.text.text, "");
            text_field(ui, "Hint", &mut look.hint, "Shown while empty");
            field(ui, "Most letters", |ui| {
                ui.add(egui::DragValue::new(&mut look.max_length)).on_hover_text("0 for no limit");
            });
            text_look(ui, &mut look.text, false);
            colour(ui, "Background", &mut look.background);
            colour(ui, "Edge", &mut look.edge);
            field(ui, "Edge width", |ui| number(ui, &mut look.edge_width));
        }
    }
}

fn layout_fields(ui: &mut egui::Ui, layout: &mut ps2_engine::widget::Layout, by_anchor: bool, root: bool) {
    if root {
        ui.label(egui::RichText::new("Fills the picture").color(theme::TEXT_DIM));
        ui.end_row();
    } else if by_anchor {
        use Anchor::*;
        let anchors = [
            (TopLeft, "Top left"),
            (Top, "Top"),
            (TopRight, "Top right"),
            (Left, "Left"),
            (Centre, "Centre"),
            (Right, "Right"),
            (BottomLeft, "Bottom left"),
            (Bottom, "Bottom"),
            (BottomRight, "Bottom right"),
            (Stretch, "Stretch"),
        ];
        field(ui, "Anchor", |ui| choose(ui, "designer_anchor", &mut layout.anchor, &anchors));
        field(ui, "Offset", |ui| pair(ui, &mut layout.offset));
    } else {
        let aligns = [(Align::Start, "Start"), (Align::Centre, "Centre"), (Align::End, "End"), (Align::Fill, "Fill")];
        field(ui, "Across", |ui| choose(ui, "designer_align_h", &mut layout.align_h, &aligns));
        field(ui, "Down", |ui| choose(ui, "designer_align_v", &mut layout.align_v, &aligns));
    }
    if !root {
        field(ui, "Width", |ui| length(ui, "designer_width", &mut layout.width));
        field(ui, "Height", |ui| length(ui, "designer_height", &mut layout.height));
        field(ui, "Smallest", |ui| pair(ui, &mut layout.min));
        field(ui, "Largest", |ui| pair(ui, &mut layout.max));
    }
    field(ui, "Padding", |ui| {
        ui.horizontal(|ui| layout.padding.iter_mut().for_each(|v| number(ui, v)));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widget() -> Widget {
        let text = Element::new("Label", ElementKind::Text(TextLook::new("Hi")));
        let row = Element::new("Row", ElementKind::HorizontalBox { gap: 0.0 }).with_children([text]);
        Widget { root: Element::new("Root", ElementKind::Canvas).with_children([row]), ..default() }
    }

    #[test]
    fn drops_go_into_panels_or_before_the_rest() {
        let widget = widget();
        assert_eq!(destination(&widget, &[0]), Some((vec![0], 1)), "into the box, last");
        assert_eq!(destination(&widget, &[0, 0]), Some((vec![0], 0)), "before the text");
        assert_eq!(destination(&widget, &[]), Some((vec![], 1)));
        assert_eq!(destination(&widget, &[3]), None);
    }

    #[test]
    fn widgets_shown_inside_count_as_the_element_showing_them() {
        let mut widget = widget();
        let battery = widget_element(&widget, "widgets/camera_battery.widget.ron");
        assert_eq!(battery.name, "CameraBattery");
        assert_eq!(battery.kind, ElementKind::Widget { path: "widgets/camera_battery.widget.ron".into() });
        widget.insert(&[], 1, battery);
        // A part three steps inside the battery's own widget.
        assert_eq!(known(&widget, &[1, 0, 2, 1]), [1]);
        assert_eq!(known(&widget, &[0, 0]), [0, 0]);
    }

    #[test]
    fn animations_and_parts_get_names() {
        let mut widget = widget();
        assert_eq!(part_names(&widget), ["Root", "Row", "Label"]);
        assert_eq!(unique_animation(&widget, "Blink"), "Blink");
        widget.animations.push(WidgetAnimation { name: "Blink".into(), ..default() });
        assert_eq!(unique_animation(&widget, "Blink"), "Blink2");
    }

    #[test]
    fn widget_files_open_in_the_designer() {
        use crate::content::{kind_of, ContentKind};
        assert_eq!(kind_of("widgets/hud.widget.ron"), ContentKind::Widget);
        assert_eq!(kind_of("sequences/intro.ron"), ContentKind::Sequence);
    }

    #[test]
    fn new_elements_get_a_name_of_their_own() {
        let mut widget = widget();
        let kinds = ElementKind::every_kind();
        let box_at = kinds.iter().position(|k| k.label() == "Horizontal Box").unwrap();
        let first = new_element(&widget, box_at).unwrap();
        assert_eq!(first.name, "HorizontalBox");
        widget.insert(&[], 0, first);
        assert_eq!(new_element(&widget, box_at).unwrap().name, "HorizontalBox2");
        assert!(new_element(&widget, kinds.len()).is_none());
    }
}
