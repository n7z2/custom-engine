//! Rays, the player's look and view, and taking objects out of collision: the
//! general functions a game builds "use with E", picking up and the like from
//! (rule 13). Guide: `docs/manual/ActorContext.md`, "Rays and the view".

use avian3d::prelude::{SpatialQueryFilter, SpatialQueryPipeline};
use bevy::{ecs::entity_disabling::Disabled, prelude::*};

use super::ActorContext;
use crate::{
    character::{Character, Pawn},
    level::Tags,
    physics::{ColliderOwner, NotSolid},
    player::{eye_ray, PlayerCamera, PlayerController, ViewMode},
};

/// What a ray hit: [`ActorContext::ray`], [`ActorContext::look_ray`].
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// The level object hit: its root, as in the Outliner, not one of its meshes
    /// or colliders.
    pub object: Entity,
    /// Where the ray hit it.
    pub point: Vec3,
    /// Which way the surface it hit faces, length 1.
    pub normal: Vec3,
    /// How far from the start of the ray.
    pub distance: f32,
    /// The object's tags, as in its Details.
    pub tags: Vec<String>,
}

/// The level object a collider belongs to: its root.
fn root_of(world: &World, collider: Entity) -> Entity {
    let mut e = world.get::<ColliderOwner>(collider).map_or(collider, |owner| owner.0);
    while let Some(parent) = world.get::<ChildOf>(e) {
        e = parent.parent();
    }
    e
}

/// The first solid thing along a ray, leaving out the objects in `ignore` and
/// destroyed ones.
pub(crate) fn cast(world: &World, from: Vec3, direction: Vec3, max: f32, ignore: &[Entity]) -> Option<Hit> {
    let direction = Dir3::new(direction).ok()?;
    let pipeline = world.get_resource::<SpatialQueryPipeline>()?;
    let wanted = |collider: Entity| {
        let root = root_of(world, collider);
        !ignore.contains(&root) && world.get::<Disabled>(root).is_none()
    };
    let filter = SpatialQueryFilter::default();
    let hit = pipeline.cast_ray_predicate(from, direction, max, true, &filter, &wanted)?;
    let object = root_of(world, hit.entity);
    Some(Hit {
        object,
        point: from + direction * hit.distance,
        normal: hit.normal.normalize_or_zero(),
        distance: hit.distance,
        tags: world.get::<Tags>(object).map(|t| t.0.clone()).unwrap_or_default(),
    })
}

