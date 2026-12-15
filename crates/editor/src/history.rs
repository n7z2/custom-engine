//! Undo / redo.
//!
//! Nothing registers its edits here. Whenever the user isn't in the middle of
//! one (mouse button down, typing in a field), the level objects and world
//! settings are compared with the last known state, and any difference becomes
//! one undo step. Gizmo drags, Details edits, adding and deleting all work the
//! same way, and so will new tools.
//!
//! Like level files, this only covers root objects: edits to a model's
//! children can't be undone. Sequencer playback and Play mode aren't recorded.

use std::collections::BTreeMap;

use bevy::{input::InputSystem, prelude::*};
use bevy_egui::{egui, EguiContexts};
use ps2_engine::{
    bake::BakeCountdown,
    level::{apply_object, object_data, EnvironmentData},
    prelude::*,
};

use crate::ui::EditorState;

const MAX_STEPS: usize = 200;

pub struct HistoryPlugin;

impl Plugin for HistoryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EditorHistory>()
            .add_systems(
                PreUpdate,
                (read_input, update_history)
                    .chain()
                    .after(InputSystem)
                    .run_if(in_state(EngineMode::Editing)),
            )
            .add_systems(OnExit(EngineMode::Playing), |mut h: ResMut<EditorHistory>| {
                h.ignore_changes = true;
            });
    }
}

/// Identifies an object across delete + undo, where its `Entity` changes.
#[derive(Component, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct HistoryId(u64);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HistoryRequest {
    Undo,
    Redo,
}

#[derive(Clone, Debug, PartialEq)]
struct Change<T> {
    before: T,
    after: T,
}

impl<T> Change<T> {
    fn target(&self, request: HistoryRequest) -> &T {
        match request {
            HistoryRequest::Undo => &self.before,
            HistoryRequest::Redo => &self.after,
        }
    }
}

#[derive(Debug)]
struct Step {
    id: u64,
    label: String,
    /// `None` = the object doesn't exist on that side of the step.
    objects: Vec<(HistoryId, Change<Option<LevelObjectData>>)>,
    environment: Option<Change<EnvironmentData>>,
    folders: Option<Change<LevelFolders>>,
}

struct Snapshot {
    objects: BTreeMap<HistoryId, LevelObjectData>,
    environment: EnvironmentData,
    folders: LevelFolders,
}

#[derive(Default)]
struct Ids {
    next: u64,
    /// Where each object was in the list, to put it back there.
    order: BTreeMap<HistoryId, ListOrder>,
}

#[derive(Resource, Default)]
pub struct EditorHistory {
    /// Set by the menu or hotkeys, handled next frame.
    pub request: Option<HistoryRequest>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    baseline: Option<Snapshot>,
    ids: Ids,
    generation: u32,
    /// The user is mid-edit; wait so a whole drag becomes one step.
    busy: bool,
    /// Something other than the user changed objects; don't record it.
    ignore_changes: bool,
    /// The sequencer posed objects since the last run.
    posed: bool,
    next_step: u64,
    /// The state from before the first step that can still be undone.
    base: u64,
    /// The step after which the level was saved or opened.
    saved: u64,
    /// `CurrentLevel::saves` at that time.
    saves: u32,
    /// Look for changes now, even in the middle of an edit.
    pub look_now: bool,
    /// The level opened now has changes its file doesn't have.
    pub opens_unsaved: bool,
}

impl EditorHistory {
    /// What the next undo / redo would affect, e.g. "Move TV".
    pub fn next_label(&self, request: HistoryRequest) -> Option<&str> {
        let stack = match request {
            HistoryRequest::Undo => &self.undo,
            HistoryRequest::Redo => &self.redo,
        };
        stack.last().map(|s| s.label.as_str())
    }

    /// Whether the level differs from its file. Undoing back to what was saved
    /// counts as saved.
    pub fn unsaved(&self) -> bool {
        self.step() != self.saved
    }

    /// Which state the level is in: the last step done.
    pub fn step(&self) -> u64 {
        self.undo.last().map_or(self.base, |step| step.id)
    }

    pub fn busy(&self) -> bool {
        self.busy
    }

    /// "Don't save": what changed may be lost.
    pub fn forget_changes(&mut self) {
        self.saved = self.step();
    }

