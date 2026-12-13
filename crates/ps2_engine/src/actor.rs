//! Game code: actor classes, in the style of Unreal. Guide: `docs/CODING.md`.
//!
//! An [`Actor`] is a struct with `begin_play`, `tick`, `on_event` and
//! `end_play`. Register it with `app.add_actor::<Door>()`, and the editor can
//! attach it to any level object and edit its fields.
//!
//! While editing, an object only stores the class name and the changed fields
//! ([`ActorData`]). The struct itself exists between Play and Stop, and Stop
//! undoes whatever actors did to the level.

use std::{collections::BTreeMap, sync::Arc};

use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::{
    ecs::{
        component::{ComponentId, Mutable},
        entity_disabling::Disabled,
        system::SystemState,
    },
    prelude::*,
};
use ron::Value;
use serde::{de::DeserializeOwned, Deserialize, Serialize};

mod attach;
pub mod cpp;
mod looking;

pub use looking::{Bounds, Hit};

use crate::{
    character::{Character, CharacterMotion, Pawn},
    level::{apply_object, clean_tags, object_data, spawn_object, LevelObject, LevelObjectData, ListOrder, Tags},
    player::{PlayerCamera, PlayerController},
    render::{
        draw_mode::{DrawMode, ShowFlag, ShowFlags},
        vhs::{Vhs, VhsLook},
    },
    shadows::BlobShadow,
    sound::{self, SoundPlace, SoundSource, Voice},
    widget::{self, WidgetSpace},
    EngineMode,
};

pub struct ActorPlugin;

impl Plugin for ActorPlugin {
    fn build(&self, app: &mut App) {
        attach::build(app);
        app.init_resource::<ActorRegistry>()
            .init_resource::<ActorEvents>()
            .configure_sets(
                Update,
                (
                    PlaySet::Begin,
                    PlaySet::Input,
                    PlaySet::Actors,
                    PlaySet::Movement,
                    PlaySet::Camera,
                )
                    .chain()
                    .run_if(in_state(EngineMode::Playing)),
            )
            .configure_sets(
                OnExit(EngineMode::Playing),
                (
                    StopSet::Revive,
                    StopSet::EndPlay,
                    StopSet::Cleanup,
                    StopSet::Restore,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                (remember_level, create_actors, deliver_events).chain().in_set(PlaySet::Begin),
            )
            .add_systems(
                OnExit(EngineMode::Playing),
                (
                    revive_destroyed.in_set(StopSet::Revive),
                    restore_level.in_set(StopSet::Restore),
                    remove_play_vhs.in_set(StopSet::Cleanup),
                ),
            );
    }
}

/// A look `ctx.set_vhs` put on the player's view; gone when play stops.
#[derive(Component)]
struct VhsFromPlay;

fn remove_play_vhs(mut commands: Commands, views: Query<Entity, With<VhsFromPlay>>) {
    for view in &views {
        commands.entity(view).remove::<(Vhs, VhsFromPlay)>();
    }
}

/// Order of a frame while playing.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlaySet {
    Begin,
    /// Keyboard and mouse are turned into what the player's pawn should do.
    Input,
    /// `begin_play`, `on_event` and `tick` of every actor.
    Actors,
    /// Characters walk.
    Movement,
    Camera,
}

/// Order of things when play stops.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StopSet {
    /// Destroyed objects come back.
    Revive,
    EndPlay,
    Cleanup,
    Restore,
}

/// A class of game object. See `docs/CODING.md`.
///
/// Derive `Component, Default, Serialize, Deserialize` and add
/// `#[serde(default)]`. To build on another class, require it:
/// `#[require(Character)]`.
#[allow(unused_variables)]
pub trait Actor:
    Component<Mutability = Mutable> + Default + Serialize + DeserializeOwned
{
    /// Set to false if the class has no `tick`, to save the call.
    const TICKS: bool = true;

    /// Once, when play starts or the actor is spawned.
    fn begin_play(&mut self, ctx: &mut ActorContext) {}
    /// Every frame.
    fn tick(&mut self, ctx: &mut ActorContext) {}
    /// Something called [`ActorContext::send`] on it, or a timer it set with
    /// [`ActorContext::after`] ran out (then `from` is itself).
    fn on_event(&mut self, ctx: &mut ActorContext, event: &str, from: Entity) {}
    /// When play stops or the actor is destroyed.
    fn end_play(&mut self, ctx: &mut ActorContext) {}
}

/// The class attached to a level object, and the fields that differ from the
/// class's defaults. Saved with the level.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActorData {
    pub class: String,
    #[serde(default)]
    pub fields: BTreeMap<String, Value>,
}

impl ActorData {
    pub fn new(class: impl Into<String>) -> Self {
        Self {
            class: class.into(),
            fields: default(),
        }
    }

