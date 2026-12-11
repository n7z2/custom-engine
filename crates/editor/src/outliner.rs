//! Outliner: everything in the level, in folders.

use std::collections::{BTreeSet, HashSet};

use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};
use ps2_engine::{level::object_data, prelude::*};

use crate::{
    content::{after_move, file_name, join, parent},
    theme::{self, icons, Row},
    ui::{assets_root, place_object, EditorHidden, EditorState},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Node {
    Folder(String),
    Object(Entity),
}

#[derive(Default)]
pub struct Outliner {
    search: String,
    open: HashSet<Node>,
    /// What's being renamed, and the text so far.
    renaming: Option<(Node, String)>,
    /// The folder that's selected, where new things go.
    pub folder: Option<String>,
    /// The selection this last scrolled to.
    shown: Option<Entity>,
    reveal: bool,
}

#[derive(Clone)]
struct Item {
    entity: Entity,
    name: String,
    folder: String,
    icon: &'static str,
    color: egui::Color32,
    has_parts: bool,
    /// Parts of a model and things that only exist while playing aren't.
    in_level: bool,
}

#[derive(Debug, PartialEq)]
enum Action {
    Rename(Entity, String),
    Duplicate(Entity),
    Delete(Entity),
    MoveObject(Entity, String),
    /// Also how folders are renamed.
    MoveFolder { from: String, to: String },
    NewFolder(String),
    /// Its contents move up.
    RemoveFolder(String),
    SortLoose,
    SaveAsset(Vec<Entity>, String),
}

/// Icon and colour of an object.
pub fn look_of(kind: &ObjectKind, has_actor: bool) -> (&'static str, egui::Color32) {
    use theme::kind;
    match kind {
        ObjectKind::PointLight { .. } => (icons::LIGHTBULB, kind::LIGHT),
        ObjectKind::SpotLight { .. } => (icons::FLASHLIGHT, kind::LIGHT),
        ObjectKind::Sound(_) => (icons::SPEAKER_HIGH, kind::SOUND),
        ObjectKind::Player => (icons::GAME_CONTROLLER, kind::CHARACTER),
        ObjectKind::Mannequin => (icons::PERSON, kind::CHARACTER),
        ObjectKind::Tv { .. } => (icons::TELEVISION, kind::MODEL),
        ObjectKind::Empty => (icons::LIGHTNING, kind::EVENT),
        _ if has_actor => (icons::LIGHTNING, kind::EVENT),
        ObjectKind::Model { .. } => (icons::CUBE, kind::MODEL),
        ObjectKind::Primitive { .. } => (icons::SHAPES, kind::SHAPE),
    }
}

/// The folder "Sort loose objects" chooses.
pub fn group_of(data: &LevelObjectData) -> &'static str {
    match &data.kind {
        ObjectKind::PointLight { .. } | ObjectKind::SpotLight { .. } => "Lights",
        ObjectKind::Sound(_) => "Sounds",
        ObjectKind::Player | ObjectKind::Mannequin => "Characters",
        ObjectKind::Empty => "Events",
        _ if data.actor.is_some() => "Events",
        ObjectKind::Model { .. } | ObjectKind::Tv { .. } => "Props",
        ObjectKind::Primitive { .. } if data.physics.is_some() => "Props",
        ObjectKind::Primitive { .. } => "Building",
    }
}

/// All folders: the level's own, those of its objects, and the ones around them.
fn all_folders<'a>(paths: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut all = BTreeSet::new();
    for mut path in paths {
        while !path.is_empty() {
            all.insert((path.to_lowercase(), path.to_owned()));
            path = parent(path);
        }
    }
    all.into_iter().map(|(_, path)| path).collect()
}

/// A name nobody has yet: "Lamp", "Lamp 2", "Lamp 3"…
pub fn free_name(wanted: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(wanted) {
        return wanted.to_owned();
    }
    let stem = wanted.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
    let stem = if stem.is_empty() { wanted } else { stem };
    (2..).map(|i| format!("{stem} {i}")).find(|name| !taken(name)).unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Panel
// ---------------------------------------------------------------------------

struct View<'a> {
    items: &'a [Item],
    folders: &'a [String],
    parts: &'a dyn Fn(Entity) -> Vec<Item>,
    editing: bool,
    /// Lowercase; while searching, every folder with a match is open.
    search: String,
    action: Option<Action>,
}

