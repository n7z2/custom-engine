//! Viewport selection and transform gizmo (Unreal style).
//!
//! * Left-click in the viewport selects the clicked object's root (hold
//!   **Alt** to select the exact mesh). Clicking empty space deselects.
//! * **W / E / R**: move / rotate / scale. Toolbar has world/local + snapping.
//! * The gizmo is drawn by egui on top of the viewport image
//!   (`transform-gizmo-egui`), and the selection gets a yellow bounding box.

use bevy::{
    picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings, RayCastVisibility},
    prelude::*,
    render::primitives::Aabb,
};
use bevy_egui::egui;
use ps2_engine::prelude::*;
use transform_gizmo_egui::{
    math::{DMat4, DQuat, DVec3, Transform as GizmoTransform},
    config::GizmoModeKind, Gizmo, GizmoConfig, GizmoExt, GizmoMode, GizmoOrientation,
};

use crate::{camera::EditorCamera, ui::EditorHidden, ui::EditorState};

#[derive(Resource, Clone, Copy)]
pub struct GizmoSettings {
    pub kind: GizmoModeKind,
    pub orientation: GizmoOrientation,
    pub snapping: bool,
}

impl Default for GizmoSettings {
    fn default() -> Self {
        Self {
            kind: GizmoModeKind::Translate,
            orientation: GizmoOrientation::Global,
            snapping: false,
        }
    }
}

fn to_dmat4(m: Mat4) -> DMat4 {
    DMat4::from_cols_array(&m.to_cols_array().map(f64::from))
}

/// Draws the gizmo for the selection inside `viewport` and applies any drag.
/// Returns true if the gizmo is under the mouse / being dragged.
#[allow(clippy::too_many_arguments)]
pub fn viewport_gizmo(
    ui: &egui::Ui,
    gizmo: &mut Gizmo,
    settings: &GizmoSettings,
    viewport: egui::Rect,
    camera: (&Camera, &GlobalTransform),
    selected: Entity,
    transforms: &mut Query<&mut Transform>,
    globals: &Query<&GlobalTransform>,
    parents: &Query<&ChildOf>,
) -> bool {
    let Ok(global) = globals.get(selected) else {
        return false;
    };
    let (cam, cam_global) = camera;

    let (snap_angle, snap_distance, snap_scale) = (15f32.to_radians(), 0.5, 0.25);
    gizmo.update_config(GizmoConfig {
        view_matrix: to_dmat4(cam_global.compute_matrix().inverse()).into(),
        projection_matrix: to_dmat4(cam.clip_from_view()).into(),
        viewport: transform_gizmo_egui::math::Rect::from_min_max(
            transform_gizmo_egui::math::Pos2::new(viewport.min.x, viewport.min.y),
            transform_gizmo_egui::math::Pos2::new(viewport.max.x, viewport.max.y),
        ),
        modes: GizmoMode::all_from_kind(settings.kind),
        orientation: settings.orientation,
        snapping: settings.snapping,
        snap_angle,
        snap_distance,
        snap_scale,
        ..*gizmo.config()
    });

    let (s, r, t) = global.to_scale_rotation_translation();
    let current = GizmoTransform::from_scale_rotation_translation(
        DVec3::new(s.x as f64, s.y as f64, s.z as f64),
        DQuat::from_xyzw(r.x as f64, r.y as f64, r.z as f64, r.w as f64),
        DVec3::new(t.x as f64, t.y as f64, t.z as f64),
    );

    if let Some((_, new)) = gizmo.interact(ui, &[current]) {
        if let Some(new) = new.first() {
            let t = DVec3::from(new.translation);
            let r = DQuat::from(new.rotation);
            let s = DVec3::from(new.scale);
            let world = Transform {
                translation: Vec3::new(t.x as f32, t.y as f32, t.z as f32),
                rotation: Quat::from_xyzw(r.x as f32, r.y as f32, r.z as f32, r.w as f32).normalize(),
                scale: Vec3::new(s.x as f32, s.y as f32, s.z as f32),
            };
            // Gizmo works in world space; convert back to the parent's space.
            let local = match parents.get(selected).ok().and_then(|p| globals.get(p.parent()).ok()) {
                Some(parent) => GlobalTransform::from(world).reparented_to(parent),
                None => world,
            };
            if let Ok(mut tf) = transforms.get_mut(selected) {
                *tf = local;
            }
        }
    }
    gizmo.is_focused()
}