    /// Sets a field from text as it would be typed in code: `2.5`, `true`,
    /// `"text"`.
    pub fn set(&mut self, field: &str, value: &str) -> Result<(), String> {
        let value = ron::from_str(value).map_err(|e| e.to_string())?;
        self.fields.insert(field.into(), value);
        Ok(())
    }

    /// Its fields that are text, such as the paths of sounds.
    pub fn texts_mut(&mut self) -> impl Iterator<Item = &mut String> {
        self.fields.values_mut().filter_map(|value| match value {
            Value::String(text) => Some(text),
            _ => None,
        })
    }

    fn create<T: Actor>(&self) -> Result<T, String> {
        if self.fields.is_empty() {
            return Ok(T::default());
        }
        let fields = self.fields.iter().map(|(k, v)| (Value::String(k.clone()), v.clone()));
        Value::Map(fields.collect())
            .into_rust()
            .map_err(|e| e.to_string())
    }
}

pub struct ActorClass {
    /// Every field with its default value, for editing.
    pub defaults: Vec<(String, Value)>,
    insert: Inserter,
    end: fn(&mut World, Entity),
}

/// Puts a class's struct on an entity, made from its [`ActorData`].
type Inserter = Arc<dyn Fn(&mut EntityWorldMut, &ActorData) -> Result<(), String> + Send + Sync>;

/// All registered classes, by name.
#[derive(Resource, Default)]
pub struct ActorRegistry(pub BTreeMap<String, ActorClass>);

pub trait ActorAppExt {
    /// Makes an actor class available to levels and the editor, under the
    /// struct's name.
    fn add_actor<T: Actor>(&mut self) -> &mut Self;
}

