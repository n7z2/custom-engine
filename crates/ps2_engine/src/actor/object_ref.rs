//! Class fields that name another object of the level, as Unreal's
//! `UPROPERTY() TObjectPtr<AActor>` (or `TObjectPtr<ADoor>`, which only takes a
//! door): chosen in Details with an object picker, saved in the level by the
//! object's name, and given to game code as the object itself when it's created.
//!
//! Rust: [`ObjectRef<T>`]; C++: a `ps2::Entity` field added with
//! `f.add("door", &Keypad::door, "Door")` (`PS2_OBJECT`).

use std::{any::TypeId, collections::BTreeMap, fmt, marker::PhantomData};

use bevy::prelude::*;
use ron::{Map, Number, Value};
use serde::{
    de::{self, IgnoredAny, MapAccess, Visitor},
    ser::SerializeMap,
    Deserialize, Deserializer, Serialize, Serializer,
};

use super::{class_name, ActorData, ActorRegistry};
use crate::level::LevelObject;

/// The keys of an [`ObjectRef`] as a value: how a class's defaults say a field
/// is one (with the class it takes), and how the engine hands it the object.
pub(crate) const OBJECT: &str = "$object";
const CLASS: &str = "$class";
const ENTITY: &str = "$entity";

/// For [`ObjectRef`]: an object of any class, or of none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AnyObject;

/// A class field naming another object of the level, chosen in Details (only an
/// object whose class is `T`, unless it's [`AnyObject`]) and saved by its name.
/// When the actor is created (play starts, or it's spawned) the engine finds
/// that object: [`get`](Self::get) gives it, or none if the level has no object
/// of that name and class (a warning says so). Unreal: a `UPROPERTY()`
/// `TObjectPtr<AActor>` / `TObjectPtr<ADoor>`, and its `Get()`; Unity: a
/// serialized `public GameObject target;`.
///
/// ```ignore
/// #[derive(Component, Default, Serialize, Deserialize)]
/// #[serde(default)]
/// struct Keypad { door: ObjectRef<Door>, lights: Vec<ObjectRef> }
/// ```
pub struct ObjectRef<T: 'static = AnyObject> {
    name: String,
    entity: Option<Entity>,
    class: PhantomData<fn() -> T>,
}

impl<T: 'static> ObjectRef<T> {
    /// A reference to the object called `name`, not looked for yet (as a
    /// level's value before play): [`get`](Self::get) gives none.
    pub(crate) fn named(name: impl Into<String>) -> Self {
        Self { name: name.into(), entity: None, class: PhantomData }
    }

    /// The object, as found when the actor was created; none if the field
    /// names none, or an object the level doesn't have. Unreal: `TObjectPtr::Get`.
    pub fn get(&self) -> Option<Entity> {
        self.entity
    }

    /// The object's name, as the level saves it; empty for none.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The class it takes ("" for any): `T`'s name.
    pub(crate) fn class() -> String {
        if TypeId::of::<T>() == TypeId::of::<AnyObject>() {
            String::new()
        } else {
            class_name::<T>()
        }
    }
}

impl<T: 'static> Default for ObjectRef<T> {
    fn default() -> Self {
        Self::named("")
    }
}

impl<T: 'static> Clone for ObjectRef<T> {
    fn clone(&self) -> Self {
        Self { name: self.name.clone(), entity: self.entity, class: PhantomData }
    }
}

impl<T: 'static> PartialEq for ObjectRef<T> {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.entity == other.entity
    }
}

impl<T: 'static> fmt::Debug for ObjectRef<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ObjectRef").field("name", &self.name).field("entity", &self.entity).finish()
    }
}

/// Written as `{"$object": name, "$class": class}`, so a class's defaults say
/// which fields name an object, and of which class.
impl<T: 'static> Serialize for ObjectRef<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry(OBJECT, &self.name)?;
        map.serialize_entry(CLASS, &Self::class())?;
        map.end()
    }
}