fn check_folder(name: &str) -> Option<String> {
    let name = name.trim().replace('/', "-");
    (!name.is_empty()).then_some(name)
}

/// The text field that replaces a row while it's being renamed.
fn rename_field(ui: &mut egui::Ui, depth: usize, text: &mut String) -> Option<bool> {
    let field = ui
        .horizontal(|ui| {
            ui.add_space(depth as f32 * 14.0 + 38.0);
            ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY))
        })
        .inner;
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        return Some(false);
    }
    if field.lost_focus() {
        return Some(true);
    }
    if !field.has_focus() {
        field.request_focus();
        // Type over the old name.
        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), field.id) {
            let all = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(text.chars().count()),
            );
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), field.id);
        }
    }
    None
}

impl View<'_> {
    fn matches(&self, item: &Item) -> bool {
        self.search.is_empty()
            || item.name.to_lowercase().contains(&self.search)
            || item.folder.to_lowercase().contains(&self.search)
    }

    fn count(&self, folder: &str) -> usize {
        let inside = |f: &str| after_move(f, folder, "").is_some();
        self.items.iter().filter(|i| inside(&i.folder) && self.matches(i)).count()
    }

    /// What was dropped on this folder ("" is the top).
    fn take_drop(&mut self, ui: &egui::Ui, response: &egui::Response, folder: &str) {
        if !self.editing {
            return;
        }
        if response.dnd_hover_payload::<Node>().is_some() {
            theme::drop_mark(ui, response.rect);
        }
        if let Some(node) = response.dnd_release_payload::<Node>() {
            match &*node {
                Node::Object(entity) => {
                    self.action = Some(Action::MoveObject(*entity, folder.to_owned()));
                }
                Node::Folder(from) if after_move(folder, from, "").is_none() && parent(from) != folder => {
                    let to = join(folder, file_name(from));
                    self.action = Some(Action::MoveFolder { from: from.clone(), to });
                }
                Node::Folder(_) => {}
            }
        }
    }

    fn contents(
        &mut self,
        ui: &mut egui::Ui,
        outliner: &mut Outliner,
        at: &str,
        depth: usize,
        selected: &mut Option<Entity>,
    ) {
        for folder in self.folders.iter().filter(|f| parent(f) == at) {
            self.folder(ui, outliner, folder, depth, selected);
        }
        for item in self.items.iter().filter(|i| i.folder == at) {
            if self.matches(item) {
                self.object(ui, outliner, item, depth, selected);
            }
        }
    }

    fn folder(
        &mut self,
        ui: &mut egui::Ui,
        outliner: &mut Outliner,
        folder: &str,
        depth: usize,
        selected: &mut Option<Entity>,
    ) {
        let count = self.count(folder);
        if !self.search.is_empty() && count == 0 {
            return;
        }
        let node = Node::Folder(folder.to_owned());
        if let Some((_, text)) = outliner.renaming.as_mut().filter(|(n, _)| *n == node) {
            if let Some(done) = rename_field(ui, depth, text) {
                let name = check_folder(text);
                outliner.renaming = None;
                let to = name.map(|name| join(parent(folder), &name));
                if let Some(to) = to.filter(|to| done && to != folder) {
                    self.action = Some(Action::MoveFolder { from: folder.to_owned(), to });
                }
            }
            return;
        }
        let open = !self.search.is_empty() || outliner.open.contains(&node);
        let row = Row {
            depth,
            open: Some(open),
            icon: if open { icons::FOLDER_OPEN } else { icons::FOLDER },
            color: theme::kind::FOLDER,
            text: file_name(folder),
            note: &count.to_string(),
            selected: outliner.folder.as_deref() == Some(folder) && selected.is_none(),
        };
        let (response, arrow) = row.show(ui, egui::Id::new(("outliner", &node)));
        if arrow || response.double_clicked() {
            if !outliner.open.remove(&node) {
                outliner.open.insert(node.clone());
            }
        } else if response.clicked() {
            outliner.folder = Some(folder.to_owned());
            *selected = None;
        }
        if self.editing {
            response.dnd_set_drag_payload(node.clone());
            if response.dragged() {
                theme::drag_label(ui, icons::FOLDER, file_name(folder));
            }
            self.take_drop(ui, &response, folder);
            response.context_menu(|ui| {
                if ui.button(format!("{}  New folder in it", icons::FOLDER_PLUS)).clicked() {
                    self.new_folder(outliner, folder);
                    ui.close_menu();
                }
                if ui.button(format!("{}  Rename", icons::PENCIL_SIMPLE)).clicked() {
                    outliner.renaming = Some((node.clone(), file_name(folder).to_owned()));
                    ui.close_menu();
                }
                let save = egui::Button::new(format!("{}  Save as asset", icons::PACKAGE));
                let hint = "Everything in it, to place again from the Content Browser";
                if ui.add_enabled(count > 0, save).on_hover_text(hint).clicked() {
                    let inside = |i: &&Item| after_move(&i.folder, folder, "").is_some();
                    let entities = self.items.iter().filter(inside).map(|i| i.entity).collect();
                    self.action = Some(Action::SaveAsset(entities, file_name(folder).to_owned()));
                    ui.close_menu();
                }
                ui.separator();
                if ui
                    .button(format!("{}  Remove folder", icons::TRASH))
                    .on_hover_text("What's in it moves up")
                    .clicked()
                {
                    self.action = Some(Action::RemoveFolder(folder.to_owned()));
                    ui.close_menu();
                }
            });
        }
        if open {
            self.contents(ui, outliner, folder, depth + 1, selected);
        }
    }

    fn new_folder(&mut self, outliner: &mut Outliner, at: &str) {
        let name = free_name("New Folder", |name| self.folders.contains(&join(at, name)));
        let path = join(at, &name);
        let mut around = at;
        while !around.is_empty() {
            outliner.open.insert(Node::Folder(around.to_owned()));
            around = parent(around);
        }
        outliner.search.clear();
        outliner.renaming = Some((Node::Folder(path.clone()), name));
        self.action = Some(Action::NewFolder(path));
    }

    fn object(
        &mut self,
        ui: &mut egui::Ui,
        outliner: &mut Outliner,
        item: &Item,
        depth: usize,
        selected: &mut Option<Entity>,
    ) {
        let node = Node::Object(item.entity);
        if let Some((_, text)) = outliner.renaming.as_mut().filter(|(n, _)| *n == node) {
            if let Some(done) = rename_field(ui, depth, text) {
                let name = text.trim().to_owned();
                outliner.renaming = None;
                if done && !name.is_empty() && name != item.name {
                    self.action = Some(Action::Rename(item.entity, name));
                }
            }
            return;
        }
        let open = item.has_parts.then(|| outliner.open.contains(&node));
        let row = Row {
            depth,
            open,
            icon: item.icon,
            color: item.color,
            text: &item.name,
            note: "",
            selected: *selected == Some(item.entity),
        };
        let (response, arrow) = row.show(ui, egui::Id::new(("outliner", &node)));
        if outliner.reveal && *selected == Some(item.entity) {
            response.scroll_to_me(None);
            outliner.reveal = false;
        }
        if arrow {
            if !outliner.open.remove(&node) {
                outliner.open.insert(node.clone());
            }
        } else if response.clicked() || response.secondary_clicked() {
            *selected = Some(item.entity);
            outliner.shown = *selected;
            outliner.folder = None;
        }
        if item.in_level && self.editing {
            if response.double_clicked() && !arrow {
                outliner.renaming = Some((node.clone(), item.name.clone()));
            }
            response.dnd_set_drag_payload(node.clone());
            if response.dragged() {
                theme::drag_label(ui, item.icon, &item.name);
            }
            response.context_menu(|ui| self.object_menu(ui, outliner, item));
        }
        if open == Some(true) {
            for part in (self.parts)(item.entity) {
                self.object(ui, outliner, &part, depth + 1, selected);
            }
        }
    }

    fn object_menu(&mut self, ui: &mut egui::Ui, outliner: &mut Outliner, item: &Item) {
        let mut chosen = None;
        let mut entry = |ui: &mut egui::Ui, icon: &str, label: &str, keys: &str, action: Option<Action>| {
            let button = egui::Button::new(format!("{icon}  {label}")).shortcut_text(keys);
            let clicked = ui.add(button).clicked();
            if clicked {
                chosen = action;
                ui.close_menu();
            }
            clicked
        };
        if entry(ui, icons::PENCIL_SIMPLE, "Rename", "F2", None) {
            outliner.renaming = Some((Node::Object(item.entity), item.name.clone()));
        }
        entry(ui, icons::COPY, "Duplicate", "Ctrl+D", Some(Action::Duplicate(item.entity)));
        let save = Action::SaveAsset(vec![item.entity], item.name.clone());
        entry(ui, icons::PACKAGE, "Save as asset", "", Some(save));
        ui.menu_button(format!("{}  Move to", icons::FOLDER), |ui| {
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for folder in std::iter::once("").chain(self.folders.iter().map(String::as_str)) {
                    let name = if folder.is_empty() { "No folder" } else { folder };
                    if folder != item.folder && ui.button(name).clicked() {
                        self.action = Some(Action::MoveObject(item.entity, folder.to_owned()));
                        ui.close_menu();
                    }
                }
            });
        });
        ui.separator();
        entry(ui, icons::TRASH, "Delete", "Del", Some(Action::Delete(item.entity)));
        self.action = chosen.or(self.action.take());
    }
}