impl ActorAppExt for App {
    fn add_actor<T: Actor>(&mut self) -> &mut Self {
        let name = class_name::<T>();
        let defaults = match ron::to_string(&T::default()).map(|text| ron::from_str(&text)) {
            Ok(Ok(Value::Map(fields))) => fields
                .into_iter()
                .filter_map(|(key, value)| match key {
                    Value::String(key) => Some((key, value)),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(), // a class without fields
        };
        let class = ActorClass {
            defaults,
            insert: Arc::new(|entity, data| {
                entity.insert(data.create::<T>()?);
                Ok(())
            }),
            end: end_actor::<T>,
        };
        self.init_resource::<ActorRegistry>();
        self.world_mut().resource_mut::<ActorRegistry>().0.insert(name, class);
        self.add_systems(Update, run_actors::<T>.in_set(PlaySet::Actors))
            .add_systems(
                OnExit(EngineMode::Playing),
                end_all_actors::<T>.in_set(StopSet::EndPlay),
            )
    }
}

fn class_name<T>() -> String {
    let path = std::any::type_name::<T>();
    path.rsplit("::").next().unwrap_or(path).to_owned()
}

struct Event {
    to: Entity,
    from: Entity,
    name: String,
    /// Seconds left.
    delay: f32,
}

/// Events and timers on their way. Those due arrive together next frame.
#[derive(Resource, Default)]
pub(crate) struct ActorEvents {
    waiting: Vec<Event>,
    due: Vec<Event>,
}

impl ActorEvents {
    /// Calls `on_event` of `to` next frame, as if `from` sent it.
    pub(crate) fn send(&mut self, to: Entity, from: Entity, name: &str) {
        self.waiting.push(Event { to, from, name: name.to_owned(), delay: 0.0 });
    }
}

fn deliver_events(time: Res<Time>, mut events: ResMut<ActorEvents>) {
    let events = &mut *events;
    events.due.clear();
    for event in &mut events.waiting {
        event.delay -= time.delta_secs();
    }
    let (due, waiting) = std::mem::take(&mut events.waiting)
        .into_iter()
        .partition(|e| e.delay <= 0.0);
    events.due = due;
    events.waiting = waiting;
}

/// The events that arrive this frame, for things that aren't actors.
pub(crate) fn due_events(world: &World) -> Vec<(Entity, String)> {
    let events = world.resource::<ActorEvents>();
    events.due.iter().map(|e| (e.to, e.name.clone())).collect()
}

#[cfg(test)]
pub(crate) fn send_event(world: &mut World, to: Entity, name: &str) {
    let event = Event { to, from: to, name: name.into(), delay: 0.0 };
    world.resource_mut::<ActorEvents>().waiting.push(event);
}

/// How a level object was before play, to put it back on Stop.
#[derive(Component)]
struct BeforePlay(LevelObjectData);

/// Created by an actor while playing; gone on Stop.
#[derive(Component)]
struct SpawnedInPlay;

/// The class's struct was created (or failed to be). Lists the components that
/// came with it, which Stop removes.
#[derive(Component)]
struct ActorCreated(Vec<ComponentId>);

/// `begin_play` ran.
#[derive(Component)]
struct Begun;

#[allow(clippy::type_complexity)]
fn remember_level(
    world: &mut World,
    new: &mut QueryState<
        Entity,
        (With<LevelObject>, Without<ChildOf>, Without<BeforePlay>, Without<SpawnedInPlay>),
    >,
) {
    let new: Vec<Entity> = new.iter(world).collect();
    for e in new {
        let mut entity = world.entity_mut(e);
        if let Some(data) = object_data(entity.as_readonly()) {
            entity.insert(BeforePlay(data));
        }
    }
}

fn revive_destroyed(
    world: &mut World,
    disabled: &mut QueryState<Entity, With<Disabled>>,
) {
    let disabled: Vec<Entity> = disabled.iter(world).collect();
    for e in disabled {
        let mut entity = world.entity_mut(e);
        entity.remove::<Disabled>();
        // Its shadow was cleaned up; adding this again makes a new one.
        if let Some(blob) = entity.take::<BlobShadow>() {
            entity.insert(blob);
        }
    }
    *world.resource_mut::<ActorEvents>() = default();
}

fn restore_level(
    world: &mut World,
    spawned: &mut QueryState<Entity, With<SpawnedInPlay>>,
    before: &mut QueryState<(Entity, &BeforePlay)>,
) {
    let spawned: Vec<Entity> = spawned.iter(world).collect();
    for e in spawned {
        if let Ok(entity) = world.get_entity_mut(e) {
            entity.despawn();
        }
    }
    let before: Vec<_> = before.iter(world).map(|(e, b)| (e, b.0.clone())).collect();
    for (e, data) in before {
        world.entity_mut(e).remove::<BeforePlay>();
        if object_data(world.entity(e)).as_ref() != Some(&data) {
            apply_object(world, e, &data);
        }
    }
}

/// Turns [`ActorData`] into the class's struct.
fn create_actors(
    world: &mut World,
    new: &mut QueryState<(Entity, &ActorData), Without<ActorCreated>>,
) {
    let new: Vec<_> = new.iter(world).map(|(e, data)| (e, data.clone())).collect();
    for (e, data) in new {
        let insert = world.resource::<ActorRegistry>().0.get(&data.class).map(|c| c.insert.clone());
        let mut entity = world.entity_mut(e);
        let before: Vec<ComponentId> = entity.archetype().components().collect();
        let result = match insert {
            Some(insert) => insert(&mut entity, &data),
            None => Err("no such class; is it registered with `add_actor`?".into()),
        };
        let mut added: Vec<ComponentId> = entity.archetype().components().collect();
        added.retain(|id| !before.contains(id));
        entity.insert(ActorCreated(added));
        if let Err(error) = result {
            error!("Actor {} on {e}: {error}", data.class);
        }
    }
}

/// Calls `f` with the actor taken out of the world, so it can change both
/// itself and everything else.
fn with_actor<T: Actor>(
    world: &mut World,
    entity: Entity,
    f: impl FnOnce(&mut T, &mut ActorContext),
) {
    // Destroyed by itself or another actor this frame.
    if world.get_entity(entity).map_or(true, |e| e.contains::<Disabled>()) {
        return;
    }
    let Some(mut actor) = world.get_mut::<T>(entity).map(|mut a| std::mem::take(&mut *a)) else {
        return;
    };
    let mut ctx = ActorContext { world, entity };
    f(&mut actor, &mut ctx);
    if let Some(mut place) = world.get_mut::<T>(entity) {
        *place = actor;
    }
}

/// One callback of an actor, whatever language its class is written in.
pub(crate) enum Call<'a> {
    Begin,
    Event(&'a str, Entity),
    Tick,
    End,
}

/// How to reach the actors of one class (Rust) or of all C++ classes.
pub(crate) struct Driver {
    pub call: fn(&mut World, Entity, Call),
    pub ticks: fn(&World, Entity) -> bool,
    /// Takes the class's struct off the entity.
    pub remove: fn(&mut EntityWorldMut),
}

fn call_rust<T: Actor>(world: &mut World, entity: Entity, call: Call) {
    with_actor::<T>(world, entity, |actor, ctx| match call {
        Call::Begin => actor.begin_play(ctx),
        Call::Event(name, from) => actor.on_event(ctx, name, from),
        Call::Tick => actor.tick(ctx),
        Call::End => actor.end_play(ctx),
    });
}

fn rust_driver<T: Actor>() -> Driver {
    Driver {
        call: call_rust::<T>,
        ticks: |_, _| T::TICKS,
        remove: |entity| {
            entity.remove::<T>();
        },
    }
}

fn run_actors<T: Actor>(world: &mut World, actors: &mut QueryState<(Entity, Has<Begun>), With<T>>) {
    let actors: Vec<_> = actors.iter(world).collect();
    let driver = rust_driver::<T>();
    for (e, has_begun) in actors {
        run_actor(world, e, has_begun, &driver);
    }
}

/// One frame of one actor: `begin_play` the first time, then events and `tick`.
pub(crate) fn run_actor(world: &mut World, e: Entity, has_begun: bool, driver: &Driver) {
    if !has_begun {
        let Ok(mut entity) = world.get_entity_mut(e) else {
            return;
        };
        entity.insert(Begun);
        (driver.call)(world, e, Call::Begin);
    }
    let events: Vec<_> = world
        .resource::<ActorEvents>()
        .due
        .iter()
        .filter(|event| event.to == e)
        .map(|event| (event.name.clone(), event.from))
        .collect();
    for (name, from) in events {
        (driver.call)(world, e, Call::Event(&name, from));
    }
    if (driver.ticks)(world, e) {
        (driver.call)(world, e, Call::Tick);
    }
}

fn end_actor<T: Actor>(world: &mut World, entity: Entity) {
    end_actor_with(world, entity, &rust_driver::<T>());
}

/// `end_play`, then takes off what came with the class.
pub(crate) fn end_actor_with(world: &mut World, entity: Entity, driver: &Driver) {
    if world.get::<Begun>(entity).is_some() {
        (driver.call)(world, entity, Call::End);
    }
    if let Ok(mut entity) = world.get_entity_mut(entity) {
        match entity.take::<ActorCreated>() {
            // Also what the class is built on (Character...).
            Some(created) => {
                entity.remove_by_ids(&created.0);
            }
            None => (driver.remove)(&mut entity), // added by hand, not from `ActorData`
        }
        entity.remove::<Begun>();
    }
}

fn end_all_actors<T: Actor>(
    world: &mut World,
    actors: &mut QueryState<Entity, With<T>>,
) {
    let actors: Vec<Entity> = actors.iter(world).collect();
    for e in actors {
        end_actor::<T>(world, e);
    }
}

/// What an actor can do: itself, the player, other objects. For anything not
/// covered here, [`ActorContext::world`] is the whole Bevy world.
pub struct ActorContext<'w> {
    pub world: &'w mut World,
    pub(crate) entity: Entity,
}

impl ActorContext<'_> {
    /// This actor.
    pub fn entity(&self) -> Entity {
        self.entity
    }