    fn new_id(&mut self) -> u64 {
        self.next_step += 1;
        self.next_step
    }

    /// Changes every remembered object, without that becoming a step.
    pub fn for_each_object(&mut self, mut change: impl FnMut(&mut LevelObjectData)) {
        for step in self.undo.iter_mut().chain(&mut self.redo) {
            for (_, Change { before, after }) in &mut step.objects {
                before.iter_mut().chain(after).for_each(&mut change);
            }
        }
        if let Some(baseline) = &mut self.baseline {
            baseline.objects.values_mut().for_each(change);
        }
    }
}

/// Builds an object again from `data` where [`apply_object`] can't change it in
/// place (another model file), keeping its undo steps and its place in the
/// Outliner. Gives the new entity.
pub fn rebuild_object(world: &mut World, entity: Entity, data: &LevelObjectData) -> Entity {
    let id = world.get::<HistoryId>(entity).copied();
    let order = world.get::<ListOrder>(entity).copied();
    world.entity_mut(entity).despawn();
    if let Some(mut state) = world.get_resource_mut::<EditorState>() {
        state.selected.remove(entity);
    }
    let new = spawn_object(world, data);
    if let Some(id) = id {
        world.entity_mut(new).insert(id);
    }
    if let Some(order) = order {
        world.entity_mut(new).insert(order);
    }
    // A fresh mesh has no baked lighting yet.
    if let (true, Some(mut bake)) = (data.static_geometry, world.get_resource_mut::<BakeCountdown>()) {
        bake.0 = Some(3);
    }
    new
}

fn read_input(
    mouse: Res<ButtonInput<MouseButton>>,
    mut contexts: EguiContexts,
    mut history: ResMut<EditorHistory>,
) {
    let ctx = contexts.try_ctx_mut();
    history.busy = ctx.is_some_and(|c| is_busy(c)) || mouse.get_pressed().next().is_some();
    // Ctrl+Z and Ctrl+Y are Edit > Undo and Redo (`menu::menu_shortcuts`).
}

/// Whether the user is in the middle of an edit as egui sees it: typing in a
/// field, or picking a colour (the whole pick is one step, or none if it's
/// cancelled: `colour_picker`).
fn is_busy(ctx: &egui::Context) -> bool {
    ctx.wants_keyboard_input() || crate::colour_picker::is_open(ctx)
}

fn update_history(world: &mut World) {
    world.resource_scope(|world, mut history: Mut<EditorHistory>| {
        let history = &mut *history;

        // A different level was opened: old steps no longer apply.
        let generation = world.resource::<CurrentLevel>().generation;
        if generation != history.generation {
            history.generation = generation;
            history.undo.clear();
            history.redo.clear();
            history.baseline = None;
            history.request = None;
            history.base = history.new_id();
            // 0 is never the id of a step.
            let unsaved = std::mem::take(&mut history.opens_unsaved);
            history.saved = if unsaved { 0 } else { history.base };
            history.saves = world.resource::<CurrentLevel>().saves;
        }
        let saves = world.resource::<CurrentLevel>().saves;
        let just_saved = std::mem::replace(&mut history.saves, saves) != saves;
        let look_now = std::mem::take(&mut history.look_now) || just_saved;

        // The sequencer poses objects later this frame (in `Update`), so what
        // it changes shows up, and is ignored, on the next run.
        let sequence = world.resource::<ActiveSequence>();
        let animating = sequence.playing || sequence.scrubbed;
        if std::mem::take(&mut history.ignore_changes) {
            history.baseline = None;
        }
        if std::mem::replace(&mut history.posed, animating) {
            accept_sequence_pose(world, history);
        }

        let request = history.request.take();
        if history.busy && !look_now && request.is_none() && history.baseline.is_some() {
            return;
        }
        record_changes(world, history);
        if just_saved {
            history.saved = history.step();
        }
        if let Some(request) = request {
            apply_step(world, history, request);
        }
    });
}