fn panel(
    ui: &mut egui::Ui,
    outliner: &mut Outliner,
    items: &[Item],
    folders: &[String],
    parts: &dyn Fn(Entity) -> Vec<Item>,
    selected: &mut Option<Entity>,
    editing: bool,
) -> Option<Action> {
    let mut view = View { items, folders, parts, editing, search: String::new(), action: None };

    // Selected somewhere else: open its folders and show it.
    if outliner.shown != *selected {
        outliner.shown = *selected;
        if let Some(item) = items.iter().find(|i| Some(i.entity) == *selected) {
            let mut folder = item.folder.as_str();
            while !folder.is_empty() {
                outliner.open.insert(Node::Folder(folder.to_owned()));
                folder = parent(folder);
            }
            outliner.reveal = true;
        }
    }

    theme::panel_title(ui, "Outliner", |ui| {
        ui.menu_button(egui::RichText::new(icons::DOTS_THREE_VERTICAL).size(16.0), |ui| {
            if ui
                .add_enabled(editing, egui::Button::new("Sort loose objects into folders"))
                .on_hover_text("Lights, Sounds, Props and so on. Undo works.")
                .clicked()
            {
                view.action = Some(Action::SortLoose);
                ui.close_menu();
            }
            if ui.button("Open all folders").clicked() {
                outliner.open.extend(folders.iter().cloned().map(Node::Folder));
                ui.close_menu();
            }
            if ui.button("Close all folders").clicked() {
                outliner.open.clear();
                ui.close_menu();
            }
        });
        let button = theme::icon_button(ui, icons::FOLDER_PLUS, "New folder, inside the selected one");
        if button.clicked() && editing {
            let at = outliner.folder.clone().filter(|f| folders.contains(f)).unwrap_or_default();
            view.new_folder(outliner, &at);
        }
    });
    theme::search_field(ui, &mut outliner.search, "Search", f32::INFINITY);
    ui.add_space(2.0);
    view.search = outliner.search.trim().to_lowercase();

    let height = ui.available_height() - 22.0;
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .max_height(height)
        .show(ui, |ui| {
            let top = ui.cursor().top();
            view.contents(ui, outliner, "", 0, selected);
            // The empty space below: deselect, or drop to take out of a folder.
            let rest = egui::vec2(ui.available_width(), (height - (ui.cursor().top() - top) - 8.0).max(32.0));
            let (_, space) = ui.allocate_exact_size(rest, egui::Sense::click());
            if space.clicked() {
                *selected = None;
                outliner.folder = None;
            }
            view.take_drop(ui, &space, "");
        });
    let total = items.iter().filter(|i| i.in_level).count();
    let shown = items.iter().filter(|i| i.in_level && view.matches(i)).count();
    let text = if shown == total { format!("{total} objects") } else { format!("{shown} of {total} objects") };
    ui.label(egui::RichText::new(text).size(11.5).color(theme::TEXT_DIM));

    if editing && !ui.ctx().wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::F2)) {
        if let Some(item) = items.iter().find(|i| Some(i.entity) == *selected && i.in_level) {
            outliner.renaming = Some((Node::Object(item.entity), item.name.clone()));
        } else if let Some(folder) = outliner.folder.clone() {
            outliner.renaming = Some((Node::Folder(folder.clone()), file_name(&folder).to_owned()));
        }
    }
    view.action
}

