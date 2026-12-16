//! Object pickers in Details, as Unreal 5.8's actor pickers (an actor
//! property's `SPropertyEditorAsset`): a dropdown with the object's name that
//! opens Unreal's actor menu (**Current Actor**: Copy, Paste, Clear; **Browse**:
//! a search box and the level's objects of the right kind), and beside it **Use
//! Selected Actor from the Level** (an arrow), **Select Actor in the Level** (a
//! magnifying glass) and the eyedropper, **Pick Actor from scene**: click an
//! object in the viewport or the Outliner to choose it (Esc gives up). No names
//! are typed.
//!
//! An object is chosen by its name, as the level keeps it (`TV > Camera`).

use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};
use ps2_engine::EngineMode;

use crate::{
    asset_picker::{dropdown_button, dropdown_menu, found_by, item_count, open_if_asked, search_box, MISSING},
    property_menu,
    theme::{self, icons},
    ui::EditorState,
};

/// Room kept at the end of a row for its reset arrow.
const RESET_ROOM: f32 = 22.0;
/// Width of one of the buttons beside the dropdown.
const BUTTON: f32 = 22.0;
const LIST_WIDTH: f32 = 260.0;
const LIST_HEIGHT: f32 = 260.0;

/// An object a picker can choose: one of the level's, of the right kind.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub entity: Entity,
    pub name: String,
    /// Its icon and colour in the Outliner.
    pub icon: &'static str,
    pub colour: egui::Color32,
    /// What the list says it is, on its right (its class, as Unreal's Type
    /// column); empty for the picker's kind ("Camera").
    pub kind: String,
}

/// What a picker chooses from.
#[derive(Clone, Copy)]
pub struct ObjectChoice<'a> {
    /// The kind of object it takes, as hints say it: "Camera".
    pub kind: &'a str,
    /// What nothing chosen means ("None, play the video"): shown then, and what
    /// Clear goes back to.
    pub none: &'a str,
    pub objects: &'a [Candidate],
}

impl ObjectChoice<'_> {
    fn named(&self, name: &str) -> Option<&Candidate> {
        self.objects.iter().find(|c| c.name == name)
    }

    fn of(&self, entity: Entity) -> Option<&Candidate> {
        self.objects.iter().find(|c| c.entity == entity)
    }
}

/// What pickers need from the editor besides the object being edited.
#[derive(Default, Clone)]
pub struct PickerScene {
    /// The objects selected in the level, the one Details shows last.
    pub selected: Vec<Entity>,
    /// The object Details shows.
    pub editing: Option<Entity>,
    /// The picker whose eyedropper is on, if any.
    pub picking: Option<String>,
    /// What the eyedropper picked this frame, and for which picker.
    pub picked: Option<(String, Entity)>,
}

/// The eyedropper while it's on (`EditorState::object_pick`), as Unreal's actor
/// picker mode: a click on an object in the viewport or the Outliner picks it
/// for the picker, if it's one it takes; any other click there, or Esc, ends it
/// with nothing changed.
#[derive(Clone, Debug, Default)]
pub struct ObjectPick {
    /// The picker it's for.
    pub picker: String,
    /// The object Details showed when it started: showing another ends it.
    pub owner: Option<Entity>,
    /// The kind of object it takes ("Camera"), for the hint by the mouse.
    pub kind: String,
    /// The objects it takes.
    pub choices: Vec<Entity>,
    /// The mouse over the viewport (its picture's pixels), to find what's under it.
    pub pointer: Option<Vec2>,
    /// The object under the mouse in the viewport: its name, and whether it's
    /// one it takes.
    pub hovered: Option<(String, bool)>,
    /// Clicked: given to the picker in the next frame.
    pub picked: Option<Entity>,
    /// Its picker was drawn this frame (Details in front, its section shown):
    /// if not, it's ended ([`end_eyedropper`]).
    pub shown: bool,
}

impl ObjectPick {
    /// A click on `entity` (or on nothing) in the viewport or the Outliner:
    /// picks it if it's one the eyedropper takes, otherwise ends it.
    pub fn click(pick: &mut Option<ObjectPick>, entity: Option<Entity>) {
        match (pick.as_mut(), entity) {
            (Some(on), Some(entity)) if on.choices.contains(&entity) => on.picked = Some(entity),
            _ => *pick = None,
        }
    }