/// Takes over the transforms the sequencer set, so they aren't mistaken for
/// edits. Anything else that changed meanwhile is still the user's doing.
fn accept_sequence_pose(world: &mut World, history: &mut EditorHistory) {
    let Some(baseline) = &mut history.baseline else {
        return;
    };
    let mut query = world.query::<(&HistoryId, &Name, &Transform)>();
    let tracks = &world.resource::<ActiveSequence>().sequence.tracks;
    for (id, name, transform) in query.iter(world) {
        let is_animated = tracks.iter().any(|track| {
            track.target_id.is_none() && track.target.last().is_some_and(|t| t == name.as_str())
        });
        if let Some(object) = baseline.objects.get_mut(id).filter(|_| is_animated) {
            object.transform = transform.into();
        }
    }
}

fn take_snapshot(world: &mut World, ids: &mut Ids) -> Snapshot {
    let folders = world.get_resource::<LevelFolders>().cloned().unwrap_or_default();
    let mut query = world
        .query_filtered::<(Entity, Option<&HistoryId>), (With<LevelObject>, Without<ChildOf>)>();
    let found: Vec<_> = query.iter(world).map(|(e, id)| (e, id.copied())).collect();
    let mut objects = BTreeMap::new();
    for (entity, id) in found {
        let id = id.unwrap_or_else(|| {
            let id = HistoryId(ids.next);
            ids.next += 1;
            world.entity_mut(entity).insert(id);
            id
        });
        if let Some(order) = world.get::<ListOrder>(entity) {
            ids.order.insert(id, *order);
        }
        if let Some(data) = object_data(world.entity(entity)) {
            objects.insert(id, data);
        }
    }
    Snapshot {
        objects,
        environment: world.resource::<Ps2Environment>().into(),
        folders,
    }
}

/// Turns everything that changed since the last call into one undo step.
fn record_changes(world: &mut World, history: &mut EditorHistory) {
    let now = take_snapshot(world, &mut history.ids);
    let Some(old) = history.baseline.take() else {
        history.baseline = Some(now);
        return;
    };

    let mut objects = Vec::new();
    for (id, before) in &old.objects {
        let after = now.objects.get(id);
        if after != Some(before) {
            objects.push((
                *id,
                Change {
                    before: Some(before.clone()),
                    after: after.cloned(),
                },
            ));
        }
    }
    for (id, after) in &now.objects {
        if !old.objects.contains_key(id) {
            objects.push((
                *id,
                Change {
                    before: None,
                    after: Some(after.clone()),
                },
            ));
        }
    }
    let environment = (old.environment != now.environment).then(|| Change {
        before: old.environment,
        after: now.environment.clone(),
    });
    let folders = (old.folders != now.folders).then(|| Change {
        before: old.folders,
        after: now.folders.clone(),
    });
    history.baseline = Some(now);

    if objects.is_empty() && environment.is_none() && folders.is_none() {
        return;
    }
    let label = match &folders {
        Some(_) => "Change folders".into(),
        None => step_label(&objects),
    };
    debug!("Undo step: {label}");
    history.redo.clear();
    let id = history.new_id();
    history.undo.push(Step {
        id,
        label,
        objects,
        environment,
        folders,
    });
    if history.undo.len() > MAX_STEPS {
        history.base = history.undo.remove(0).id;
    }
}

fn step_label(objects: &[(HistoryId, Change<Option<LevelObjectData>>)]) -> String {
    match objects {
        [] => "World Settings".into(),
        [(_, change)] => match (&change.before, &change.after) {
            (None, Some(o)) => format!("Add {}", o.name),
            (Some(o), None) => format!("Delete {}", o.name),
            (Some(a), Some(b)) if a.name != b.name => format!("Rename {}", a.name),
            (Some(a), Some(b)) if a.folder != b.folder => match b.folder.as_str() {
                "" => format!("Move {} out of its folder", b.name),
                folder => format!("Move {} to {folder}", b.name),
            },
            (Some(a), Some(b)) if a.transform != b.transform => format!("Move {}", b.name),
            (Some(a), Some(b)) if a.hidden_in_editor != b.hidden_in_editor => {
                format!("{} {}", if b.hidden_in_editor { "Hide" } else { "Show" }, b.name)
            }
            (Some(a), Some(b)) if a.locked != b.locked => {
                format!("{} {}", if b.locked { "Lock" } else { "Unlock" }, b.name)
            }
            (_, Some(o)) => format!("Edit {}", o.name),
            (None, None) => "Edit".into(),
        },
        many => {
            let verb = if many.iter().all(|(_, c)| c.before.is_none()) {
                "Add"
            } else if many.iter().all(|(_, c)| c.after.is_none()) {
                "Delete"
            } else {
                "Edit"
            };
            format!("{verb} {} objects", many.len())
        }
    }
}