    /// Seconds since the last frame.
    pub fn dt(&self) -> f32 {
        self.world.resource::<Time>().delta_secs()
    }

    /// Seconds since the program started.
    pub fn time(&self) -> f32 {
        self.world.resource::<Time>().elapsed_secs()
    }

    pub fn key_pressed(&self, key: KeyCode) -> bool {
        self.world.resource::<ButtonInput<KeyCode>>().pressed(key)
    }

    pub fn key_just_pressed(&self, key: KeyCode) -> bool {
        self.world.resource::<ButtonInput<KeyCode>>().just_pressed(key)
    }

    // --- Events ---

    /// Calls `on_event` of another actor, next frame.
    pub fn send(&mut self, to: Entity, event: &str) {
        self.send_after(to, event, 0.0);
    }

    /// Calls this actor's own `on_event` in `seconds`.
    pub fn after(&mut self, seconds: f32, event: &str) {
        self.send_after(self.entity, event, seconds);
    }

    fn send_after(&mut self, to: Entity, event: &str, delay: f32) {
        let event = Event {
            to,
            from: self.entity,
            name: event.to_owned(),
            delay,
        };
        self.world.resource_mut::<ActorEvents>().waiting.push(event);
    }

    // --- Sound ---

    /// Plays a sound once, at this actor. `sound` is a file in `assets/` or a
    /// folder to pick from; best a field of the class, so it's chosen in the
    /// editor. Nothing happens if it's empty.
    pub fn play_sound(&mut self, sound: &str) -> Option<Entity> {
        self.play_sound_with(SoundSource::once(sound), SoundPlace::On(self.entity))
    }

    /// Plays a sound with your own settings, anywhere. Returns the voice, for
    /// [`ActorContext::stop_sound`].
    pub fn play_sound_with(&mut self, sound: SoundSource, place: SoundPlace) -> Option<Entity> {
        sound::play(self.world, sound, place)
    }

    /// Starts a sound placed in the level: `ctx.find("Rain")`.
    pub fn start_sound(&mut self, object: Entity) {
        sound::start_source(self.world, object);
    }

    /// Fades out a voice, or everything that comes from an object.
    pub fn stop_sound(&mut self, what: Entity, seconds: f32) {
        if let Some(mut voice) = self.get_mut::<Voice>(what) {
            voice.stop(seconds);
        } else {
            sound::stop_source(self.world, what, Some(seconds));
        }
    }