    /// Whether it's still waiting for a click.
    pub fn waiting(pick: &Option<ObjectPick>) -> bool {
        pick.as_ref().is_some_and(|p| p.picked.is_none())
    }
}

/// After the panels are drawn, the one place the eyedropper ends by itself:
/// on Esc, while playing, when the selection's main object isn't the one it
/// started on, and when its picker wasn't drawn this frame (Details closed or
/// behind World Settings, its section folded or hidden by a search), so a pick
/// is never left on unseen nor handed over later. Also notes, for the next
/// frame's keys, whether it's waiting for a click (`EditorState::eyedropper_on`).
pub fn end_eyedropper(mut contexts: EguiContexts, mut state: ResMut<EditorState>, mode: Res<State<EngineMode>>) {
    if state.object_pick.is_none() && !state.eyedropper_on {
        return;
    }
    let escape = contexts.try_ctx_mut().is_some_and(|ctx| ctx.input(|i| i.key_pressed(egui::Key::Escape)));
    end_if_done(&mut state, *mode.get() == EngineMode::Editing, escape);
}

/// [`end_eyedropper`]'s rules; `escape`: Esc was pressed this frame.
pub fn end_if_done(state: &mut EditorState, editing: bool, escape: bool) {
    let main = state.selected.main();
    if let Some(on) = state.object_pick.as_mut() {
        let waiting = on.picked.is_none();
        if !editing || on.owner != main || !on.shown || (escape && waiting) {
            state.object_pick = None;
        } else {
            on.shown = false;
        }
    }
    state.eyedropper_on = ObjectPick::waiting(&state.object_pick);
}

fn eyedropper_request() -> egui::Id {
    egui::Id::new("start object eyedropper")
}

/// Turns on the eyedropper of the picker called `id` the next time it's drawn,
/// as a click on it would (screenshots, `--details-eyedropper`).
pub fn start_eyedropper_of(ctx: &egui::Context, id: &str) {
    ctx.data_mut(|d| d.insert_temp(eyedropper_request(), id.to_owned()));
}

/// A picker for `chosen`, an object's name, as Unreal's actor picker: the
/// dropdown and its three buttons. `id` tells pickers of one panel apart.
/// Gives true if it changed.
pub fn object_picker(
    ui: &mut egui::Ui,
    id: &str,
    chosen: &mut Option<String>,
    choice: ObjectChoice,
    scene: &PickerScene,
    commands: &mut Commands,
) -> bool {
    let before = chosen.clone();
    only_paste_objects(ui.ctx(), chosen, choice);
    // The eyedropper picked one in the viewport or the Outliner.
    if let Some((_, entity)) = scene.picked.as_ref().filter(|(picker, _)| picker == id) {
        if let Some(candidate) = choice.of(*entity) {
            *chosen = Some(candidate.name.clone());
        }
    }
    let room = (ui.available_width() - RESET_ROOM).max(140.0 + BUTTON * 3.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let width = (room - BUTTON * 3.0 - 6.0).min(260.0);
        dropdown(ui, id, chosen, choice, width);
        let kind = choice.kind;
        // Another object selected in the level, of the right kind.
        let usable = scene
            .selected
            .iter()
            .filter(|e| Some(**e) != scene.editing)
            .find_map(|e| choice.of(*e));
        let use_selected = button(ui, icons::ARROW_CIRCLE_LEFT, usable.is_some(), false)
            .on_hover_text("Use the selected object")
            .on_disabled_hover_text(format!(
                "Use the selected object: select {} too (Ctrl+click it, then this object again)", a(kind)
            ));
        if use_selected.clicked() {
            *chosen = usable.map(|c| c.name.clone());
        }
        let shown = chosen.as_deref().and_then(|name| choice.named(name)).map(|c| (c.entity, c.name.clone()));
        let select_hint = match &shown {
            Some((_, name)) => format!("Select '{name}' in the level"),
            None => "Select it in the level".to_owned(),
        };
        let select = button(ui, icons::MAGNIFYING_GLASS, shown.is_some(), false)
            .on_hover_text(select_hint)
            .on_disabled_hover_text(format!("Select it in the level: no {kind} chosen"));
        if let (true, Some((entity, _))) = (select.clicked(), shown) {
            commands.queue(move |world: &mut World| world.resource_mut::<EditorState>().selected.set([entity]));
        }
        let on = scene.picking.as_deref() == Some(id);
        if on {
            commands.queue(|world: &mut World| {
                if let Some(pick) = world.resource_mut::<EditorState>().object_pick.as_mut() {
                    pick.shown = true;
                }
            });
        }
        let asked = ui.data(|d| d.get_temp::<String>(eyedropper_request())).as_deref() == Some(id);
        let eyedropper = button(ui, icons::EYEDROPPER, true, on)
            .on_hover_text(format!("Pick in the viewport: click {} in the viewport or the Scene panel (Esc to cancel)", a(kind)));
        if eyedropper.clicked() || asked {
            ui.data_mut(|d| d.remove::<String>(eyedropper_request()));
            let pick = (!on).then(|| ObjectPick {
                picker: id.to_owned(),
                owner: scene.editing,
                kind: kind.to_owned(),
                choices: choice.objects.iter().map(|c| c.entity).collect(),
                // Drawn this frame: the picker queued it.
                shown: true,
                ..default()
            });
            commands.queue(move |world: &mut World| world.resource_mut::<EditorState>().object_pick = pick);
        }
    });
    *chosen != before
}