fn apply_step(world: &mut World, history: &mut EditorHistory, request: HistoryRequest) {
    let (verb, step) = match request {
        HistoryRequest::Undo => ("Undo", history.undo.pop()),
        HistoryRequest::Redo => ("Redo", history.redo.pop()),
    };
    let Some(step) = step else {
        world.resource_mut::<EditorState>().toasts.info(format!("Nothing to {}", verb.to_lowercase()));
        return;
    };

    if let Some(change) = &step.environment {
        *world.resource_mut::<Ps2Environment>() = change.target(request).into();
    }

    if let Some(change) = &step.folders {
        world.insert_resource(change.target(request).clone());
    }

    let entities: BTreeMap<HistoryId, Entity> = world
        .query::<(&HistoryId, Entity)>()
        .iter(world)
        .map(|(id, e)| (*id, e))
        .collect();
    let mut rebake = false;
    let mut returned = Vec::new();
    for (id, change) in &step.objects {
        let existing = entities.get(id).copied();
        let Some(data) = change.target(request) else {
            if let Some(e) = existing {
                world.entity_mut(e).despawn();
                world.resource_mut::<EditorState>().selected.remove(e);
            }
            continue;
        };
        if existing.is_some_and(|e| apply_object(world, e, data)) {
            continue;
        }
        // Deleted (or has to be rebuilt): spawn it again under the same id.
        if let Some(e) = existing {
            world.entity_mut(e).despawn();
        }
        let e = spawn_object(world, data);
        world.entity_mut(e).insert(*id);
        if let Some(order) = history.ids.order.get(id) {
            world.entity_mut(e).insert(*order);
        }
        returned.push(e);
        // A fresh mesh has no baked lighting yet.
        rebake |= data.static_geometry;
    }
    if !returned.is_empty() {
        world.resource_mut::<EditorState>().selected.set(returned);
    }
    if rebake {
        world.resource_mut::<BakeCountdown>().0 = Some(3);
    }

    world.resource_mut::<EditorState>().toasts.info(format!("{verb}: {}", step.label));
    match request {
        HistoryRequest::Undo => history.redo.push(step),
        HistoryRequest::Redo => history.undo.push(step),
    }
    // What we just did isn't a new edit.
    history.baseline = Some(take_snapshot(world, &mut history.ids));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_world() -> World {
        let mut world = World::new();
        world.init_resource::<EditorHistory>();
        world.init_resource::<EditorState>();
        world.init_resource::<CurrentLevel>();
        world.init_resource::<ActiveSequence>();
        world.init_resource::<Ps2Environment>();
        world.init_resource::<BakeCountdown>();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<Ps2Material>>();
        world
    }

    fn cube() -> LevelObjectData {
        let kind = ObjectKind::Primitive {
            shape: Shape::Cuboid { size: [1.0; 3] },
            color: [1.0; 4],
            texture: None,
            vertex_color_is_lighting: true,
            glow: false,
        };
        LevelObjectData::new("Cube", Transform::IDENTITY, kind).with_static()
    }

    fn request(world: &mut World, request: HistoryRequest) {
        world.resource_mut::<EditorHistory>().request = Some(request);
        update_history(world);
    }
    fn undo(world: &mut World) {
        request(world, HistoryRequest::Undo);
    }
    fn redo(world: &mut World) {
        request(world, HistoryRequest::Redo);
    }
    fn steps(world: &World) -> (usize, usize) {
        let h = world.resource::<EditorHistory>();
        (h.undo.len(), h.redo.len())
    }
    fn objects(world: &mut World) -> Vec<LevelObjectData> {
        ps2_engine::level::collect_level(world, "test").objects
    }
    fn set_x(world: &mut World, e: Entity, x: f32) {
        world.get_mut::<Transform>(e).unwrap().translation.x = x;
    }

    #[test]
    fn add_move_delete_round_trip() {
        let mut world = test_world();
        update_history(&mut world);
        let e = spawn_object(&mut world, &cube());
        update_history(&mut world);
        set_x(&mut world, e, 5.0);
        update_history(&mut world);
        let moved = objects(&mut world);
        world.entity_mut(e).despawn();
        update_history(&mut world);
        update_history(&mut world); // idle frames add nothing
        assert_eq!(steps(&world), (3, 0));

        undo(&mut world); // delete: comes back as a new entity, and re-bakes
        assert_eq!(objects(&mut world), moved);
        assert!(world.resource::<BakeCountdown>().0.is_some());
        undo(&mut world); // move: still finds the respawned object
        assert_eq!(objects(&mut world), vec![cube()]);
        undo(&mut world); // add
        assert!(objects(&mut world).is_empty());
        assert_eq!(world.resource::<EditorState>().selected.main(), None);
        undo(&mut world); // nothing left
        assert_eq!(steps(&world), (0, 3));

        redo(&mut world);
        redo(&mut world);
        assert_eq!(objects(&mut world), moved);
        redo(&mut world);
        assert!(objects(&mut world).is_empty());
        assert_eq!(steps(&world), (3, 0));
    }

    #[test]
    fn knows_when_there_is_something_to_save() {
        let mut world = test_world();
        update_history(&mut world);
        let unsaved = |world: &World| world.resource::<EditorHistory>().unsaved();
        assert!(!unsaved(&world));
        let e = spawn_object(&mut world, &cube());
        update_history(&mut world);
        assert!(unsaved(&world));
        world.resource_mut::<CurrentLevel>().saves += 1;
        update_history(&mut world);
        assert!(!unsaved(&world));

        // Back to what was saved is saved, on both sides.
        world.entity_mut(e).insert(Locked);
        update_history(&mut world);
        assert!(unsaved(&world));
        undo(&mut world);
        assert!(!unsaved(&world));
        assert!(world.get::<Locked>(e).is_none());
        undo(&mut world);
        assert!(unsaved(&world));

        // Even when so many steps followed that the oldest are gone.
        redo(&mut world);
        let e = world.query_filtered::<Entity, With<LevelObject>>().single(&world).unwrap();
        for x in 1..=MAX_STEPS + 5 {
            set_x(&mut world, e, x as f32);
            update_history(&mut world);
        }
        for _ in 0..MAX_STEPS + 5 {
            undo(&mut world);
        }
        assert!(unsaved(&world));

        // In the middle of typing: only when asked to look.
        world.resource_mut::<CurrentLevel>().saves += 1;
        update_history(&mut world);
        world.resource_mut::<EditorHistory>().busy = true;
        set_x(&mut world, e, -1.0);
        update_history(&mut world);
        assert!(!unsaved(&world));
        world.resource_mut::<EditorHistory>().look_now = true;
        update_history(&mut world);
        assert!(unsaved(&world));
    }

    #[test]
    fn undo_puts_objects_back_in_their_folder_and_place() {
        let mut world = test_world();
        let lamp = |name: &str| LevelObjectData { name: name.into(), ..cube() }.in_folder("Kitchen");
        let ids = ["A", "B", "C"].map(|name| spawn_object(&mut world, &lamp(name)));
        update_history(&mut world);
        let before = objects(&mut world);
        world.entity_mut(ids[1]).despawn();
        update_history(&mut world);
        // Something that takes the freed place in memory.
        spawn_object(&mut world, &lamp("D"));
        update_history(&mut world);
        undo(&mut world);
        undo(&mut world);
        assert_eq!(objects(&mut world), before);

        // Folders themselves are undone too.
        world.insert_resource(LevelFolders(vec!["Attic".into()]));
        update_history(&mut world);
        undo(&mut world);
        assert!(world.resource::<LevelFolders>().0.is_empty());
        redo(&mut world);
        assert_eq!(world.resource::<LevelFolders>().0, ["Attic"]);
    }

    #[test]
    fn a_drag_is_one_step_and_a_new_edit_clears_redo() {
        let mut world = test_world();
        let e = spawn_object(&mut world, &cube());
        update_history(&mut world);
        world.resource_mut::<EditorHistory>().busy = true;
        for x in 1..10 {
            set_x(&mut world, e, x as f32);
            update_history(&mut world);
        }
        world.resource_mut::<EditorHistory>().busy = false;
        update_history(&mut world);
        assert_eq!(steps(&world), (1, 0));

        undo(&mut world);
        assert_eq!(objects(&mut world), vec![cube()]);
        assert!(world.get_entity(e).is_ok(), "moved in place, not respawned");
        set_x(&mut world, e, 2.0);
        update_history(&mut world);
        assert_eq!(steps(&world), (1, 0));
    }

    #[test]
    fn details_edits_and_world_settings() {
        let mut world = test_world();
        let light = ObjectKind::PointLight {
            color: [1.0, 0.5, 0.2],
            intensity: 1.5,
            range: 8.0,
            mode: LightMobility::Dynamic,
            length: 0.0,
            shadows: true,
        };
        let data = LevelObjectData::new("Lamp", Transform::IDENTITY, light);
        let e = spawn_object(&mut world, &data);
        update_history(&mut world);
        world.get_mut::<Ps2PointLight>(e).unwrap().intensity = 4.0;
        update_history(&mut world);
        world.entity_mut(e).insert((StaticGeometry, BlobShadow::default()));
        update_history(&mut world);
        let fog = world.resource::<Ps2Environment>().fog_end;
        world.resource_mut::<Ps2Environment>().fog_end = fog + 10.0;
        update_history(&mut world);
        assert_eq!(steps(&world), (3, 0));

        undo(&mut world);
        assert_eq!(world.resource::<Ps2Environment>().fog_end, fog);
        undo(&mut world);
        undo(&mut world);
        assert_eq!(objects(&mut world), vec![data]);
        assert_eq!(steps(&world), (0, 3));
    }

    #[test]
    fn a_colour_picked_is_one_step_and_a_cancelled_one_none() {
        use crate::colour_picker::{self, ColourPick, End, Owner, Restore};
        let mut world = test_world();
        let light = ObjectKind::PointLight {
            color: [1.0, 0.5, 0.2],
            intensity: 1.5,
            range: 8.0,
            mode: LightMobility::Dynamic,
            length: 0.0,
            shadows: true,
        };
        let data = LevelObjectData::new("Lamp", Transform::IDENTITY, light);
        let e = spawn_object(&mut world, &data);
        update_history(&mut world);
        let ctx = egui::Context::default();
        let open = |world: &mut World| {
            let mut pick = ColourPick::new(egui::Id::new("light_colour"), &[1.0, 0.5, 0.2], false, egui::Pos2::ZERO);
            pick.owner = Some(Owner::Object(e));
            pick.restore = Some(Restore::Objects(vec![(e, object_data(world.entity(e)).unwrap())]));
            colour_picker::store(&ctx, Some(pick));
        };
        // A frame: the row shows the colour being picked, the history looks.
        let frame = |world: &mut World, colour: Option<[f32; 3]>| {
            if let Some(colour) = colour {
                let mut now = object_data(world.entity(e)).unwrap();
                if let ObjectKind::PointLight { color, .. } = &mut now.kind {
                    *color = colour;
                }
                apply_object(world, e, &now);
            }
            world.resource_mut::<EditorHistory>().busy = is_busy(&ctx);
            update_history(world);
        };
        let end = |world: &mut World, how: End| {
            let mut pick = colour_picker::current(&ctx);
            pick.as_mut().unwrap().end = Some(how);
            if let Some(restore) = colour_picker::end_if_done(&mut pick, Some(e), [false, false]) {
                restore.apply(world);
            }
            colour_picker::store(&ctx, pick);
        };

        // Cancel: the colours tried leave nothing to undo.
        open(&mut world);
        frame(&mut world, Some([0.0, 1.0, 0.0]));
        frame(&mut world, Some([0.0, 0.0, 1.0]));
        assert_eq!(steps(&world), (0, 0), "nothing while it's open");
        end(&mut world, End::Cancel);
        frame(&mut world, None);
        assert_eq!(steps(&world), (0, 0));
        assert_eq!(objects(&mut world), vec![data.clone()]);

        // OK: one step, whatever was tried on the way.
        open(&mut world);
        frame(&mut world, Some([0.0, 1.0, 0.0]));
        frame(&mut world, Some([0.2, 0.2, 0.9]));
        assert_eq!(steps(&world), (0, 0));
        end(&mut world, End::Ok);
        frame(&mut world, None);
        assert_eq!(steps(&world), (1, 0));
        undo(&mut world);
        assert_eq!(objects(&mut world), vec![data]);
    }

    #[test]
    fn actor_settings_undo_in_place() {
        let mut world = test_world();
        let e = spawn_object(&mut world, &cube());
        update_history(&mut world);
        world.entity_mut(e).insert(ActorData::new("Door"));
        update_history(&mut world);
        world.get_mut::<ActorData>(e).unwrap().set("locked", "true").unwrap();
        update_history(&mut world);
        assert_eq!(steps(&world), (2, 0));
        undo(&mut world);
        assert_eq!(world.get::<ActorData>(e), Some(&ActorData::new("Door")));
        undo(&mut world);
        assert_eq!(objects(&mut world), vec![cube()]);
    }

    #[test]
    fn a_class_array_edit_undoes_and_redoes() {
        let mut world = test_world();
        let mut notice = ActorData::new("Notice");
        notice.set("lines", r#"["Keep out."]"#).unwrap();
        let e = spawn_object(&mut world, &cube().with_actor(notice.clone()));
        update_history(&mut world);
        // As Details' Duplicate, then an empty one added with +.
        let edited = r#"["Keep out.", "Keep out.", ""]"#;
        world.get_mut::<ActorData>(e).unwrap().set("lines", edited).unwrap();
        update_history(&mut world);
        assert_eq!(steps(&world), (1, 0));
        undo(&mut world);
        assert_eq!(world.get::<ActorData>(e), Some(&notice), "the array as it was");
        redo(&mut world);
        let mut again = notice.clone();
        again.set("lines", edited).unwrap();
        assert_eq!(world.get::<ActorData>(e), Some(&again));
    }

    /// A class naming other objects (Unreal's `TObjectPtr<AActor>`).
    #[derive(Component, Default, serde::Serialize, serde::Deserialize)]
    #[serde(default)]
    struct Switch {
        lamp: ObjectRef,
        lamps: Vec<ObjectRef>,
    }
    impl Actor for Switch {}

    #[test]
    fn a_rename_and_what_names_the_object_are_one_undo_step() {
        let mut app = App::new();
        app.add_actor::<Switch>();
        let mut world = test_world();
        world.insert_resource(app.world_mut().remove_resource::<ActorRegistry>().unwrap());
        let named = |name: &str| LevelObjectData { name: name.into(), ..cube() };
        let lamp = spawn_object(&mut world, &named("Lamp"));
        let mut actor = ActorData::new("Switch");
        actor.set("lamp", r#""Lamp""#).unwrap();
        actor.set("lamps", r#"["Lamp", "Other", "Lamp"]"#).unwrap();
        let switch = spawn_object(&mut world, &named("Switch").with_actor(actor.clone()));
        update_history(&mut world);

        crate::references::rename_object(&mut world, lamp, "Hall Lamp");
        update_history(&mut world);
        assert_eq!(steps(&world), (1, 0), "one step");
        let mut renamed = actor.clone();
        renamed.set("lamp", r#""Hall Lamp""#).unwrap();
        renamed.set("lamps", r#"["Hall Lamp", "Other", "Hall Lamp"]"#).unwrap();
        assert_eq!(world.get::<ActorData>(switch), Some(&renamed));
        undo(&mut world);
        assert_eq!(world.get::<Name>(lamp).unwrap().as_str(), "Lamp");
        assert_eq!(world.get::<ActorData>(switch), Some(&actor), "what named it, as it was");
        redo(&mut world);
        assert_eq!(world.get::<Name>(lamp).unwrap().as_str(), "Hall Lamp");
        assert_eq!(world.get::<ActorData>(switch), Some(&renamed));

        // Renamed to another object's name: what named it stays (and shows
        // orange), rather than silently naming that other object.
        spawn_object(&mut world, &named("Desk Lamp"));
        crate::references::rename_object(&mut world, lamp, "Desk Lamp");
        assert_eq!(world.get::<ActorData>(switch), Some(&renamed));
        crate::references::rename_object(&mut world, lamp, "Hall Lamp");
        assert_eq!(world.get::<ActorData>(switch), Some(&renamed));

        // Another object still has the old name: which one was meant can't be
        // told, so what names it stays.
        spawn_object(&mut world, &named("Hall Lamp"));
        crate::references::rename_object(&mut world, lamp, "Floor Lamp");
        assert_eq!(world.get::<ActorData>(switch), Some(&renamed));
    }

    #[test]
    fn physics_setting_undoes_in_place() {
        let mut world = test_world();
        let e = spawn_object(&mut world, &cube());
        update_history(&mut world);
        world.entity_mut(e).insert(PhysicsProp { mass: 12.0, ..default() });
        update_history(&mut world);
        assert_eq!(steps(&world), (1, 0));
        undo(&mut world);
        assert_eq!(objects(&mut world), vec![cube()]);
        redo(&mut world);
        assert_eq!(world.get::<PhysicsProp>(e).unwrap().mass, 12.0);
    }

    #[test]
    fn edits_during_sequencer_playback_are_recorded() {
        let mut world = test_world();
        let data = |name: &str| LevelObjectData { name: name.into(), ..cube() };
        let animated = spawn_object(&mut world, &data("Animated"));
        let other = spawn_object(&mut world, &data("Other"));
        update_history(&mut world);
        {
            let mut active = world.resource_mut::<ActiveSequence>();
            active.sequence.key_transform("Animated", 0.0, &Transform::IDENTITY);
            active.playing = true;
        }
        for x in 1..4 {
            update_history(&mut world);
            set_x(&mut world, animated, x as f32);
        }
        assert_eq!(steps(&world), (0, 0));
        world.entity_mut(other).despawn();
        for x in 4..8 {
            update_history(&mut world);
            set_x(&mut world, animated, x as f32);
        }
        assert_eq!(steps(&world), (1, 0));
        undo(&mut world);
        assert_eq!(objects(&mut world).len(), 2);
        // Dragging the timeline holds the mouse down; that isn't an edit either.
        world.resource_mut::<EditorHistory>().busy = true;
        for x in 8..12 {
            update_history(&mut world);
            set_x(&mut world, animated, x as f32);
        }
        world.resource_mut::<ActiveSequence>().playing = false;
        world.resource_mut::<EditorHistory>().busy = false;
        update_history(&mut world);
        update_history(&mut world);
        assert_eq!(steps(&world), (0, 1));
    }

    #[test]
    fn sequencer_and_level_changes_are_not_recorded() {
        let mut world = test_world();
        let e = spawn_object(&mut world, &cube());
        update_history(&mut world);
        {
            let mut active = world.resource_mut::<ActiveSequence>();
            active.sequence.key_transform("Cube", 0.0, &Transform::IDENTITY);
            active.playing = true;
        }
        for x in 1..4 {
            update_history(&mut world);
            set_x(&mut world, e, x as f32); // sequencer runs after history
        }
        world.resource_mut::<ActiveSequence>().playing = false;
        update_history(&mut world);
        update_history(&mut world);
        assert_eq!(steps(&world), (0, 0));

        set_x(&mut world, e, 9.0);
        update_history(&mut world);
        assert_eq!(steps(&world), (1, 0));
        ps2_engine::level::replace_level(&mut world, &Level::empty("New"));
        update_history(&mut world);
        assert_eq!(steps(&world), (0, 0));
    }

    #[test]
    fn moved_assets_are_no_step_and_undo_finds_them() {
        let mut world = test_world();
        let kind = |path: &str| ObjectKind::Tv { video: Some(path.into()), camera: None };
        let data = LevelObjectData::new("TV", Transform::IDENTITY, kind("old.mp4"));
        // Spawned without its screen, which needs the whole engine.
        let e = world.spawn((LevelObject(data.kind), Transform::IDENTITY, Name::new("TV"))).id();
        update_history(&mut world);
        world.get_mut::<Transform>(e).unwrap().translation.x = 2.0;
        update_history(&mut world);
        let before = steps(&world);

        crate::content::follow_move(&mut world, "old.mp4", "Tapes/old.mp4");
        update_history(&mut world);
        assert_eq!(steps(&world), before);
        undo(&mut world);
        assert_eq!(world.get::<Transform>(e).unwrap().translation.x, 0.0);
        assert_eq!(world.get::<LevelObject>(e).unwrap().0, kind("Tapes/old.mp4"));
    }
}