/// Read from a name (`"Bedroom Door"`, as levels save it) or from what the
/// engine hands a new actor: `{"$object": name, "$entity": bits}`.
impl<'de, T: 'static> Deserialize<'de> for ObjectRef<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Reader<T: 'static>(PhantomData<fn() -> T>);
        impl<'de, T: 'static> Visitor<'de> for Reader<T> {
            type Value = ObjectRef<T>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object's name")
            }
            fn visit_str<E: de::Error>(self, name: &str) -> Result<Self::Value, E> {
                Ok(ObjectRef::named(name))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let (mut name, mut entity) = (None, None);
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        OBJECT => name = Some(map.next_value::<String>()?),
                        ENTITY => entity = Entity::try_from_bits(map.next_value::<i64>()? as u64).ok(),
                        _ => drop(map.next_value::<IgnoredAny>()?),
                    }
                }
                let name = name.ok_or_else(|| de::Error::missing_field(OBJECT))?;
                Ok(ObjectRef { name, entity, class: PhantomData })
            }
        }
        deserializer.deserialize_any(Reader(PhantomData))
    }
}

/// The value at `key` in a map (ron 0.8's `Map` has no `get`).
fn get<'a>(map: &'a Map, key: &str) -> Option<&'a Value> {
    map.iter().find(|(k, _)| matches!(k, Value::String(k) if k == key)).map(|(_, v)| v)
}

/// The class an [`ObjectRef`] written as `value` takes ("" for any); none if
/// `value` isn't one (an `ObjectRef` always writes both its keys, and nothing
/// else).
fn class_of_ref(value: &Value) -> Option<String> {
    let Value::Map(map) = value else { return None };
    if map.len() != 2 {
        return None;
    }
    get(map, OBJECT)?;
    match get(map, CLASS) {
        Some(Value::String(class)) => Some(class.clone()),
        _ => None,
    }
}

/// The name in an [`ObjectRef`] written as `value`.
fn name_of_ref(value: &Value) -> String {
    match value {
        Value::Map(map) => match get(map, OBJECT) {
            Some(Value::String(name)) => name.clone(),
            _ => String::new(),
        },
        _ => String::new(),
    }
}

/// Finds a Rust class's fields that are [`ObjectRef`]s, or arrays of them with
/// an element in their default, by how its defaults are written: gives each
/// with the class it takes, and puts its name in the default instead (as the
/// level saves it). An empty array is found by [`super::array_kinds`].
pub(crate) fn object_fields(defaults: &mut [(String, Value)]) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for (name, default) in defaults {
        match default {
            Value::Map(_) => {
                if let Some(class) = class_of_ref(default) {
                    found.insert(name.clone(), class);
                    *default = Value::String(name_of_ref(default));
                }
            }
            Value::Seq(items) => {
                if let Some(class) = items.first().and_then(class_of_ref) {
                    found.insert(name.clone(), class);
                    items.iter_mut().for_each(|item| *item = Value::String(name_of_ref(item)));
                }
            }
            _ => {}
        }
    }
    found
}

/// What an array field is tried with to see whether it takes [`ObjectRef`]s.
pub(crate) fn probe() -> Value {
    let mut map = Map::new();
    map.insert(Value::String(OBJECT.into()), Value::String("x".into()));
    Value::Map(map)
}

/// The class the [`ObjectRef`]s of `field` take, from how a class written as
/// `written` (after taking [`probe`] there) writes them; none if what it took
/// isn't written back as an `ObjectRef` (a struct or a map takes the probe too).
pub(crate) fn class_in(written: &Value, field: &str) -> Option<String> {
    let Value::Map(fields) = written else { return None };
    match get(fields, field) {
        Some(Value::Seq(items)) => items.first().and_then(class_of_ref),
        _ => None,
    }
}

