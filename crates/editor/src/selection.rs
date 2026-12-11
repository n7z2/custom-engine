//! What's selected, and hiding and locking objects while editing.

use bevy::prelude::*;
use ps2_engine::prelude::*;

/// The selected objects. The last one chosen is the main one: Details shows it,
/// and changes there go to the others too.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Selection(Vec<Entity>);

impl Selection {
    pub fn main(&self) -> Option<Entity> {
        self.0.last().copied()
    }

    pub fn all(&self) -> &[Entity] {
        &self.0
    }

    pub fn contains(&self, entity: Entity) -> bool {
        self.0.contains(&entity)
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// The last one becomes the main one.
    pub fn set(&mut self, entities: impl IntoIterator<Item = Entity>) {
        self.0.clear();
        self.add(entities);
    }

    pub fn add(&mut self, entities: impl IntoIterator<Item = Entity>) {
        for entity in entities {
            self.remove(entity);
            self.0.push(entity);
        }
    }

    pub fn toggle(&mut self, entity: Entity) {
        if self.contains(entity) {
            self.remove(entity);
        } else {
            self.0.push(entity);
        }
    }

    pub fn remove(&mut self, entity: Entity) {
        self.0.retain(|e| *e != entity);
    }

    pub fn retain(&mut self, keep: impl Fn(Entity) -> bool) {
        self.0.retain(|e| keep(*e));
    }
}

/// Ctrl or Shift: add to the selection instead of replacing it.
pub fn adding(keys: &ButtonInput<KeyCode>) -> bool {
    use KeyCode::*;
    keys.any_pressed([ControlLeft, ControlRight, ShiftLeft, ShiftRight])
}

/// Hidden objects are only hidden while editing.
pub fn show_or_hide(
    mode: Res<State<EngineMode>>,
    hidden: Query<Entity, With<HiddenInEditor>>,
    new: Query<Entity, Added<HiddenInEditor>>,
    mut shown_again: RemovedComponents<HiddenInEditor>,
    mut visibilities: Query<&mut Visibility>,
) {
    let editing = *mode.get() == EngineMode::Editing;
    let mut set = |entity: Entity, to: Visibility| {
        if let Ok(mut visibility) = visibilities.get_mut(entity) {
            *visibility = to;
        }
    };
    for entity in shown_again.read() {
        set(entity, Visibility::Inherited);
    }
    if mode.is_changed() {
        let to = if editing { Visibility::Hidden } else { Visibility::Inherited };
        hidden.iter().for_each(|entity| set(entity, to));
    } else if editing {
        new.iter().for_each(|entity| set(entity, Visibility::Hidden));
    }
}

/// A selected object goes away from the selection when it's hidden, or it could
/// be changed without seeing it.
pub fn set_hidden(world: &mut World, entities: &[Entity], hidden: bool) {
    for entity in entities {
        let Ok(mut object) = world.get_entity_mut(*entity) else { continue };
        if !object.contains::<LevelObject>() {
            continue;
        }
        if hidden {
            object.insert(HiddenInEditor);
            world.resource_mut::<crate::ui::EditorState>().selected.remove(*entity);
        } else {
            object.remove::<HiddenInEditor>();
        }
    }
}

pub fn set_locked(world: &mut World, entities: &[Entity], locked: bool) {
    for entity in entities {
        let Ok(mut object) = world.get_entity_mut(*entity) else { continue };
        if !object.contains::<LevelObject>() {
            continue;
        }
        if locked {
            object.insert(Locked);
        } else {
            object.remove::<Locked>();
        }
    }
}

pub fn show_all(world: &mut World) {
    let mut hidden = world.query_filtered::<Entity, With<HiddenInEditor>>();
    let hidden: Vec<Entity> = hidden.iter(world).collect();
    set_hidden(world, &hidden, false);
    let status = match hidden.len() {
        0 => "Nothing is hidden".into(),
        count => format!("Showing {count} hidden objects"),
    };
    world.resource_mut::<crate::ui::EditorState>().status = status;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_one_chosen_is_the_main_one() {
        let [a, b, c] = [1, 2, 3].map(Entity::from_raw);
        let mut selection = Selection::default();
        selection.set([a, b]);
        selection.toggle(c);
        assert_eq!((selection.main(), selection.all().len()), (Some(c), 3));
        selection.toggle(c);
        selection.add([a]);
        assert_eq!(selection.all(), [b, a]);
    }

    #[test]
    fn hidden_only_while_editing() {
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin)
            .init_state::<EngineMode>()
            .init_resource::<crate::ui::EditorState>()
            .add_systems(Update, show_or_hide);
        let data = LevelObjectData::new("Ceiling", Transform::IDENTITY, ObjectKind::Empty);
        let ceiling = spawn_object(app.world_mut(), &data);
        app.update();
        let is = |app: &App, expected: Visibility| {
            assert_eq!(app.world().get::<Visibility>(ceiling), Some(&expected));
        };
        set_hidden(app.world_mut(), &[ceiling], true);
        app.update();
        is(&app, Visibility::Hidden);
        app.world_mut().resource_mut::<NextState<EngineMode>>().set(EngineMode::Playing);
        app.update();
        is(&app, Visibility::Inherited);
        app.world_mut().resource_mut::<NextState<EngineMode>>().set(EngineMode::Editing);
        app.update();
        is(&app, Visibility::Hidden);
        show_all(app.world_mut());
        app.update();
        is(&app, Visibility::Inherited);
    }
}