#[allow(clippy::type_complexity)]
pub fn ui_outliner(
    mut contexts: EguiContexts,
    mut state: ResMut<EditorState>,
    mut commands: Commands,
    mode: Res<State<EngineMode>>,
    folders: Res<LevelFolders>,
    roots: Query<
        (
            Entity,
            &Name,
            Option<&LevelObject>,
            Option<&Folder>,
            Option<&ListOrder>,
            Has<ActorData>,
            Has<Children>,
        ),
        (Without<ChildOf>, Without<EditorHidden>, Without<BlobShadowDecal>),
    >,
    names: Query<(Option<&Name>, Has<Children>)>,
    children: Query<&Children>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else {
        return; // window closed / not ready
    };
    let editing = *mode.get() == EngineMode::Editing;
    let mut found: Vec<_> = roots
        .iter()
        // Helpers of the engine only get in the way while editing.
        .filter(|(_, _, object, ..)| object.is_some() || !editing)
        .map(|(entity, name, object, folder, order, actor, has_parts)| {
            let (icon, color) = match object {
                Some(object) => look_of(&object.0, actor),
                None => (icons::CIRCLE_DASHED, theme::TEXT_DIM),
            };
            let item = Item {
                entity,
                name: name.to_string(),
                folder: folder.map(|f| f.0.clone()).unwrap_or_default(),
                icon,
                color,
                has_parts,
                in_level: object.is_some(),
            };
            (object.is_none(), order.copied(), item)
        })
        .collect();
    found.sort_by_key(|(helper, order, item)| (*helper, *order, item.entity));
    let items: Vec<Item> = found.into_iter().map(|(_, _, item)| item).collect();
    let used = items.iter().map(|i| i.folder.as_str());
    let folders = all_folders(used.chain(folders.0.iter().map(String::as_str)));

    let parts = |entity: Entity| {
        let parts = children.get(entity).map(|c| c.to_vec()).unwrap_or_default();
        let item = |entity: Entity| {
            let (name, has_parts) = names.get(entity).ok()?;
            Some(Item {
                entity,
                name: name.map_or_else(|| format!("Part {}", entity.index()), |n| n.to_string()),
                folder: String::new(),
                icon: icons::DOT_OUTLINE,
                color: theme::TEXT_DIM,
                has_parts,
                in_level: false,
            })
        };
        parts.into_iter().filter_map(item).collect()
    };

    let state = &mut *state;
    let mut action = None;
    egui::SidePanel::left("outliner").default_width(270.0).min_width(180.0).resizable(true).show(ctx, |ui| {
        action =
            panel(ui, &mut state.outliner, &items, &folders, &parts, &mut state.selected, editing);
    });
    if let Some(action) = action {
        commands.queue(move |world: &mut World| apply(world, action));
    }
}