/// The object of `level` (entity, name, class) called `name` whose class is
/// `wants` ("" for any), and a warning if there's none, or more than one (the
/// first is given). None and no warning for an empty name.
fn look_up(level: &[(Entity, String, String)], name: &str, wants: &str) -> (Option<Entity>, Option<String>) {
    if name.is_empty() {
        return (None, None);
    }
    let named: Vec<_> = level.iter().filter(|(_, n, _)| n == name).collect();
    let fitting: Vec<Entity> =
        named.iter().filter(|(_, _, class)| wants.is_empty() || class == wants).map(|(e, ..)| *e).collect();
    let warning = match fitting.len() {
        0 if named.is_empty() => Some(format!("names \"{name}\", which isn't in the level")),
        0 => Some(format!("names \"{name}\", which isn't a {wants}")),
        1 => None,
        n => Some(format!("names \"{name}\", and {n} objects are called that: the first is used")),
    };
    (fitting.first().copied(), warning)
}

/// `data` with every name in its fields that name an object replaced by that
/// object, as [`ObjectRef`] and C++'s `PS2_OBJECT` take it, for creating the
/// actor of `owner`. A name the level has no object for (or none of the class
/// the field takes) is none, with a warning; an empty one is none.
pub(crate) fn find_objects(world: &mut World, owner: Entity, data: &ActorData) -> ActorData {
    let objects = match world.resource::<ActorRegistry>().0.get(&data.class) {
        Some(class) if !class.objects.is_empty() => class.objects.clone(),
        _ => return data.clone(),
    };
    let mut query = world.query_filtered::<(Entity, &Name, Option<&ActorData>), With<LevelObject>>();
    let level: Vec<(Entity, String, String)> = query
        .iter(world)
        .map(|(e, name, actor)| (e, name.as_str().to_owned(), actor.map_or(String::new(), |a| a.class.clone())))
        .collect();
    let owner_name = world.get::<Name>(owner).map_or(String::new(), |n| n.as_str().to_owned());
    let mut found = data.clone();
    for (field, wants) in &objects {
        let find = |name: &str| -> Value {
            let mut map = Map::new();
            map.insert(Value::String(OBJECT.into()), Value::String(name.into()));
            let (entity, warning) = look_up(&level, name, wants);
            if let Some(entity) = entity {
                map.insert(Value::String(ENTITY.into()), Value::Number(Number::Integer(entity.to_bits() as i64)));
            }
            if let Some(warning) = warning {
                warn!("{} on \"{owner_name}\": {field} {warning}", data.class);
            }
            Value::Map(map)
        };
        let Some(value) = found.fields.get_mut(field) else { continue };
        let new = match &*value {
            Value::String(name) => find(name),
            Value::Seq(items) => Value::Seq(
                items
                    .iter()
                    .map(|item| match item {
                        Value::String(name) => find(name),
                        other => other.clone(),
                    })
                    .collect(),
            ),
            _ => continue,
        };
        *value = new;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_looked_up_with_a_warning_for_none_or_several() {
        let e = |n: u32| Entity::from_raw(n);
        let level = [
            (e(1), "Door".to_owned(), "Door".to_owned()),
            (e(2), "Lamp".to_owned(), String::new()),
            (e(3), "Lamp".to_owned(), String::new()),
            (e(4), "Box".to_owned(), String::new()),
        ];
        assert_eq!(look_up(&level, "Door", "Door"), (Some(e(1)), None));
        assert_eq!(look_up(&level, "", "Door"), (None, None), "none named");
        let (found, warning) = look_up(&level, "Box", "Door");
        assert_eq!(found, None);
        assert!(warning.unwrap().contains("isn't a Door"));
        assert!(look_up(&level, "Gone", "").1.unwrap().contains("isn't in the level"));
        // Two of one name: the first, and a warning.
        let (found, warning) = look_up(&level, "Lamp", "");
        assert_eq!(found, Some(e(2)));
        assert!(warning.unwrap().contains("2 objects are called that"));
    }
}