    // --- Screen ---

    /// How surfaces are drawn: lit as in the game, only their light, their
    /// wireframe… Until play stops (Unreal: the `viewmode` console command).
    pub fn set_draw_mode(&mut self, mode: DrawMode) {
        self.world.insert_resource(mode);
    }

    /// How surfaces are drawn now.
    pub fn draw_mode(&self) -> DrawMode {
        self.world.get_resource::<DrawMode>().copied().unwrap_or_default()
    }

    /// Whether fog, the sky or particles are drawn. Until play stops (Unreal:
    /// the `show` console command).
    pub fn set_show_flag(&mut self, flag: ShowFlag, on: bool) {
        self.world.get_resource_or_init::<ShowFlags>().set(flag, on);
    }

    /// Whether fog, the sky or particles are drawn now.
    pub fn show_flag(&self, flag: ShowFlag) -> bool {
        self.world.get_resource::<ShowFlags>().copied().unwrap_or_default().get(flag)
    }

    /// Puts a VHS look on what the player sees, or takes it off with `None`.
    /// Until play stops.
    pub fn set_vhs(&mut self, look: Option<VhsLook>) {
        let mut views = self.world.query_filtered::<Entity, With<PlayerCamera>>();
        let views: Vec<Entity> = views.iter(self.world).collect();
        for view in views {
            let mut view = self.world.entity_mut(view);
            match look.clone() {
                Some(look) => view.insert((Vhs(look), VhsFromPlay)),
                None => view.remove::<(Vhs, VhsFromPlay)>(),
            };
        }
    }

    /// Shows a widget file from `assets/` and gives its handle, until
    /// [`ActorContext::hide_widget`] or play stops (`CreateWidget` +
    /// `AddToViewport`). Later ones are in front.
    pub fn show_widget(&mut self, widget: &str, space: WidgetSpace) -> Entity {
        widget::code::show(self.world, widget, space)
    }

    /// Takes away a widget shown with [`ActorContext::show_widget`].
    pub fn hide_widget(&mut self, widget: Entity) {
        widget::code::hide(self.world, widget);
    }

    /// Puts `text` in the widget's text parts named `part`:
    /// `ctx.set_text(camcorder, "Clock", "03:14:07")`. It stays when the
    /// widget's file is saved. Nothing if the widget is gone.
    pub fn set_text(&mut self, widget: Entity, part: &str, text: &str) {
        widget::code::set_text(self.world, widget, part, text);
    }

    // --- Position ---

    pub fn transform(&self) -> Transform {
        self.get::<Transform>(self.entity).copied().unwrap_or_default()
    }

    pub fn set_transform(&mut self, transform: Transform) {
        if let Some(mut t) = self.get_mut::<Transform>(self.entity) {
            *t = transform;
        }
    }

    pub fn position(&self) -> Vec3 {
        self.transform().translation
    }

    pub fn position_of(&self, entity: Entity) -> Option<Vec3> {
        self.get::<Transform>(entity).map(|t| t.translation)
    }

    /// Infinite if `entity` is gone.
    pub fn distance_to(&self, entity: Entity) -> f32 {
        self.position_of(entity)
            .map_or(f32::INFINITY, |p| p.distance(self.position()))
    }

    // --- Other objects ---

    /// A component of any entity, e.g. `ctx.get::<Door>(door)`.
    pub fn get<C: Component>(&self, entity: Entity) -> Option<&C> {
        self.world.get::<C>(entity)
    }