/// While its row pastes, only the name of an object it can choose is taken (or
/// none), as Unreal checks a pasted actor; anything else is "Can't paste".
fn only_paste_objects(ctx: &egui::Context, chosen: &Option<String>, choice: ObjectChoice) {
    if !property_menu::is_pasting(ctx) {
        return;
    }
    let names: Vec<String> = choice.objects.iter().map(|c| c.name.clone()).collect();
    let current = chosen.clone();
    property_menu::only_paste_for_this_row(ctx, move |text| {
        let name = pasted_name(text);
        let fits = name.as_ref().is_none_or(|n| names.contains(n) || current.as_ref() == Some(n));
        fits.then(|| property_menu::value_text(&name))
    });
}

/// The object's name in a pasted value's text: `Some("…")` or `None` (an
/// object row's), `"…"` or a plain name. `None` for none.
fn pasted_name(text: &str) -> Option<String> {
    let text = text.trim();
    let name = ron::from_str::<Option<String>>(text)
        .or_else(|_| ron::from_str::<String>(text).map(Some))
        .unwrap_or_else(|_| Some(text.to_owned()));
    name.filter(|n| !n.is_empty())
}

/// `kind` with "a" or "an" before it: "a Camera", "an Actor".
fn a(kind: &str) -> String {
    let vowel = kind.chars().next().is_some_and(|c| "AEIOUaeiou".contains(c));
    format!("{} {kind}", if vowel { "an" } else { "a" })
}

/// A small button beside the dropdown; `on` lights it (the eyedropper while
/// it's picking).
fn button(ui: &mut egui::Ui, icon: &str, enabled: bool, on: bool) -> egui::Response {
    let text = egui::RichText::new(icon).size(15.0);
    let text = if on { text.color(theme::ACCENT) } else { text };
    // The same size on or off, so the row doesn't move.
    let button = egui::Button::new(text).frame(false).min_size(egui::vec2(BUTTON - 2.0, 20.0));
    let response = ui.add_enabled(enabled, button);
    if on {
        let stroke = egui::Stroke::new(1.0_f32, theme::ACCENT);
        ui.painter().rect_stroke(response.rect.expand(1.0), 3.0, stroke, egui::StrokeKind::Inside);
    }
    response
}