// ---------------------------------------------------------------------------
// What the actions do
// ---------------------------------------------------------------------------

fn set_folder(world: &mut World, entity: Entity, folder: &str) {
    let Ok(mut entity) = world.get_entity_mut(entity) else { return };
    if folder.is_empty() {
        entity.remove::<Folder>();
    } else {
        entity.insert(Folder(folder.to_owned()));
    }
}

fn names_in(world: &mut World) -> HashSet<String> {
    let mut names = world.query_filtered::<&Name, With<LevelObject>>();
    names.iter(world).map(|n| n.to_string()).collect()
}

/// Spawns copies of `objects`, with names nobody has yet, and selects the first.
/// More than one get a folder of their own.
pub fn add_objects(world: &mut World, mut objects: Vec<LevelObjectData>, group: &str) {
    let mut taken = names_in(world);
    let around = world.resource::<EditorState>().outliner.folder.clone().unwrap_or_default();
    let folder = if objects.len() > 1 {
        let mut folders = world.query::<&Folder>();
        let used: HashSet<String> = folders.iter(world).map(|f| f.0.clone()).collect();
        join(&around, &free_name(group, |name| used.contains(&join(&around, name))))
    } else {
        around
    };
    for object in &mut objects {
        object.name = free_name(&object.name, |name| taken.contains(name));
        taken.insert(object.name.clone());
        if object.folder.is_empty() {
            object.folder.clone_from(&folder);
        }
    }
    let mut first = None;
    for object in &objects {
        let entity = spawn_object(world, object);
        first.get_or_insert(entity);
        if object.static_geometry {
            // New geometry has no baked light yet.
            world.resource_mut::<ps2_engine::bake::BakeCountdown>().0 = Some(3);
        }
    }
    world.resource_mut::<EditorState>().selected = first;
}