/// Resolves a click queued by the viewport (`EditorState::pending_pick`).
pub fn process_viewport_pick(
    mut state: ResMut<EditorState>,
    mut ray_cast: MeshRayCast,
    cameras: Query<(&Camera, &GlobalTransform), With<EditorCamera>>,
    parents: Query<&ChildOf>,
    lights: Query<(Entity, &GlobalTransform), Or<(With<Ps2PointLight>, With<SoundSource>)>>,
    keys: Res<ButtonInput<KeyCode>>,
    ignore: Query<(), Or<(With<BlobShadowDecal>, With<EditorHidden>)>>,
) {
    let Some(pixel) = state.pending_pick.take() else {
        return;
    };
    let Ok((camera, cam_global)) = cameras.single() else {
        return;
    };
    // Lights and sounds have no mesh: click their shape.
    let light = lights
        .iter()
        .filter(|_| !state.game_view)
        .filter_map(|(light, at)| {
            let on_screen = camera.world_to_viewport(cam_global, at.translation()).ok()?;
            Some((light, on_screen.distance(pixel)))
        })
        .filter(|(_, distance)| *distance < 12.0)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((light, _)) = light {
        state.selected = Some(light);
        return;
    }
    let Ok(ray) = camera.viewport_to_world(cam_global, pixel) else {
        return;
    };
    let filter = |e: Entity| !ignore.contains(e);
    let settings = MeshRayCastSettings::default()
        .with_filter(&filter)
        .with_visibility(RayCastVisibility::Any);

    let hit = ray_cast.cast_ray(ray, &settings).first().map(|(e, _)| *e);
    state.selected = hit.map(|mut entity| {
        let exact = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
        if !exact {
            while let Ok(parent) = parents.get(entity) {
                entity = parent.parent();
            }
        }
        entity
    });
}

/// Lines that show where lights and sounds are, drawn over everything.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct LightShapes;

pub fn setup_light_shapes(mut store: ResMut<GizmoConfigStore>) {
    store.config_mut::<LightShapes>().0.depth_bias = -1.0;
}

/// Shape of every light; the selected one also shows how far it reaches.
pub fn draw_lights(
    state: Res<EditorState>,
    mut gizmos: Gizmos<LightShapes>,
    lights: Query<(Entity, &Ps2PointLight, &GlobalTransform)>,
) {
    if state.game_view {
        return;
    }
    for (entity, light, global) in &lights {
        let (_, rotation, at) = global.to_scale_rotation_translation();
        let selected = state.selected == Some(entity);
        let color = light.color.with_alpha(if selected { 1.0 } else { 0.6 });
        let end = rotation * Vec3::X * light.length / 2.0;
        gizmos.sphere(Isometry3d::from_translation(at), 0.06, color);
        if light.length > 0.0 {
            gizmos.line(at - end, at + end, color);
        }
        if let Some(angle) = light.angle {
            let reach = if selected { light.range } else { 0.4 };
            let (sin, cos) = angle.to_radians().sin_cos();
            let middle = at + rotation * Vec3::NEG_Z * reach * cos;
            gizmos.circle(Isometry3d::new(middle, rotation), reach * sin, color);
            for side in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y] {
                gizmos.line(at, middle + rotation * side * reach * sin, color);
            }
        } else if selected {
            for place in [at - end, at + end] {
                gizmos.sphere(Isometry3d::from_translation(place), light.range, color.with_alpha(0.25));
            }
        }
    }
}

/// W / E / R switch gizmo mode (when not flying the camera or typing).
pub fn gizmo_hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut contexts: bevy_egui::EguiContexts,
    mut settings: ResMut<GizmoSettings>,
    mut state: ResMut<EditorState>,
) {
    if mouse.pressed(MouseButton::Right)
        || contexts.try_ctx_mut().is_none_or(|c| c.wants_keyboard_input())
    {
        return;
    }
    if keys.just_pressed(KeyCode::KeyG) {
        state.game_view = !state.game_view;
    }
    if keys.just_pressed(KeyCode::KeyW) {
        settings.kind = GizmoModeKind::Translate;
    } else if keys.just_pressed(KeyCode::KeyE) {
        settings.kind = GizmoModeKind::Rotate;
    } else if keys.just_pressed(KeyCode::KeyR) {
        settings.kind = GizmoModeKind::Scale;
    }
}

/// Yellow bounding boxes around every mesh of the selection.
pub fn draw_selection_bounds(
    state: Res<EditorState>,
    mut gizmos: Gizmos,
    children: Query<&Children>,
    bounds: Query<(&Aabb, &GlobalTransform)>,
) {
    let Some(selected) = state.selected else {
        return;
    };
    let color = Color::srgb(1.0, 0.8, 0.1);
    for entity in std::iter::once(selected).chain(children.iter_descendants(selected)) {
        if let Ok((aabb, global)) = bounds.get(entity) {
            let local = Transform::from_translation(Vec3::from(aabb.center))
                .with_scale(Vec3::from(aabb.half_extents) * 2.0);
            gizmos.cuboid(
                GlobalTransform::from(global.compute_matrix() * local.compute_matrix()),
                color,
            );
        }
    }
}