/// The dropdown: the chosen object's name; open, Unreal's actor menu.
fn dropdown(ui: &mut egui::Ui, id: &str, chosen: &mut Option<String>, choice: ObjectChoice, width: f32) {
    let popup = ui.make_persistent_id(("object picker", id));
    open_if_asked(ui, id, popup);
    let missing = chosen.as_deref().is_some_and(|name| choice.named(name).is_none());
    let (text, colour) = match chosen.as_deref() {
        None => (choice.none.to_owned(), theme::TEXT),
        Some(name) if missing => (name.to_owned(), MISSING),
        Some(name) => (name.to_owned(), theme::TEXT),
    };
    let hint = match chosen.as_deref() {
        None => format!("{}. Choose {} in the level", choice.none, a(choice.kind)),
        Some(name) if missing => format!("Missing: there's no {} called \"{name}\" in the level", choice.kind),
        Some(name) => format!("{name} ({})", choice.kind),
    };
    let button = dropdown_button(ui, popup, &text, colour, width).on_hover_text(hint);
    dropdown_menu(ui, popup, &button, |ui| menu(ui, popup, chosen, choice));
}

/// Unreal's actor menu (our headings CHOSEN and IN THE LEVEL): the chosen
/// object's Copy, Paste and Clear, then a
/// search box and the level's objects of the kind.
fn menu(ui: &mut egui::Ui, popup: egui::Id, chosen: &mut Option<String>, choice: ObjectChoice) {
    ui.set_min_width(LIST_WIDTH);
    let ctx = ui.ctx().clone();
    let close = || ctx.memory_mut(|m| m.close_popup());
    theme::menu_heading(ui, "CHOSEN");
    if theme::menu_row(ui, icons::COPY, "Copy", "", chosen.is_some()).on_hover_text("Copy this object's name").clicked() {
        property_menu::choose_for_this_row(ui.ctx(), property_menu::Action::Copy);
        close();
    }
    if theme::menu_row(ui, icons::CLIPBOARD_TEXT, "Paste", "", true).on_hover_text("Paste an object's name from the clipboard").clicked() {
        property_menu::choose_for_this_row(ui.ctx(), property_menu::Action::Paste);
        close();
    }
    let clear = theme::menu_line(ui, icons::X, "Clear", "", chosen.is_some(), "Nothing is chosen");
    if clear.on_hover_text(format!("Back to: {}", choice.none)).clicked() {
        *chosen = None;
        close();
    }
    ui.add_space(2.0);
    theme::menu_heading(ui, "IN THE LEVEL");
    let (search, fresh) = search_box(ui, popup, &format!("Search {}s", choice.kind));
    let found: Vec<&Candidate> = choice.objects.iter().filter(|c| found_by(&c.name, &search)).collect();
    egui::ScrollArea::vertical().max_height(LIST_HEIGHT).auto_shrink([false, true]).show(ui, |ui| {
        for candidate in &found {
            let current = chosen.as_deref() == Some(candidate.name.as_str());
            let row = list_row(ui, candidate, current, choice.kind);
            if fresh && current {
                row.scroll_to_me(Some(egui::Align::Center));
            }
            if row.clicked() {
                *chosen = Some(candidate.name.clone());
                close();
            }
        }
        if found.is_empty() {
            let none = format!("No {} in the level yet", choice.kind);
            ui.weak(if choice.objects.is_empty() { none } else { "No object with that name".to_owned() });
        }
    });
    item_count(ui, found.len());
}

/// A line of the list: the object's Outliner icon, its name and its kind.
fn list_row(ui: &mut egui::Ui, candidate: &Candidate, selected: bool, kind: &str) -> egui::Response {
    let size = egui::vec2(ui.available_width(), 22.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let name = &candidate.name;
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, name));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if selected {
            painter.rect_filled(rect, 3.0, theme::ACCENT.gamma_multiply(0.4));
        } else if response.hovered() {
            painter.rect_filled(rect, 3.0, theme::BG_HOVER);
        }
        let font = egui::TextStyle::Button.resolve(ui.style());
        let icon_at = egui::pos2(rect.left() + 12.0, rect.center().y);
        painter.text(icon_at, egui::Align2::CENTER_CENTER, candidate.icon, font.clone(), candidate.colour);
        let left = rect.left() + 26.0;
        let width = rect.right() - left - 4.0;
        let small = egui::FontId::proportional(11.0);
        let kind = if candidate.kind.is_empty() { kind } else { candidate.kind.as_str() };
        let kind = theme::fitted(ui, kind, small, theme::TEXT_DIM, width * 0.35, 1);
        let kind_width = kind.size().x;
        painter.galley(egui::pos2(rect.right() - 4.0 - kind_width, rect.center().y - kind.size().y / 2.0), kind, theme::TEXT_DIM);
        let name = theme::fitted(ui, name, font, theme::TEXT, width - kind_width - 10.0, 1);
        painter.galley(egui::pos2(left, rect.center().y - name.size().y / 2.0), name, theme::TEXT);
    }
    response
}