pub fn duplicate(world: &mut World, entity: Entity) {
    let Some(mut data) = world.get_entity(entity).ok().and_then(object_data) else { return };
    // Next to it, or it would look as if nothing happened.
    data.transform.translation[0] += 0.5;
    let taken = names_in(world);
    data.name = free_name(&data.name, |name| taken.contains(name));
    let static_geometry = data.static_geometry;
    place_object(&mut world.commands(), data);
    if static_geometry {
        world.resource_mut::<ps2_engine::bake::BakeCountdown>().0 = Some(3);
    }
}

fn apply(world: &mut World, action: Action) {
    match action {
        Action::Rename(entity, name) => {
            if let Ok(mut entity) = world.get_entity_mut(entity) {
                entity.insert(Name::new(name));
            }
        }
        Action::Duplicate(entity) => duplicate(world, entity),
        Action::Delete(entity) => {
            if let Ok(entity) = world.get_entity_mut(entity) {
                entity.despawn();
            }
            world.resource_mut::<EditorState>().selected = None;
        }
        Action::MoveObject(entity, folder) => set_folder(world, entity, &folder),
        Action::NewFolder(path) => {
            world.resource_mut::<EditorState>().outliner.folder = Some(path.clone());
            world.resource_mut::<LevelFolders>().0.push(path);
        }
        Action::MoveFolder { from, to } => move_folder(world, &from, &to),
        Action::RemoveFolder(path) => move_folder(world, &path, parent(&path)),
        Action::SortLoose => {
            let mut objects = world.query_filtered::<Entity, (With<LevelObject>, Without<Folder>)>();
            let loose: Vec<Entity> = objects.iter(world).collect();
            for entity in loose {
                if let Some(data) = object_data(world.entity(entity)) {
                    set_folder(world, entity, group_of(&data));
                }
            }
        }
        Action::SaveAsset(entities, name) => save_asset(world, &entities, &name),
    }
}

/// To "" for a folder at the top that goes away.
fn move_folder(world: &mut World, from: &str, to: &str) {
    let correct = |path: &str| {
        after_move(path, from, to).map(|new| new.trim_start_matches('/').to_owned())
    };
    let mut objects = world.query::<(Entity, &Folder)>();
    let moved: Vec<(Entity, String)> =
        objects.iter(world).filter_map(|(e, f)| Some((e, correct(&f.0)?))).collect();
    for (entity, folder) in moved {
        set_folder(world, entity, &folder);
    }
    let mut folders = world.resource_mut::<LevelFolders>();
    for folder in &mut folders.0 {
        if let Some(new) = correct(folder) {
            *folder = new;
        }
    }
    folders.0.retain(|f| !f.is_empty());
    folders.0.sort();
    folders.0.dedup();
    let outliner = &mut world.resource_mut::<EditorState>().outliner;
    outliner.open = std::mem::take(&mut outliner.open)
        .into_iter()
        .map(|node| match node {
            Node::Folder(path) => Node::Folder(correct(&path).unwrap_or(path)),
            object => object,
        })
        .collect();
    outliner.folder = outliner.folder.take().map(|f| correct(&f).unwrap_or(f)).filter(|f| !f.is_empty());
}