    pub fn get_mut<C: Component<Mutability = Mutable>>(&mut self, entity: Entity) -> Option<Mut<'_, C>> {
        self.world.get_mut::<C>(entity)
    }

    /// The first level object with this name in the Outliner.
    pub fn find(&mut self, name: &str) -> Option<Entity> {
        let mut query = self.world.query_filtered::<(Entity, &Name), With<LevelObject>>();
        query
            .iter(self.world)
            .find(|(_, n)| n.as_str() == name)
            .map(|(e, _)| e)
    }

    /// Whether the object has `tag`, or a tag under it: `"Item.Key"` is true
    /// for `Item.Key.Red`. Tags are set in the object's Details.
    pub fn has_tag(&self, entity: Entity, tag: &str) -> bool {
        self.get::<Tags>(entity).is_some_and(|tags| tags.has(tag))
    }

    /// The object's tags, as written in its Details.
    pub fn tags_of(&self, entity: Entity) -> Vec<String> {
        self.get::<Tags>(entity).map(|tags| tags.0.clone()).unwrap_or_default()
    }

    /// Gives the object a tag until play stops, like adding to an Unreal actor's
    /// `Tags`: a door can be tagged `Open` while it is. Nothing if it has it.
    pub fn add_tag(&mut self, entity: Entity, tag: &str) {
        let mut tags = self.tags_of(entity);
        tags.push(tag.to_owned());
        self.set_tags(entity, tags);
    }

    /// Takes a tag off the object until play stops; only that exact tag, not
    /// those under it.
    pub fn remove_tag(&mut self, entity: Entity, tag: &str) {
        let mut tags = self.tags_of(entity);
        tags.retain(|t| t != tag.trim());
        self.set_tags(entity, tags);
    }

    fn set_tags(&mut self, entity: Entity, tags: Vec<String>) {
        let tags = clean_tags(&tags);
        let Ok(mut object) = self.world.get_entity_mut(entity) else { return };
        if tags.is_empty() {
            object.remove::<Tags>();
        } else if object.get::<Tags>().is_none_or(|t| t.0 != tags) {
            object.insert(Tags(tags));
        }
    }

    /// The first object in the Outliner with `tag` (or one under it).
    pub fn find_tagged(&mut self, tag: &str) -> Option<Entity> {
        self.find_all_tagged(tag).into_iter().next()
    }

    /// Every object with `tag` (or one under it), in the Outliner's order.
    /// Destroyed ones aren't in it.
    pub fn find_all_tagged(&mut self, tag: &str) -> Vec<Entity> {
        let mut query = self.world.query::<(Entity, &Tags, Option<&ListOrder>)>();
        let mut found: Vec<_> = query
            .iter(self.world)
            .filter(|(_, tags, _)| tags.has(tag))
            .map(|(e, _, order)| (order.copied(), e))
            .collect();
        found.sort();
        found.into_iter().map(|(_, e)| e).collect()
    }

    /// The character the player controls.
    pub fn player(&mut self) -> Option<Entity> {
        let mut query = self.world.query_filtered::<Entity, With<PlayerController>>();
        query.iter(self.world).next()
    }

    /// Adds an object to the level until play stops.
    pub fn spawn(&mut self, data: &LevelObjectData) -> Entity {
        let entity = spawn_object(self.world, data);
        self.world.entity_mut(entity).insert(SpawnedInPlay);
        entity
    }

    /// Removes an object until play stops.
    pub fn destroy(&mut self, entity: Entity) {
        // This actor's struct is in use right now, so its own `end_play` runs
        // on Stop.
        if entity != self.entity && self.world.get::<ActorCreated>(entity).is_some() {
            let class = self.get::<ActorData>(entity).map(|d| d.class.clone());
            let registry = self.world.resource::<ActorRegistry>();
            if let Some(end) = class.and_then(|c| registry.0.get(&c)).map(|c| c.end) {
                end(self.world, entity);
            }
        }
        // Hidden from everything rather than despawned, so Stop can bring it back.
        let mut stack = vec![entity];
        while let Some(e) = stack.pop() {
            if let Some(children) = self.world.get::<Children>(e) {
                stack.extend(children.iter());
            }
            if let Ok(mut e) = self.world.get_entity_mut(e) {
                e.insert(Disabled);
            }
        }
    }

    // --- Characters ---

    /// Walks in a direction (length 1 = full speed) until told otherwise. For
    /// classes that require [`Character`].
    pub fn walk(&mut self, direction: Vec3) {
        if let Some(mut pawn) = self.get_mut::<Pawn>(self.entity) {
            pawn.movement = direction;
        }
    }

    /// Walks straight at a point, and stops within `stop_at` metres of it.
    /// Doesn't find its way around walls.
    pub fn walk_to(&mut self, point: Vec3, stop_at: f32) {
        let way = (point - self.position()).with_y(0.0);
        let direction = if way.length() > stop_at { way.normalize_or_zero() } else { Vec3::ZERO };
        self.walk(direction);
    }

    /// Where an entity's eyes are, or its middle if it has none.
    fn eyes(&self, entity: Entity) -> Option<Vec3> {
        let height = self.get::<Character>(entity).map_or(0.0, |c| c.eye_height);
        Some(self.position_of(entity)? + Vec3::Y * height)
    }

    /// Nothing solid between this actor's eyes and `target`'s.
    pub fn can_see(&mut self, target: Entity) -> bool {
        match (self.eyes(self.entity), self.eyes(target)) {
            (Some(from), Some(to)) => self.clear_line(from, to, target),
            _ => false,
        }
    }

    /// It's in the player's view and nothing solid is in the way.
    pub fn seen_by_player(&mut self) -> bool {
        let mut cameras = self
            .world
            .query_filtered::<(&Transform, Option<&Camera>, Option<&GlobalTransform>), With<PlayerCamera>>();
        let Some((camera, lens, global)) = cameras.iter(self.world).next() else {
            return false;
        };
        let (from, forward) = (camera.translation, *camera.forward());
        let Some(to) = self.eyes(self.entity) else {
            return false;
        };
        // Head or feet on screen; without a real camera, a 90 degree cone.
        let on_screen = [to, self.position()].into_iter().any(|point| {
            match (lens, global) {
                (Some(lens), Some(global)) if lens.logical_viewport_size().is_some() => lens
                    .world_to_ndc(global, point)
                    .is_some_and(|p| p.x.abs() <= 1.0 && p.y.abs() <= 1.0 && p.z > 0.0),
                _ => (point - from).normalize_or_zero().dot(forward) > 0.7,
            }
        });
        let Some(player) = self.player() else {
            return false;
        };
        on_screen && self.clear_line(from, to, player)
    }

    /// No collision between two points, not counting this actor and `other`.
    fn clear_line(&mut self, from: Vec3, to: Vec3, other: Entity) -> bool {
        let Ok((direction, length)) = Dir3::new_and_length(to - from) else {
            return true;
        };
        let own: Vec<Entity> = [self.entity, other]
            .into_iter()
            .filter_map(|e| self.get::<CharacterMotion>(e).map(|m| m.body))
            .collect();
        let filter = SpatialQueryFilter::from_excluded_entities(own);
        let mut state = SystemState::<SpatialQuery>::new(self.world);
        let query = state.get_mut(self.world);
        query.cast_ray(from, direction, length, true, &filter).is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        level::{collect_level, ObjectKind},
        testing::{run, stop, test_app},
    };

    /// Uses every callback and writes down what happened.
    #[derive(Component, Default, Serialize, Deserialize)]
    #[serde(default)]
    struct Probe {
        speed: f32,
        label: String,
        destroys: String,
        #[serde(skip)]
        ticks: u32,
    }

    #[derive(Resource, Default)]
    struct Log(Vec<String>);

    fn log(ctx: &mut ActorContext, text: impl Into<String>) {
        ctx.world.resource_mut::<Log>().0.push(text.into());
    }

    impl Actor for Probe {
        fn begin_play(&mut self, ctx: &mut ActorContext) {
            log(ctx, format!("begin {} {}", self.label, self.speed));
            ctx.after(0.5, "alarm");
        }
        fn tick(&mut self, ctx: &mut ActorContext) {
            self.ticks += 1;
            let mut t = ctx.transform();
            t.translation.x += self.speed * ctx.dt();
            ctx.set_transform(t);
        }
        fn on_event(&mut self, ctx: &mut ActorContext, event: &str, _from: Entity) {
            log(ctx, format!("{event} {} after {} ticks", self.label, self.ticks));
            if let Some(target) = ctx.find(&self.destroys) {
                ctx.destroy(target);
                ctx.spawn(&LevelObjectData::new("Extra", Transform::IDENTITY, ObjectKind::Empty));
            }
        }
        fn end_play(&mut self, ctx: &mut ActorContext) {
            log(ctx, format!("end {}", self.label));
        }
    }

    /// Built on Character, so it brings a pawn along.
    #[derive(Component, Default, Serialize, Deserialize)]
    #[require(Character)]
    struct Walker;

    impl Actor for Walker {
        fn begin_play(&mut self, ctx: &mut ActorContext) {
            ctx.walk(Vec3::X);
        }
    }

    fn probe(name: &str, fields: &[(&str, Value)]) -> LevelObjectData {
        let mut actor = ActorData::new("Probe");
        actor.fields.insert("label".into(), Value::String(name.into()));
        for (key, value) in fields {
            actor.fields.insert((*key).into(), value.clone());
        }
        LevelObjectData::new(name, Transform::IDENTITY, ObjectKind::Empty).with_actor(actor)
    }

    fn app() -> App {
        let mut app = test_app(60.0);
        app.init_resource::<Log>().add_actor::<Probe>().add_actor::<Walker>();
        app
    }

    #[test]
    fn actors_live_from_play_to_stop() {
        let mut app = app();
        // Whole numbers must work for decimal fields, as typed in the editor.
        let data = probe("a", &[("speed", Value::Number(2.into()))]);
        let a = spawn_object(app.world_mut(), &data);
        run(&mut app, 0.1);
        send_event(app.world_mut(), a, "poke");
        run(&mut app, 0.9);
        assert!((app.world().get::<Transform>(a).unwrap().translation.x - 2.0).abs() < 0.1);
        let log = app.world().resource::<Log>().0.clone();
        assert_eq!(log[0], "begin a 2");
        assert!(log[1].starts_with("poke a after"), "{log:?}");
        assert!(log[2].starts_with("alarm a after 3"), "{log:?}");

        stop(&mut app);
        assert_eq!(app.world().resource::<Log>().0.last().unwrap(), "end a");
        assert!(app.world().get::<Probe>(a).is_none());
        assert_eq!(collect_level(app.world_mut(), "").objects, vec![data]);
    }

    #[test]
    fn stop_undoes_destroying_and_spawning() {
        let mut app = app();
        let a = probe("a", &[("destroys", Value::String("b".into()))]);
        let b = probe("b", &[]).with_blob_shadow();
        let a_id = spawn_object(app.world_mut(), &a);
        let b_id = spawn_object(app.world_mut(), &b);
        run(&mut app, 1.0);
        let names = |app: &mut App| -> Vec<String> {
            let objects = collect_level(app.world_mut(), "").objects;
            objects.into_iter().map(|o| o.name).collect()
        };
        assert_eq!(names(&mut app), ["a", "Extra"]);
        assert!(app.world().resource::<Log>().0.contains(&"end b".to_string()));

        stop(&mut app);
        assert_eq!(collect_level(app.world_mut(), "").objects, vec![a, b]);
        assert!(app.world().get_entity(b_id).is_ok(), "same entity, so undo still finds it");

        // ...and play works again.
        app.world_mut().resource_mut::<Log>().0.clear();
        app.world_mut().resource_mut::<NextState<EngineMode>>().set(EngineMode::Playing);
        run(&mut app, 0.2);
        assert_eq!(app.world().resource::<Log>().0.len(), 2);
        assert!(app.world().get::<Probe>(a_id).is_some());
    }

    #[test]
    fn classes_build_on_character() {
        let mut app = app();
        let data = LevelObjectData::new("w", Transform::IDENTITY, ObjectKind::Mannequin)
            .with_actor(ActorData::new("Walker"));
        let w = spawn_object(app.world_mut(), &data);
        let floor = crate::testing::floor();
        spawn_object(app.world_mut(), &floor);
        for _ in 0..2 {
            run(&mut app, 1.5);
            let at = app.world().get::<Transform>(w).unwrap().translation;
            assert!(at.x > 4.0 && at.y.abs() < 0.01, "{at}");
            stop(&mut app);
            assert!(app.world().get::<Character>(w).is_none());
            assert_eq!(collect_level(app.world_mut(), "").objects, vec![data.clone(), floor.clone()]);
            app.world_mut().resource_mut::<NextState<EngineMode>>().set(EngineMode::Playing);
        }
    }

    #[test]
    fn objects_found_by_their_tags() {
        let mut app = app();
        let tagged = |name: &str, tags: &[&str]| LevelObjectData {
            tags: tags.iter().map(|t| t.to_string()).collect(),
            ..LevelObjectData::new(name, Transform::IDENTITY, ObjectKind::Empty)
        };
        let red = spawn_object(app.world_mut(), &tagged("Red key", &["Pickup", "Item.Key.Red"]));
        let door = spawn_object(app.world_mut(), &tagged("Door", &["Door"]));
        let blue = spawn_object(app.world_mut(), &tagged("Blue key", &["Item.Key.Blue"]));
        let world = app.world_mut();
        let mut ctx = ActorContext { world, entity: door };
        assert!(ctx.has_tag(red, "Item.Key") && ctx.has_tag(red, "Pickup"));
        assert!(!ctx.has_tag(door, "Item") && !ctx.has_tag(Entity::PLACEHOLDER, "Door"));
        assert_eq!(ctx.tags_of(red), ["Pickup", "Item.Key.Red"]);
        assert!(ctx.tags_of(Entity::PLACEHOLDER).is_empty());
        assert_eq!(ctx.find_all_tagged("Item.Key"), [red, blue], "in the Outliner's order");
        assert_eq!(ctx.find_tagged("Item"), Some(red));
        assert_eq!(ctx.find_tagged("Candle"), None);
        ctx.destroy(red);
        assert_eq!(ctx.find_all_tagged("Item.Key"), [blue], "destroyed ones aren't found");
    }

    #[test]
    fn unknown_classes_and_bad_fields_do_no_harm() {
        let mut app = app();
        let gone = LevelObjectData::new("x", Transform::IDENTITY, ObjectKind::Empty)
            .with_actor(ActorData::new("Deleted"));
        let odd = probe("y", &[("removed_field", Value::Bool(true))]);
        let wrong = probe("z", &[("speed", Value::String("fast".into()))]);
        for data in [&gone, &odd, &wrong] {
            spawn_object(app.world_mut(), data);
        }
        run(&mut app, 0.2);
        assert_eq!(app.world().resource::<Log>().0, ["begin y 0"]);
        stop(&mut app);
        assert_eq!(collect_level(app.world_mut(), "").objects, vec![gone, odd, wrong]);
    }
}