/// By the mouse over the viewport while the eyedropper is on, as Unreal's actor
/// picker mode: what a click would pick.
pub fn viewport_hint(ui: &egui::Ui, pick: &ObjectPick, at: egui::Pos2) {
    let (text, colour) = match &pick.hovered {
        None => (format!("{}  Pick {} (Esc to cancel)", icons::EYEDROPPER, a(&pick.kind)), theme::TEXT),
        Some((name, true)) => (format!("{}  {name}", icons::CHECK), egui::Color32::from_rgb(140, 210, 120)),
        Some((name, false)) => (format!("{}  {name} isn't {}", icons::PROHIBIT, a(&pick.kind)), MISSING),
    };
    let font = egui::FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(text, font, colour);
    let rect = egui::Rect::from_min_size(at + egui::vec2(18.0, 18.0), galley.size() + egui::vec2(12.0, 8.0));
    // Kept inside the viewport.
    let rect = rect.translate(egui::vec2((ui.max_rect().right() - rect.right()).min(0.0), (ui.max_rect().bottom() - rect.bottom()).min(0.0)));
    let painter = ui.painter();
    painter.rect(rect, 3.0, egui::Color32::from_black_alpha(210), egui::Stroke::new(1.0_f32, theme::BG_HOVER), egui::StrokeKind::Inside);
    painter.galley(rect.min + egui::vec2(6.0, 4.0), galley, colour);
}

#[cfg(test)]
mod tests {
    use bevy::ecs::world::CommandQueue;

    use super::*;

    fn cameras() -> Vec<Candidate> {
        ["Hall Camera", "Storage Camera", "Stairs Camera"]
            .iter()
            .enumerate()
            .map(|(i, name)| Candidate {
                entity: Entity::from_raw(10 + i as u32),
                name: (*name).to_owned(),
                icon: icons::VIDEO_CAMERA,
                colour: theme::TEXT,
                kind: String::new(),
            })
            .collect()
    }