/// Saves objects as a prefab in the folder the Content Browser shows.
fn save_asset(world: &mut World, entities: &[Entity], name: &str) {
    let mut entities: Vec<Entity> =
        entities.iter().copied().filter(|e| world.get_entity(*e).is_ok()).collect();
    entities.sort_by_key(|e| world.get::<ListOrder>(*e).copied());
    let objects: Vec<_> = entities.iter().filter_map(|e| object_data(world.entity(*e))).collect();
    let root = assets_root();
    let safe = |c: char| if c.is_alphanumeric() || " _-()".contains(c) { c } else { '-' };
    let name: String = name.chars().map(safe).collect();
    let mut state = world.resource_mut::<EditorState>();
    let folder = state.content.folder_for_new_files();
    let file = |name: &str| join(&folder, &format!("{name}.{PREFAB_EXTENSION}"));
    let name = free_name(name.trim(), |name| root.join(file(name)).exists());
    let path = file(&name);
    match Prefab::new(objects).save(&root.join(&path)) {
        Ok(()) => {
            state.content.reveal(&path);
            state.status = format!("Saved {path}");
        }
        Err(e) => state.status = format!("Can't save the asset: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        let mut world = World::new();
        world.init_resource::<EditorState>();
        world.init_resource::<LevelFolders>();
        world.init_resource::<ps2_engine::bake::BakeCountdown>();
        world
    }

    fn add(world: &mut World, name: &str, folder: &str) -> Entity {
        let data = LevelObjectData::new(name, Transform::IDENTITY, ObjectKind::Empty).in_folder(folder);
        spawn_object(world, &data)
    }

    fn folder_of(world: &World, entity: Entity) -> &str {
        world.get::<Folder>(entity).map_or("", |f| &f.0)
    }

    #[test]
    fn folders_can_be_renamed_moved_and_removed() {
        let mut world = world();
        let lamp = add(&mut world, "Lamp", "Kitchen/Lights");
        let other = add(&mut world, "Other", "Kitchenette");
        apply(&mut world, Action::NewFolder("Kitchen/Empty".into()));
        apply(&mut world, Action::MoveFolder { from: "Kitchen".into(), to: "Home/Kitchen".into() });
        assert_eq!(folder_of(&world, lamp), "Home/Kitchen/Lights");
        assert_eq!(folder_of(&world, other), "Kitchenette");
        assert_eq!(world.resource::<LevelFolders>().0, ["Home/Kitchen/Empty"]);
        // Contents move up, out of the top folder too.
        apply(&mut world, Action::RemoveFolder("Home/Kitchen".into()));
        assert_eq!(folder_of(&world, lamp), "Home/Lights");
        apply(&mut world, Action::RemoveFolder("Home".into()));
        assert_eq!(folder_of(&world, lamp), "Lights");
        apply(&mut world, Action::RemoveFolder("Lights".into()));
        assert_eq!(folder_of(&world, lamp), "");
        apply(&mut world, Action::SortLoose);
        assert_eq!((folder_of(&world, lamp), folder_of(&world, other)), ("Events", "Kitchenette"));
    }

    #[test]
    fn placed_objects_get_free_names_and_stay_together() {
        let mut world = world();
        add(&mut world, "Lamp", "");
        let lamp = |name: &str| LevelObjectData::new(name, Transform::IDENTITY, ObjectKind::Empty);
        add_objects(&mut world, vec![lamp("Lamp")], "Lamp");
        let first = world.resource::<EditorState>().selected.unwrap();
        assert_eq!(world.get::<Name>(first).unwrap().as_str(), "Lamp 2");
        assert_eq!(folder_of(&world, first), "");
        for expected in ["Neon", "Neon 2"] {
            add_objects(&mut world, vec![lamp("Tube"), lamp("Glow")], "Neon");
            let first = world.resource::<EditorState>().selected.unwrap();
            assert_eq!(folder_of(&world, first), expected);
        }
    }

    struct Test {
        ctx: egui::Context,
        outliner: Outliner,
        items: Vec<Item>,
        folders: Vec<String>,
        selected: Option<Entity>,
        time: f64,
    }

    impl Test {
        fn new() -> Self {
            let item = |i: u32, name: &str, folder: &str| Item {
                entity: Entity::from_raw(i),
                name: name.into(),
                folder: folder.into(),
                icon: icons::CUBE,
                color: theme::TEXT,
                has_parts: false,
                in_level: true,
            };
            let ctx = egui::Context::default();
            ctx.set_fonts(theme::fonts());
            let mut test = Self {
                ctx,
                outliner: Outliner::default(),
                items: vec![item(1, "Fridge", "Kitchen"), item(2, "Loose", "")],
                folders: vec!["Attic".into(), "Kitchen".into()],
                selected: None,
                time: 0.0,
            };
            (0..3).for_each(|_| drop(test.frame(vec![])));
            test
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> (Option<Action>, Vec<(String, egui::Pos2)>) {
            self.time += 0.01;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 600.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let Self { ctx, outliner, items, folders, selected, .. } = self;
            let mut action = None;
            let output = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let new = panel(ui, outliner, items, folders, &|_| vec![], selected, true);
                    action = new.or(action.take());
                });
            });
            let texts = output.shapes.iter().filter_map(|shape| match &shape.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().to_owned(), t.pos + t.galley.size() / 2.0))
                }
                _ => None,
            });
            (action, texts.collect())
        }

        fn find(&mut self, text: &str) -> Option<egui::Pos2> {
            self.frame(vec![]).1.iter().find(|(t, _)| t == text).map(|(_, at)| *at)
        }

        fn drag(&mut self, from: egui::Pos2, to: egui::Pos2) -> Option<Action> {
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: default(),
            };
            self.frame(vec![egui::Event::PointerMoved(from)]);
            self.frame(vec![button(from, true)]);
            for step in [0.3, 0.7, 1.0] {
                self.frame(vec![egui::Event::PointerMoved(from.lerp(to, step))]);
            }
            self.frame(vec![button(to, false)]).0
        }

        fn click(&mut self, at: egui::Pos2) -> Option<Action> {
            self.time += 1.0; // not a double click
            self.drag(at, at)
        }
    }

    #[test]
    fn fold_select_and_drag_into_a_folder() {
        let mut test = Test::new();
        assert!(test.find("Fridge").is_none(), "folders start closed");
        let kitchen = test.find("Kitchen").unwrap();
        // The folder's arrow.
        test.click(egui::pos2(20.0, kitchen.y));
        let fridge = test.find("Fridge").unwrap();
        test.click(fridge);
        assert_eq!(test.selected, Some(Entity::from_raw(1)));

        let (loose, attic) = (test.find("Loose").unwrap(), test.find("Attic").unwrap());
        let moved = Action::MoveObject(Entity::from_raw(2), "Attic".into());
        assert_eq!(test.drag(loose, attic), Some(moved));
        let moved = Action::MoveFolder { from: "Attic".into(), to: "Kitchen/Attic".into() };
        assert_eq!(test.drag(attic, kitchen), Some(moved));
        // Out of its folder, into the space below.
        let moved = Action::MoveObject(Entity::from_raw(1), String::new());
        assert_eq!(test.drag(fridge, egui::pos2(150.0, 500.0)), Some(moved));
    }

    #[test]
    fn selecting_in_the_viewport_opens_the_folder() {
        let mut test = Test::new();
        test.selected = Some(Entity::from_raw(1));
        test.frame(vec![]);
        assert!(test.find("Fridge").is_some());
    }

    #[test]
    fn double_click_renames() {
        let mut test = Test::new();
        let loose = test.find("Loose").unwrap();
        test.drag(loose, loose);
        test.drag(loose, loose);
        test.frame(vec![]);
        test.frame(vec![egui::Event::Text("Lamp".into())]);
        let enter = egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: default(),
        };
        let action = test.frame(vec![enter]).0;
        assert_eq!(action, Some(Action::Rename(Entity::from_raw(2), "Lamp".into())));
    }
}