impl ActorContext<'_> {
    /// The first solid thing along a ray from `from`, up to `max` metres away,
    /// like Unity's `Physics.Raycast` or Unreal's `LineTraceByChannel`. This
    /// actor's own object is left out (Unreal's "Ignore Self").
    pub fn ray(&mut self, from: Vec3, direction: Vec3, max: f32) -> Option<Hit> {
        self.ray_ignoring(from, direction, max, &[])
    }

    /// [`ActorContext::ray`], also leaving out the objects in `ignore`.
    pub fn ray_ignoring(&mut self, from: Vec3, direction: Vec3, max: f32, ignore: &[Entity]) -> Option<Hit> {
        let mut left_out = ignore.to_vec();
        left_out.push(self.entity);
        cast(self.world, from, direction, max, &left_out)
    }

    /// What the player looks at, up to `max` metres from their eyes: the ray a
    /// game uses for "press E". Leaves out the player.
    pub fn look_ray(&mut self, max: f32) -> Option<Hit> {
        let mut players =
            self.world.query_filtered::<(Entity, &Transform, &Character, &Pawn), With<PlayerController>>();
        let (player, eye, forward) = players
            .iter(self.world)
            .next()
            .map(|(player, transform, character, pawn)| {
                let (eye, forward) = eye_ray(transform, character, pawn);
                (player, eye, forward)
            })?;
        cast(self.world, eye, *forward, max, &[player])
    }

    /// Where the player's view is and the way it faces (its `forward()`), like
    /// Unity's `Camera.main.transform`: to keep something in front of it. In
    /// first person, the player's eyes. Identity if there's no view.
    pub fn view_transform(&mut self) -> Transform {
        // Worked out from the look itself in first person: the camera only
        // follows after the actors, so it would be a frame behind.
        let mut players =
            self.world.query::<(&Transform, &Character, &Pawn, &PlayerController)>();
        let eyes = players.iter(self.world).next().filter(|p| p.3.view == ViewMode::FirstPerson);
        if let Some((transform, character, pawn, _)) = eyes {
            let (eye, _) = eye_ray(transform, character, pawn);
            let look = Quat::from_euler(EulerRot::YXZ, pawn.yaw, pawn.pitch, 0.0);
            return Transform::from_translation(eye).with_rotation(look);
        }
        let mut views = self.world.query_filtered::<&Transform, With<PlayerCamera>>();
        views.iter(self.world).next().copied().unwrap_or_default()
    }

    /// Whether the object collides, until play stops: not solid, the player
    /// walks through it and rays miss it (a thing being carried). A physics prop
    /// that isn't solid falls through the floor.
    pub fn set_solid(&mut self, entity: Entity, solid: bool) {
        let Ok(mut object) = self.world.get_entity_mut(entity) else { return };
        if solid {
            object.remove::<NotSolid>();
        } else {
            object.insert(NotSolid);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        level::{spawn_object, LevelObjectData, ObjectKind, Shape},
        testing::{floor, run, solid, stop, test_app},
    };

    fn boxed(name: &str, at: Vec3, tags: &[&str]) -> LevelObjectData {
        let mut data = solid(Shape::Cuboid { size: [1.0; 3] }, Transform::from_translation(at));
        data.name = name.into();
        data.tags = tags.iter().map(|t| t.to_string()).collect();
        data
    }

    #[test]
    fn rays_hit_the_first_object_and_leave_out_some() {
        let mut app = test_app(60.0);
        let near = spawn_object(app.world_mut(), &boxed("Near", Vec3::new(0.0, 1.0, -3.0), &["Crate"]));
        let far = spawn_object(app.world_mut(), &boxed("Far", Vec3::new(0.0, 1.0, -6.0), &[]));
        let me = spawn_object(app.world_mut(), &boxed("Me", Vec3::new(0.0, 1.0, 0.0), &[]));
        run(&mut app, 0.2);
        let world = app.world_mut();
        let mut ctx = ActorContext { world, entity: me };
        let from = Vec3::new(0.0, 1.0, 0.0);

        let hit = ctx.ray(from, Vec3::NEG_Z * 5.0, 10.0).expect("the near box");
        assert_eq!((hit.object, hit.tags.clone()), (near, vec!["Crate".to_string()]), "not itself");
        assert!((hit.distance - 2.5).abs() < 0.01, "{hit:?}");
        assert!(hit.point.abs_diff_eq(Vec3::new(0.0, 1.0, -2.5), 0.01) && hit.normal.abs_diff_eq(Vec3::Z, 0.01));

        assert_eq!(ctx.ray(from, Vec3::NEG_Z, 2.0), None, "too short");
        assert_eq!(ctx.ray_ignoring(from, Vec3::NEG_Z, 10.0, &[near]).map(|h| h.object), Some(far));
        assert_eq!(ctx.ray(from, Vec3::ZERO, 10.0), None, "no direction");
        ctx.destroy(near);
        assert_eq!(ctx.ray(from, Vec3::NEG_Z, 10.0).map(|h| h.object), Some(far), "destroyed");
    }

    #[test]
    fn the_player_looks_and_things_stop_being_solid() {
        let mut app = test_app(60.0);
        app.world_mut().spawn((Transform::default(), PlayerCamera));
        let player = LevelObjectData::new("Player", Transform::IDENTITY, ObjectKind::Player);
        spawn_object(app.world_mut(), &floor());
        let player = spawn_object(app.world_mut(), &player);
        let crate_ = spawn_object(app.world_mut(), &boxed("Crate", Vec3::new(0.0, 1.5, -2.0), &["Pickup"]));
        run(&mut app, 0.3);
        let mut ctx = ActorContext { world: app.world_mut(), entity: crate_ };

        let hit = ctx.look_ray(3.0).expect("the crate in front of the eyes");
        assert_eq!((hit.object, hit.tags), (crate_, vec!["Pickup".to_string()]));
        assert_eq!(ctx.look_ray(1.0), None);
        let view = ctx.view_transform();
        let eyes = ctx.position_of(player).unwrap() + Vec3::Y * ctx.get::<Character>(player).unwrap().eye_height;
        assert!(view.translation.abs_diff_eq(eyes, 0.01), "{view:?}");
        assert!(view.forward().abs_diff_eq(Vec3::NEG_Z, 0.01));

        ctx.set_solid(crate_, false);
        run(&mut app, 0.1);
        let mut ctx = ActorContext { world: app.world_mut(), entity: crate_ };
        assert_eq!(ctx.look_ray(3.0), None, "not solid: rays miss it");
        ctx.set_solid(crate_, true);
        run(&mut app, 0.1);
        let mut ctx = ActorContext { world: app.world_mut(), entity: crate_ };
        assert_eq!(ctx.look_ray(3.0).map(|h| h.object), Some(crate_));

        ctx.set_solid(crate_, false);
        stop(&mut app);
        assert!(app.world().get::<NotSolid>(crate_).is_none(), "solid again after Stop");
    }

    #[test]
    fn tags_added_while_playing_go_on_stop() {
        let mut app = test_app(60.0);
        let door = spawn_object(app.world_mut(), &boxed("Door", Vec3::ZERO, &["Door"]));
        run(&mut app, 0.1);
        let mut ctx = ActorContext { world: app.world_mut(), entity: door };
        ctx.add_tag(door, "Open");
        ctx.add_tag(door, " Open ");
        assert_eq!(ctx.tags_of(door), ["Door", "Open"]);
        ctx.remove_tag(door, "Door");
        assert_eq!(ctx.tags_of(door), ["Open"]);
        ctx.remove_tag(door, "Open");
        assert!(ctx.get::<Tags>(door).is_none());
        ctx.add_tag(door, "Open");
        stop(&mut app);
        assert_eq!(app.world().get::<Tags>(door).map(|t| t.0.clone()), Some(vec!["Door".to_string()]));
    }
}