    /// Draws one frame of a picker for `chosen`; gives what was drawn (each
    /// text and its rectangle) and the world after the commands.
    fn frame(ctx: &egui::Context, chosen: &mut Option<String>, scene: &PickerScene, events: Vec<egui::Event>) -> (Vec<(String, egui::Rect)>, World) {
        let objects = cameras();
        let choice = ObjectChoice { kind: "Camera", none: "None", objects: &objects };
        let mut world = World::new();
        world.init_resource::<EditorState>();
        let mut queue = CommandQueue::default();
        let mut commands = Commands::new(&mut queue, &world);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 500.0));
        let input = egui::RawInput { events, screen_rect: Some(screen), ..Default::default() };
        let output = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                object_picker(ui, "tv_camera", chosen, choice, scene, &mut commands);
            });
        });
        queue.apply(&mut world);
        let texts = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(t) => Some((t.galley.text().to_owned(), egui::Rect::from_min_size(t.pos, t.galley.size()))),
                _ => None,
            })
            .collect();
        (texts, world)
    }

    fn click(ctx: &egui::Context, chosen: &mut Option<String>, scene: &PickerScene, at: egui::Pos2) -> World {
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: default() };
        frame(ctx, chosen, scene, vec![egui::Event::PointerMoved(at)]);
        frame(ctx, chosen, scene, vec![button(true)]);
        frame(ctx, chosen, scene, vec![button(false)]).1
    }

    fn find(texts: &[(String, egui::Rect)], text: &str) -> egui::Rect {
        texts.iter().find(|(t, _)| t == text).unwrap_or_else(|| panic!("{text} in {texts:?}")).1
    }

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        ctx.set_fonts(theme::fonts());
        ctx
    }

    #[test]
    fn the_dropdown_lists_the_objects_searches_chooses_and_clears() {
        let ctx = context();
        let scene = PickerScene::default();
        let mut chosen = None;
        crate::asset_picker::open_picker_of(&ctx, "tv_camera");
        frame(&ctx, &mut chosen, &scene, vec![]);
        let (texts, _) = frame(&ctx, &mut chosen, &scene, vec![]);
        find(&texts, "CHOSEN");
        find(&texts, "3 items");
        // The search box has the keys: typing narrows the list.
        frame(&ctx, &mut chosen, &scene, vec![egui::Event::Text("stor".into())]);
        let (texts, _) = frame(&ctx, &mut chosen, &scene, vec![]);
        find(&texts, "1 item");
        let storage = find(&texts, "Storage Camera").center();
        click(&ctx, &mut chosen, &scene, storage);
        assert_eq!(chosen.as_deref(), Some("Storage Camera"));
        let (texts, _) = frame(&ctx, &mut chosen, &scene, vec![]);
        assert!(!texts.iter().any(|(t, _)| t == "CHOSEN"), "closed once chosen");
        // Opened again, Clear goes back to none.
        crate::asset_picker::open_picker_of(&ctx, "tv_camera");
        let texts = (0..2).map(|_| frame(&ctx, &mut chosen, &scene, vec![]).0).last().unwrap();
        find(&texts, "3 items");
        let clear = find(&texts, "Clear").center();
        click(&ctx, &mut chosen, &scene, clear);
        assert_eq!(chosen, None);
    }

    #[test]
    fn use_selected_takes_another_selected_object_of_its_kind() {
        let ctx = context();
        let tv = Entity::from_raw(1);
        let sofa = Entity::from_raw(2);
        let stairs = cameras()[2].entity;
        let mut chosen = None;
        // Only the TV itself, or a sofa, selected: nothing to use.
        let scene = PickerScene { selected: vec![sofa, tv], editing: Some(tv), ..default() };
        let (texts, _) = frame(&ctx, &mut chosen, &scene, vec![]);
        let arrow = find(&texts, icons::ARROW_CIRCLE_LEFT).center();
        click(&ctx, &mut chosen, &scene, arrow);
        assert_eq!(chosen, None);
        let scene = PickerScene { selected: vec![stairs, tv], editing: Some(tv), ..default() };
        click(&ctx, &mut chosen, &scene, arrow);
        assert_eq!(chosen.as_deref(), Some("Stairs Camera"));
    }

    #[test]
    fn the_magnifying_glass_selects_the_object_in_the_level() {
        let ctx = context();
        let scene = PickerScene::default();
        let mut chosen = Some("Hall Camera".to_owned());
        let (texts, _) = frame(&ctx, &mut chosen, &scene, vec![]);
        let glass = find(&texts, icons::MAGNIFYING_GLASS).center();
        let world = click(&ctx, &mut chosen, &scene, glass);
        assert_eq!(world.resource::<EditorState>().selected.all(), [cameras()[0].entity]);
    }

    #[test]
    fn the_eyedropper_starts_picking_and_takes_what_was_picked() {
        let ctx = context();
        let tv = Entity::from_raw(1);
        let scene = PickerScene { selected: vec![tv], editing: Some(tv), ..default() };
        let mut chosen = None;
        let (texts, _) = frame(&ctx, &mut chosen, &scene, vec![]);
        let dropper = find(&texts, icons::EYEDROPPER).center();
        let world = click(&ctx, &mut chosen, &scene, dropper);
        let pick = world.resource::<EditorState>().object_pick.clone().expect("picking");
        assert_eq!((pick.picker.as_str(), pick.owner, pick.kind.as_str()), ("tv_camera", Some(tv), "Camera"));
        assert_eq!(pick.choices, cameras().iter().map(|c| c.entity).collect::<Vec<_>>());
        // Clicked again while on, it's turned off.
        let on = PickerScene { picking: Some("tv_camera".into()), ..scene.clone() };
        let world = click(&ctx, &mut chosen, &on, dropper);
        assert!(world.resource::<EditorState>().object_pick.is_none());
        // What it picked is taken by its own picker only.
        let storage = cameras()[1].entity;
        let other = PickerScene { picked: Some(("video".into(), storage)), ..scene.clone() };
        frame(&ctx, &mut chosen, &other, vec![]);
        assert_eq!(chosen, None);
        let picked = PickerScene { picked: Some(("tv_camera".into(), storage)), ..scene };
        frame(&ctx, &mut chosen, &picked, vec![]);
        assert_eq!(chosen.as_deref(), Some("Storage Camera"));
    }

    #[test]
    fn a_click_picks_an_object_it_takes_or_ends_the_eyedropper() {
        let storage = cameras()[1].entity;
        let on = || Some(ObjectPick { picker: "tv_camera".into(), choices: vec![storage], ..default() });
        let mut pick = on();
        ObjectPick::click(&mut pick, Some(storage));
        assert_eq!(pick.as_ref().and_then(|p| p.picked), Some(storage));
        assert!(!ObjectPick::waiting(&pick));
        // A sofa, or nothing, ends it with nothing picked.
        let mut pick = on();
        assert!(ObjectPick::waiting(&pick));
        ObjectPick::click(&mut pick, Some(Entity::from_raw(99)));
        assert!(pick.is_none());
        let mut pick = on();
        ObjectPick::click(&mut pick, None);
        assert!(pick.is_none());
    }

    fn picking(owner: Entity) -> EditorState {
        let mut state = EditorState::default();
        state.selected.set([owner]);
        let choices = vec![cameras()[1].entity];
        state.object_pick = Some(ObjectPick { picker: "tv_camera".into(), owner: Some(owner), choices, shown: true, ..default() });
        state
    }

    #[test]
    fn the_eyedropper_ends_when_details_doesnt_draw_its_picker() {
        let tv = Entity::from_raw(1);
        let mut state = picking(tv);
        // Drawn (it started this frame): still on, and the keys know.
        end_if_done(&mut state, true, false);
        assert!(state.object_pick.is_some() && state.eyedropper_on);
        // Details drew it again.
        state.object_pick.as_mut().unwrap().shown = true;
        end_if_done(&mut state, true, false);
        assert!(state.object_pick.is_some());
        // Not drawn (World Settings in front, the section hidden): ended.
        end_if_done(&mut state, true, false);
        assert!(state.object_pick.is_none() && !state.eyedropper_on);
        // A pick waiting to be handed over is dropped too, never applied later.
        let mut state = picking(tv);
        end_if_done(&mut state, true, false);
        ObjectPick::click(&mut state.object_pick, Some(cameras()[1].entity));
        end_if_done(&mut state, true, false);
        assert!(state.object_pick.is_none());
    }

    #[test]
    fn the_eyedropper_ends_on_play_esc_and_another_selection() {
        let tv = Entity::from_raw(1);
        let mut state = picking(tv);
        end_if_done(&mut state, false, false);
        assert!(state.object_pick.is_none() && !state.eyedropper_on, "Play started");
        let mut state = picking(tv);
        end_if_done(&mut state, true, true);
        assert!(state.object_pick.is_none(), "Esc");
        let mut state = picking(tv);
        state.selected.set([Entity::from_raw(2)]);
        end_if_done(&mut state, true, false);
        assert!(state.object_pick.is_none(), "another object selected");
        // Once picked it isn't waiting: the keys and the viewport are free again.
        let mut state = picking(tv);
        ObjectPick::click(&mut state.object_pick, Some(cameras()[1].entity));
        end_if_done(&mut state, true, false);
        assert!(state.object_pick.is_some() && !state.eyedropper_on);
    }

    #[test]
    fn a_pasted_object_is_read_whichever_row_it_came_from() {
        assert_eq!(pasted_name(r#"Some("Storage Camera")"#).as_deref(), Some("Storage Camera"));
        assert_eq!(pasted_name("None"), None);
        assert_eq!(pasted_name(r#""Storage Camera""#).as_deref(), Some("Storage Camera"));
        assert_eq!(pasted_name(" Storage Camera ").as_deref(), Some("Storage Camera"));
        assert_eq!(pasted_name(""), None);
    }
}
