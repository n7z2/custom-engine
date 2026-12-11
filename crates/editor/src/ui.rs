//! Editor panels (egui). Each panel is its own system, chained so the
//! central viewport is laid out last.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};
use ps2_engine::{anim::SkeletonBakeJob, bake::clear_static, prelude::*};

use ron::{Number, Value};
use transform_gizmo_egui::{config::GizmoModeKind, Gizmo, GizmoOrientation};

use crate::{
    camera::{EditorCamera, EditorCameraPose},
    gizmo::{self, GizmoSettings},
    history::{EditorHistory, HistoryRequest},
    theme,
};

/// Entities hidden from the outliner (editor cameras etc.).
#[derive(Component, Default, Clone, Copy)]
pub struct EditorHidden;

#[derive(Resource)]
pub struct ViewportTexture(pub egui::TextureId);

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum BottomTab {
    #[default]
    Content,
    Sequencer,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ContentKind {
    Level,
    Model,
    Video,
    Sequence,
    Image,
    Other,
}

#[derive(Clone, Debug)]
pub struct ContentEntry {
    /// Path relative to `assets/`, forward slashes.
    pub path: String,
    pub kind: ContentKind,
}

#[derive(Resource, Default)]
pub struct EditorState {
    /// Draw only what the game draws, without the shapes of lights (G).
    pub game_view: bool,
    pub selected: Option<Entity>,
    pub viewport_hovered: bool,
    pub bottom_tab: BottomTab,
    pub content: Vec<ContentEntry>,
    pub content_scanned: bool,
    pub status: String,
    pub outliner_filter: String,
    /// Viewport click (render-target pixels) waiting to be ray-cast.
    pub pending_pick: Option<Vec2>,
    pub show_save_as: bool,
    pub save_as_name: String,
}

/// Spawns a level object next frame and selects it.
pub fn place_object(commands: &mut Commands, data: LevelObjectData) {
    commands.queue(move |world: &mut World| {
        let id = spawn_object(world, &data);
        world.resource_mut::<EditorState>().selected = Some(id);
    });
}

fn last_level_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.editor/last_level")
}

/// The level the editor should open on startup (from the previous session).
pub fn last_level() -> Option<PathBuf> {
    let path = PathBuf::from(std::fs::read_to_string(last_level_file()).ok()?.trim());
    path.exists().then_some(path)
}

pub fn remember_last_level(current: Res<CurrentLevel>) {
    if !current.is_changed() {
        return;
    }
    if let Some(path) = &current.path {
        let file = last_level_file();
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(file, path.to_string_lossy().as_bytes());
    }
}

/// Ctrl+S saves (asks for a name the first time).
pub fn save_shortcut(
    keys: Res<ButtonInput<KeyCode>>,
    current: Res<CurrentLevel>,
    mut state: ResMut<EditorState>,
    mut levels: EventWriter<LevelCommand>,
) {
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    if ctrl && keys.just_pressed(KeyCode::KeyS) {
        match &current.path {
            Some(path) => {
                levels.write(LevelCommand::Save(path.clone()));
            }
            None => open_save_as(&mut state, &current),
        }
    }
}

fn open_save_as(state: &mut EditorState, current: &CurrentLevel) {
    state.show_save_as = true;
    state.save_as_name = if current.name.is_empty() {
        "NewLevel".into()
    } else {
        current.name.clone()
    };
}

fn level_files() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(assets_root().join("levels"))
        .map(|dir| {
            dir.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.to_str()
                        .is_some_and(|s| s.ends_with(&format!(".{LEVEL_EXTENSION}")))
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

pub fn assets_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(ASSET_DIR)
}

// ---------------------------------------------------------------------------
// Menu + toolbar
// ---------------------------------------------------------------------------

pub fn ui_menu_bar(
    mut contexts: EguiContexts,
    mut state: ResMut<EditorState>,
    mode: Res<State<EngineMode>>,
    mut next_mode: ResMut<NextState<EngineMode>>,
    mut bake: EventWriter<BakeLightingRequest>,
    report: Res<BakeReport>,
    mut exit: EventWriter<AppExit>,
    time: Res<Time>,
    mut gizmo_settings: ResMut<GizmoSettings>,
    current: Res<CurrentLevel>,
    mut levels: EventWriter<LevelCommand>,
    mut commands: Commands,
    pose: Res<EditorCameraPose>,
    mut history: ResMut<EditorHistory>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else {
        return; // window closed / not ready
    };
    let playing = *mode.get() == EngineMode::Playing;

    egui::TopBottomPanel::top("menu_bar").show(ctx, |ui| {
        egui::menu::bar(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("New Empty Level").clicked() {
                    levels.write(LevelCommand::Replace(Level::empty("Untitled")));
                    state.selected = None;
                    ui.close_menu();
                }
                if ui.button("New Demo Level").clicked() {
                    levels.write(LevelCommand::Replace(demo_level()));
                    state.selected = None;
                    ui.close_menu();
                }
                ui.menu_button("Open Level", |ui| {
                    let files = level_files();
                    if files.is_empty() {
                        ui.label("No levels in assets/levels yet");
                    }
                    for file in files {
                        let label = file
                            .file_name()
                            .and_then(|f| f.to_str())
                            .unwrap_or("?")
                            .trim_end_matches(&format!(".{LEVEL_EXTENSION}"))
                            .to_owned();
                        if ui.button(label).clicked() {
                            levels.write(LevelCommand::Load(file));
                            state.selected = None;
                            ui.close_menu();
                        }
                    }
                });
                ui.separator();
                if ui.button("Save            Ctrl+S").clicked() {
                    match &current.path {
                        Some(path) => {
                            levels.write(LevelCommand::Save(path.clone()));
                        }
                        None => open_save_as(&mut state, &current),
                    }
                    ui.close_menu();
                }
                if ui.button("Save As…").clicked() {
                    open_save_as(&mut state, &current);
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Exit").clicked() {
                    exit.write(AppExit::Success);
                }
            });
            ui.menu_button("Edit", |ui| {
                for (verb, keys, request) in [
                    ("Undo", "Ctrl+Z", HistoryRequest::Undo),
                    ("Redo", "Ctrl+Y", HistoryRequest::Redo),
                ] {
                    let step = history.next_label(request);
                    let text = format!("{verb} {}", step.unwrap_or_default());
                    let button = egui::Button::new(text.trim_end()).shortcut_text(keys);
                    if ui.add_enabled(!playing && step.is_some(), button).clicked() {
                        history.request = Some(request);
                        ui.close_menu();
                    }
                }
            });
            ui.menu_button("Add", |ui| {
                let mut at = pose.0.translation + pose.0.forward() * 6.0;
                at.y = 0.0;
                let tf = Transform::from_translation(at);
                let grey = [0.7, 0.7, 0.7, 1.0];
                let prim = |shape| ObjectKind::Primitive {
                    shape,
                    color: grey,
                    texture: None,
                    vertex_color_is_lighting: true,
                    glow: false,
                };
                let wood = ObjectKind::Primitive {
                    shape: Shape::Cuboid { size: [0.8; 3] },
                    color: [0.6, 0.42, 0.22, 1.0],
                    texture: None,
                    vertex_color_is_lighting: true,
                    glow: false,
                };
                let lamp = |length| ObjectKind::PointLight {
                    color: [1.0, 0.85, 0.6],
                    intensity: 1.5,
                    range: 6.0,
                    mode: LightMobility::Baked,
                    length,
                    shadows: true,
                };
                let spot = ObjectKind::SpotLight {
                    color: [1.0, 0.85, 0.6],
                    intensity: 3.0,
                    range: 8.0,
                    angle: 35.0,
                    mode: LightMobility::Baked,
                    shadows: true,
                };
                let down = Transform::from_translation(at + Vec3::Y * 2.5)
                    .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2));
                let items: [(&str, LevelObjectData); 12] = [
                    ("Cube", LevelObjectData::new("Cube", tf.with_translation(at + Vec3::Y * 0.5), prim(Shape::Cuboid { size: [1.0; 3] })).with_static()),
                    ("Plane (subdivided)", LevelObjectData::new("Plane", tf, prim(Shape::Plane { size: [10.0, 10.0], subdivisions: 19 })).with_static()),
                    ("Sphere", LevelObjectData::new("Sphere", tf.with_translation(at + Vec3::Y * 0.5), prim(Shape::Sphere { radius: 0.5 })).with_static()),
                    ("Crate (physics)", LevelObjectData::new("Crate", tf.with_translation(at + Vec3::Y * 0.4), wood).with_blob_shadow().with_physics(30.0)),
                    ("Barrel (physics)", LevelObjectData::new("Barrel", tf.with_translation(at + Vec3::Y * 0.5), prim(Shape::Cylinder { radius: 0.35, height: 1.0 })).with_blob_shadow().with_physics(40.0)),
                    ("Point Light", LevelObjectData::new("Point Light", tf.with_translation(at + Vec3::Y * 2.0), lamp(0.0))),
                    ("Tube Light (light bar, neon)", LevelObjectData::new("Tube Light", tf.with_translation(at + Vec3::Y * 2.0), lamp(1.2))),
                    ("Spot Light", LevelObjectData::new("Spot Light", down, spot)),
                    ("TV (test pattern)", LevelObjectData::new("TV", tf, ObjectKind::Tv { video: None })),
                    ("Person (placeholder)", LevelObjectData::new("Person", tf, ObjectKind::Mannequin).with_blob_shadow()),
                    ("Player", LevelObjectData::new("Player", tf, ObjectKind::Player).with_blob_shadow()),
                    ("Empty", LevelObjectData::new("Empty", tf, ObjectKind::Empty)),
                ];
                for (label, data) in items {
                    if ui.button(label).clicked() {
                        place_object(&mut commands, data);
                        ui.close_menu();
                    }
                }
            });
            ui.menu_button("Build", |ui| {
                if ui.button("Bake Vertex Lighting").clicked() {
                    bake.write(BakeLightingRequest);
                    ui.close_menu();
                }
            });
            ui.menu_button("Help", |ui| {
                ui.label(
                    "Viewport: hold RMB + WASD / Q E to fly, scroll = speed, Shift = fast\n\
                     Click: select (Alt+click: exact mesh)   W/E/R: move/rotate/scale\n\
                     F: focus selected   G: hide light shapes   Delete: delete selected   F12: screenshot\n\
                     Ctrl+Z: undo   Ctrl+Y / Ctrl+Shift+Z: redo   Ctrl+S: save\n\
                     Play: WASD, Shift run, Space jump, E use, F flashlight, mouse look, V first/third person, Esc stop",
                );
            });
        });
    });

    egui::TopBottomPanel::top("toolbar")
        .frame(
            egui::Frame::default()
                .fill(egui::Color32::from_gray(20))
                .inner_margin(egui::Margin::symmetric(8, 6)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if theme::tool_button(ui, "▶  Play", theme::PLAY, !playing).clicked() {
                    next_mode.set(EngineMode::Playing);
                    state.status = "Playing — press Esc to stop".into();
                }
                if theme::tool_button(ui, "⏹  Stop", theme::STOP, playing).clicked() {
                    next_mode.set(EngineMode::Editing);
                    state.status.clear();
                }
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(4.0);
                // Gizmo mode (W / E / R), space and snapping.
                for (kind, label, key) in [
                    (GizmoModeKind::Translate, "✥ Move", "W"),
                    (GizmoModeKind::Rotate, "⟳ Rotate", "E"),
                    (GizmoModeKind::Scale, "⤢ Scale", "R"),
                ] {
                    if ui
                        .selectable_label(gizmo_settings.kind == kind, label)
                        .on_hover_text(format!("{label} ({key})"))
                        .clicked()
                    {
                        gizmo_settings.kind = kind;
                    }
                }
                let world = gizmo_settings.orientation == GizmoOrientation::Global;
                if ui
                    .selectable_label(false, if world { "🌐 World" } else { "📦 Local" })
                    .on_hover_text("Toggle world / local axes")
                    .clicked()
                {
                    gizmo_settings.orientation = if world {
                        GizmoOrientation::Local
                    } else {
                        GizmoOrientation::Global
                    };
                }
                ui.checkbox(&mut gizmo_settings.snapping, "Snap")
                    .on_hover_text("0.5 m / 15° / 0.25 steps");
                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);
                if theme::tool_button(ui, "💡  Bake Lighting", egui::Color32::from_gray(52), true)
                    .on_hover_text("Bake vertex lighting into all Static geometry")
                    .clicked()
                {
                    bake.write(BakeLightingRequest);
                    state.status = "Baking lighting…".into();
                }
            });
        });

    if state.show_save_as {
        let mut open = true;
        let mut save = false;
        egui::Window::new("Save Level As")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label("Name (saved to assets/levels/<name>.level.ron):");
                let edit = ui.text_edit_singleline(&mut state.save_as_name);
                edit.request_focus();
                if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    save = true;
                }
                if ui.button("Save").clicked() {
                    save = true;
                }
            });
        let name: String = state
            .save_as_name
            .trim()
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '))
            .collect();
        if save && !name.is_empty() {
            levels.write(LevelCommand::Save(level_path(&name)));
            state.show_save_as = false;
        } else if !open {
            state.show_save_as = false;
        }
    }

    // Status bar (declared before the content bottom panel so it sits below it).
    egui::TopBottomPanel::bottom("status_bar")
        .exact_height(22.0)
        .frame(
            egui::Frame::default()
                .fill(egui::Color32::from_gray(18))
                .inner_margin(egui::Margin::symmetric(8, 3)),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                let (dot, label) = if playing {
                    (theme::PLAY, "PLAYING")
                } else {
                    (theme::ACCENT, "EDITING")
                };
                ui.label(egui::RichText::new("●").color(dot));
                ui.label(egui::RichText::new(label).small().strong());
                ui.separator();
                let level = if current.name.is_empty() { "Untitled" } else { &current.name };
                let saved = if current.path.is_some() { "" } else { " (unsaved)" };
                ui.label(egui::RichText::new(format!("Level: {level}{saved}")).small());
                if let Some(message) = &current.message {
                    ui.label(egui::RichText::new(message).small().color(theme::TEXT_DIM));
                }
                ui.separator();
                let fps = 1.0 / time.delta_secs().max(1e-4);
                ui.label(egui::RichText::new(format!("{fps:.0} fps")).small().color(theme::TEXT_DIM));
                ui.separator();
                ui.label(
                    egui::RichText::new(format!(
                        "Last bake: {} meshes · {} verts · {:.0} ms",
                        report.meshes, report.vertices, report.millis
                    ))
                    .small()
                    .color(theme::TEXT_DIM),
                );
                if !state.status.is_empty() {
                    ui.separator();
                    ui.label(egui::RichText::new(&state.status).small());
                }
            });
        });
}

// ---------------------------------------------------------------------------
// Outliner
// ---------------------------------------------------------------------------

pub fn ui_outliner(
    mut contexts: EguiContexts,
    mut state: ResMut<EditorState>,
    roots: Query<
        Entity,
        (
            With<Name>,
            Without<ChildOf>,
            Without<EditorHidden>,
            Without<BlobShadowDecal>,
        ),
    >,
    names: Query<Option<&Name>>,
    children: Query<&Children>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else {
        return; // window closed / not ready
    };
    let mut roots: Vec<Entity> = roots.iter().collect();
    roots.sort();

    egui::SidePanel::left("outliner")
        .default_width(230.0)
        .resizable(true)
        .show(ctx, |ui| {
            theme::panel_title(ui, "Outliner");
            ui.add(
                egui::TextEdit::singleline(&mut state.outliner_filter)
                    .hint_text("🔍 Search…")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(4.0);
            let filter = state.outliner_filter.to_lowercase();
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for root in roots {
                    if !filter.is_empty() {
                        let name = names.get(root).ok().flatten().map(|n| n.as_str().to_lowercase());
                        if !name.is_some_and(|n| n.contains(&filter)) {
                            continue;
                        }
                    }
                    draw_entity_tree(ui, root, &names, &children, &mut state.selected);
                }
            });
        });
}

fn draw_entity_tree(
    ui: &mut egui::Ui,
    entity: Entity,
    names: &Query<Option<&Name>>,
    children: &Query<&Children>,
    selected: &mut Option<Entity>,
) {
    let label = match names.get(entity) {
        Ok(Some(n)) => n.as_str().to_owned(),
        _ => format!("Entity {}", entity.index()),
    };
    let is_selected = *selected == Some(entity);
    match children.get(entity) {
        Ok(kids) if !kids.is_empty() => {
            let kids = kids.to_vec();
            let id = ui.make_persistent_id(entity);
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false)
                .show_header(ui, |ui| {
                    if ui.selectable_label(is_selected, label).clicked() {
                        *selected = Some(entity);
                    }
                })
                .body(|ui| {
                    for kid in kids {
                        draw_entity_tree(ui, kid, names, children, selected);
                    }
                });
        }
        _ => {
            if ui.selectable_label(is_selected, label).clicked() {
                *selected = Some(entity);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Details / World Settings
// ---------------------------------------------------------------------------

fn vec3_row(ui: &mut egui::Ui, label: &str, v: &mut Vec3, speed: f64) -> bool {
    let mut changed = false;
    ui.label(label);
    ui.horizontal(|ui| {
        changed |= ui.add(egui::DragValue::new(&mut v.x).speed(speed).prefix("X ")).changed();
        changed |= ui.add(egui::DragValue::new(&mut v.y).speed(speed).prefix("Y ")).changed();
        changed |= ui.add(egui::DragValue::new(&mut v.z).speed(speed).prefix("Z ")).changed();
    });
    ui.end_row();
    changed
}

fn color_row(ui: &mut egui::Ui, label: &str, color: &mut Color) {
    let s = color.to_srgba();
    let mut rgb = [s.red, s.green, s.blue];
    ui.label(label);
    if ui.color_edit_button_rgb(&mut rgb).changed() {
        *color = Color::srgb(rgb[0], rgb[1], rgb[2]);
    }
    ui.end_row();
}

#[allow(clippy::too_many_arguments)]
pub fn ui_details(
    mut contexts: EguiContexts,
    mut state: ResMut<EditorState>,
    mut commands: Commands,
    mut transforms: Query<&mut Transform>,
    flags: Query<(Has<StaticGeometry>, Has<BlobShadow>)>,
    mut lights: Query<&mut Ps2PointLight>,
    objects: Query<(&LevelObject, Option<&PhysicsProp>, Option<&ActorData>)>,
    classes: Res<ActorRegistry>,
    mut env: ResMut<Ps2Environment>,
    libraries: Query<&AnimationLibrary>,
    clips: Res<Assets<AnimationClip>>,
    bake_job: Option<Res<SkeletonBakeJob>>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else {
        return; // window closed / not ready
    };

    // Drop a selection whose entity was despawned.
    if let Some(e) = state.selected {
        if flags.get(e).is_err() {
            state.selected = None;
        }
    }

    egui::SidePanel::right("details")
        .default_width(310.0)
        .resizable(true)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let Some(entity) = state.selected else {
                    world_settings(ui, &mut env);
                    return;
                };

                ui.horizontal(|ui| {
                    theme::panel_title(ui, "Details");
                    if ui.button("Deselect").clicked() {
                        state.selected = None;
                    }
                    if ui.button("Delete").clicked() {
                        commands.entity(entity).despawn();
                        state.selected = None;
                    }
                });
                ui.separator();

                // Transform
                if let Ok(mut tf) = transforms.get_mut(entity) {
                    let mut t = tf.translation;
                    let (ry, rx, rz) = tf.rotation.to_euler(EulerRot::YXZ);
                    let mut r = Vec3::new(rx.to_degrees(), ry.to_degrees(), rz.to_degrees());
                    let mut s = tf.scale;
                    let mut changed = false;
                    egui::CollapsingHeader::new("Transform")
                        .default_open(true)
                        .show(ui, |ui| {
                            egui::Grid::new("transform_grid").num_columns(2).show(ui, |ui| {
                                changed |= vec3_row(ui, "Location", &mut t, 0.05);
                                changed |= vec3_row(ui, "Rotation", &mut r, 0.5);
                                changed |= vec3_row(ui, "Scale", &mut s, 0.01);
                            });
                        });
                    if changed {
                        tf.translation = t;
                        tf.rotation = Quat::from_euler(
                            EulerRot::YXZ,
                            r.y.to_radians(),
                            r.x.to_radians(),
                            r.z.to_radians(),
                        );
                        tf.scale = s;
                    }
                }

                // Flags
                if let Ok((is_static, has_blob)) = flags.get(entity) {
                    egui::CollapsingHeader::new("Rendering")
                        .default_open(true)
                        .show(ui, |ui| {
                            let mut s = is_static;
                            if ui
                                .checkbox(&mut s, "Static (receives / casts baked lighting)")
                                .changed()
                            {
                                if s {
                                    // Baked light would stay behind if it moved.
                                    commands
                                        .entity(entity)
                                        .insert(StaticGeometry)
                                        .remove::<PhysicsProp>();
                                } else {
                                    commands.queue(move |world: &mut World| clear_static(world, entity));
                                }
                            }
                            let mut b = has_blob;
                            if ui.checkbox(&mut b, "Blob shadow (dynamic)").changed() {
                                if b {
                                    commands.entity(entity).insert(BlobShadow::default());
                                } else {
                                    commands.entity(entity).remove::<BlobShadow>();
                                }
                            }
                        });
                }

                // Physics
                if let Ok((
                    LevelObject(
                        ObjectKind::Primitive { .. } | ObjectKind::Model { .. } | ObjectKind::Tv { .. },
                    ),
                    prop,
                    _,
                )) = objects.get(entity)
                {
                    egui::CollapsingHeader::new("Physics")
                        .default_open(true)
                        .show(ui, |ui| {
                            let mut on = prop.is_some();
                            if ui
                                .checkbox(&mut on, "Simulate (falls, can be pushed)")
                                .on_hover_text("While playing. Turns off Static.")
                                .changed()
                            {
                                if on {
                                    commands.queue(move |world: &mut World| clear_static(world, entity));
                                    commands.entity(entity).insert(PhysicsProp::default());
                                } else {
                                    commands.entity(entity).remove::<PhysicsProp>();
                                }
                            }
                            if let Some(prop) = prop {
                                ui.horizontal(|ui| {
                                    ui.label("Mass");
                                    let mut mass = prop.mass;
                                    let field = egui::DragValue::new(&mut mass)
                                        .speed(0.5)
                                        .range(0.1..=10_000.0)
                                        .suffix(" kg");
                                    if ui.add(field).changed() {
                                        commands.entity(entity).insert(PhysicsProp { mass });
                                    }
                                });
                            }
                        });
                }

                // Game code
                if let Ok((_, _, actor)) = objects.get(entity) {
                    egui::CollapsingHeader::new("Actor class")
                        .default_open(true)
                        .show(ui, |ui| {
                            let mut edited = actor.cloned();
                            actor_settings(ui, &classes, &mut edited);
                            if edited.as_ref() != actor {
                                match edited {
                                    Some(actor) => commands.entity(entity).insert(actor),
                                    None => commands.entity(entity).remove::<ActorData>(),
                                };
                            }
                        });
                }

                // Light
                if let Ok(mut placed) = lights.get_mut(entity) {
                    let mut light = placed.clone();
                    egui::CollapsingHeader::new(if light.angle.is_some() { "Spot Light" } else { "Point / Tube Light" })
                        .id_salt("light")
                        .default_open(true)
                        .show(ui, |ui| {
                            egui::Grid::new("light_grid").num_columns(2).show(ui, |ui| {
                                color_row(ui, "Color", &mut light.color);
                                ui.label("Intensity");
                                ui.add(egui::DragValue::new(&mut light.intensity).speed(0.05).range(0.0..=50.0));
                                ui.end_row();
                                ui.label("Range");
                                ui.add(egui::DragValue::new(&mut light.range).speed(0.1).range(0.1..=500.0));
                                ui.end_row();
                                // A light is a bulb, a tube or a cone.
                                if let Some(angle) = &mut light.angle {
                                    ui.label("Cone angle");
                                    ui.add(egui::DragValue::new(angle).speed(0.5).range(1.0..=89.0).suffix("°"));
                                } else {
                                    ui.label("Tube length").on_hover_text("0 = a bulb. Along the X axis.");
                                    ui.add(egui::DragValue::new(&mut light.length).speed(0.02).range(0.0..=50.0).suffix(" m"));
                                }
                                ui.end_row();
                                ui.label("Shadows");
                                ui.checkbox(&mut light.shadows, "baked only")
                                    .on_hover_text("Off: a soft fill light that goes through everything");
                                ui.end_row();
                                ui.label("Mobility");
                                let current = light.mode;
                                egui::ComboBox::from_id_salt("light_mode")
                                    .selected_text(format!("{current:?}"))
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut light.mode, LightMobility::Dynamic, "Dynamic");
                                        ui.selectable_value(&mut light.mode, LightMobility::Baked, "Baked");
                                        ui.selectable_value(&mut light.mode, LightMobility::Both, "Both");
                                    });
                                ui.end_row();
                            });
                            ui.small("Baked lights need a re-bake (Build > Bake Vertex Lighting).");
                        });
                    placed.set_if_neq(light);
                }

                // Animation
                if let Ok(library) = libraries.get(entity) {
                    egui::CollapsingHeader::new("Animation")
                        .default_open(true)
                        .show(ui, |ui| {
                            if library.player.is_none() {
                                ui.label("Waiting for the skeleton to spawn...");
                            }
                            for name in library.clip_names() {
                                ui.horizontal(|ui| {
                                    ui.label(&name);
                                    if ui.button("Play").clicked() {
                                        commands.entity(entity).insert(PlayAnimation::looping(name.clone()));
                                    }
                                    let busy = bake_job.is_some();
                                    if ui
                                        .add_enabled(!busy, egui::Button::new("Bake → Sequencer"))
                                        .on_hover_text("Sample this clip into editable per-bone keyframes")
                                        .clicked()
                                    {
                                        match SkeletonBakeJob::start(library, &name, &clips, 30.0) {
                                            Some(job) => {
                                                commands.insert_resource(job);
                                                state.bottom_tab = BottomTab::Sequencer;
                                                state.status = format!("Baking {name}...");
                                            }
                                            None => state.status = "Clip not ready yet".into(),
                                        }
                                    }
                                });
                            }
                        });
                }
            });
        });
}

/// Class picker and the class's fields. Only fields that differ from the
/// defaults are stored; the arrow resets one.
fn actor_settings(ui: &mut egui::Ui, classes: &ActorRegistry, actor: &mut Option<ActorData>) {
    let current = actor.as_ref().map_or("None", |a| a.class.as_str()).to_owned();
    egui::ComboBox::from_id_salt("actor_class")
        .selected_text(&current)
        .show_ui(ui, |ui| {
            if ui.selectable_label(actor.is_none(), "None").clicked() {
                *actor = None;
            }
            for name in classes.0.keys() {
                if ui.selectable_label(*name == current, name).clicked() && *name != current {
                    *actor = Some(ActorData::new(name));
                }
            }
        });
    let Some(actor) = actor else { return };
    let Some(class) = classes.0.get(&actor.class) else {
        ui.colored_label(
            egui::Color32::from_rgb(230, 120, 90),
            "This class doesn't exist. Was it renamed, or not registered with add_actor?",
        );
        return;
    };
    egui::Grid::new("actor_fields").num_columns(3).show(ui, |ui| {
        for (name, default) in &class.defaults {
            let mut value = actor.fields.get(name).unwrap_or(default).clone();
            ui.label(name.replace('_', " "));
            let changed = match &mut value {
                Value::Bool(b) => ui.checkbox(b, "").changed(),
                Value::String(text) => {
                    ui.add(egui::TextEdit::singleline(text).desired_width(130.0)).changed()
                }
                Value::Number(number) => {
                    // Keep whole numbers whole: the field may be an integer.
                    let is_whole = matches!(default, Value::Number(Number::Integer(_)));
                    let mut n = number.into_f64();
                    let field = egui::DragValue::new(&mut n);
                    let field = if is_whole { field.fixed_decimals(0) } else { field.speed(0.05) };
                    let changed = ui.add(field).changed();
                    *number = if is_whole {
                        Number::Integer(n.round() as i64)
                    } else {
                        Number::new((n * 1000.0).round() / 1000.0)
                    };
                    changed
                }
                _ => {
                    ui.weak("set in code");
                    false
                }
            };
            if changed {
                actor.fields.insert(name.clone(), value);
            }
            if actor.fields.contains_key(name) && ui.small_button("↺").clicked() {
                actor.fields.remove(name);
            }
            ui.end_row();
        }
    });
}

fn world_settings(ui: &mut egui::Ui, env: &mut Ps2Environment) {
    theme::panel_title(ui, "World Settings");
    ui.small("Select something in the Outliner to edit it.");
    ui.separator();
    egui::Grid::new("world_grid").num_columns(2).show(ui, |ui| {
        color_row(ui, "Ambient", &mut env.ambient_color);
        ui.label("Ambient intensity");
        ui.add(egui::Slider::new(&mut env.ambient_intensity, 0.0..=2.0));
        ui.end_row();

        color_row(ui, "Sun", &mut env.sun_color);
        ui.label("Sun intensity");
        ui.add(egui::Slider::new(&mut env.sun_intensity, 0.0..=3.0));
        ui.end_row();
        let mut dir = env.sun_direction;
        if vec3_row(ui, "Sun direction", &mut dir, 0.01) {
            env.sun_direction = dir;
        }

        ui.label("Fog");
        ui.checkbox(&mut env.fog_enabled, "enabled");
        ui.end_row();
        color_row(ui, "Fog colour", &mut env.fog_color);
        ui.label("Fog start / end");
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut env.fog_start).speed(0.2));
            ui.add(egui::DragValue::new(&mut env.fog_end).speed(0.2));
        });
        ui.end_row();

        ui.label("Colour levels");
        ui.add(egui::Slider::new(&mut env.color_levels, 0.0..=255.0))
            .on_hover_text("31 = 16-bit RGB555 like the PS2 framebuffer, 0 = off");
        ui.end_row();
        ui.label("Dither");
        ui.checkbox(&mut env.dither, "4x4 ordered");
        ui.end_row();
    });
    ui.small("Sun and ambient light everything at once. For full control set both to 0 and place lights.");
    ui.small("Changes affect baked meshes after a re-bake.");
}

// ---------------------------------------------------------------------------
// Bottom panel: Content Browser + Sequencer
// ---------------------------------------------------------------------------

fn scan_assets(root: &Path) -> Vec<ContentEntry> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<ContentEntry>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let is_level = path
                .to_str()
                .is_some_and(|p| p.ends_with(&format!(".{LEVEL_EXTENSION}")));
            let kind = match ext.as_str() {
                _ if is_level => ContentKind::Level,
                "glb" | "gltf" => ContentKind::Model,
                "mp4" | "mkv" | "webm" | "mov" | "avi" | "mpg" | "mpeg" => ContentKind::Video,
                "ron" => ContentKind::Sequence,
                "png" | "jpg" | "jpeg" | "tga" | "bmp" | "ktx2" => ContentKind::Image,
                "gitkeep" => continue,
                _ => ContentKind::Other,
            };
            let rel = path.strip_prefix(root).unwrap_or(&path);
            out.push(ContentEntry {
                path: rel.to_string_lossy().replace('\\', "/"),
                kind,
            });
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

#[allow(clippy::too_many_arguments)]
pub fn ui_bottom_panel(
    mut contexts: EguiContexts,
    mut state: ResMut<EditorState>,
    mut commands: Commands,
    pose: Res<EditorCameraPose>,
    mut active: ResMut<ActiveSequence>,
    named: Query<(&Name, &Transform)>,
    mut levels: EventWriter<LevelCommand>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else {
        return; // window closed / not ready
    };
    egui::TopBottomPanel::bottom("bottom_panel")
        .resizable(true)
        .default_height(230.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut state.bottom_tab, BottomTab::Content, "Content Browser");
                ui.selectable_value(&mut state.bottom_tab, BottomTab::Sequencer, "Sequencer");
            });
            ui.separator();
            let tab = state.bottom_tab;
            match tab {
                BottomTab::Content => {
                    let mut spawn_at = pose.0.translation + pose.0.forward() * 6.0;
                    spawn_at.y = 0.0;
                    content_browser(
                        ui,
                        &mut state,
                        &mut commands,
                        spawn_at,
                        &mut active,
                        &mut levels,
                    );
                }
                BottomTab::Sequencer => {
                    let selected = state.selected;
                    sequencer(ui, &mut active, selected, &named, &mut state.status);
                }
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn content_browser(
    ui: &mut egui::Ui,
    state: &mut EditorState,
    commands: &mut Commands,
    spawn_at: Vec3,
    active: &mut ActiveSequence,
    levels: &mut EventWriter<LevelCommand>,
) {
    let root = assets_root();
    ui.horizontal(|ui| {
        if ui.button("⟳ Refresh").clicked() || !state.content_scanned {
            state.content = scan_assets(&root);
            state.content_scanned = true;
        }
        ui.label(format!(
            "{} — drop .glb/.gltf (Blender, Mixamo via tools/blender), videos, textures here",
            root.display()
        ));
    });

    egui::ScrollArea::vertical().show(ui, |ui| {
        if state.content.is_empty() {
            ui.label("No assets yet. Export a .glb from Blender into assets/models/ and press Refresh.");
        }
        egui::Grid::new("content_grid").striped(true).num_columns(3).show(ui, |ui| {
            for entry in state.content.clone() {
                let stem = Path::new(&entry.path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Asset")
                    .to_owned();
                ui.label(format!("{:?}", entry.kind));
                ui.label(&entry.path);
                ui.horizontal(|ui| match entry.kind {
                    ContentKind::Model => {
                        if ui
                            .button("Place static")
                            .on_hover_text("Level geometry: gets baked lighting")
                            .clicked()
                        {
                            place_object(
                                commands,
                                LevelObjectData::new(
                                    stem.clone(),
                                    Transform::from_translation(spawn_at),
                                    ObjectKind::Model {
                                        path: entry.path.clone(),
                                        animated: false,
                                        autoplay: None,
                                    },
                                )
                                .with_static(),
                            );
                        }
                        if ui
                            .button("Place animated")
                            .on_hover_text("Skinned character / prop: plays its animations")
                            .clicked()
                        {
                            place_object(
                                commands,
                                LevelObjectData::new(
                                    stem.clone(),
                                    Transform::from_translation(spawn_at),
                                    ObjectKind::Model {
                                        path: entry.path.clone(),
                                        animated: true,
                                        autoplay: None,
                                    },
                                )
                                .with_blob_shadow(),
                            );
                        }
                    }
                    ContentKind::Video => {
                        if ui.button("Place TV").clicked() {
                            place_object(
                                commands,
                                LevelObjectData::new(
                                    stem.clone(),
                                    Transform::from_translation(spawn_at),
                                    ObjectKind::Tv {
                                        video: Some(entry.path.clone()),
                                    },
                                ),
                            );
                        }
                    }
                    ContentKind::Level => {
                        if ui.button("Open").clicked() {
                            levels.write(LevelCommand::Load(root.join(&entry.path)));
                            state.selected = None;
                        }
                    }
                    ContentKind::Sequence => {
                        if ui.button("Open in Sequencer").clicked() {
                            match Sequence::load_ron(&root.join(&entry.path)) {
                                Ok(seq) => {
                                    *active = ActiveSequence {
                                        sequence: seq,
                                        scrubbed: true,
                                        ..default()
                                    };
                                    state.bottom_tab = BottomTab::Sequencer;
                                }
                                Err(e) => state.status = format!("Load failed: {e}"),
                            }
                        }
                    }
                    _ => {}
                });
                ui.end_row();
            }
        });
    });
}

fn sequencer(
    ui: &mut egui::Ui,
    active: &mut ActiveSequence,
    selected: Option<Entity>,
    named: &Query<(&Name, &Transform)>,
    status: &mut String,
) {
    // Transport + actions
    ui.horizontal(|ui| {
        ui.label("Name");
        ui.add(egui::TextEdit::singleline(&mut active.sequence.name).desired_width(140.0));
        if ui.button(if active.playing { "⏸" } else { "▶" }).clicked() {
            active.playing = !active.playing;
        }
        if ui.button("⏮").clicked() {
            active.time = 0.0;
            active.playing = false;
            active.scrubbed = true;
        }
        ui.checkbox(&mut active.looping, "Loop");
        ui.separator();
        ui.label("Time");
        let length = active.sequence.length;
        if ui
            .add(egui::DragValue::new(&mut active.time).speed(0.01).range(0.0..=length).suffix(" s"))
            .changed()
        {
            active.scrubbed = true;
        }
        ui.label("Length");
        ui.add(egui::DragValue::new(&mut active.sequence.length).speed(0.05).range(0.1..=600.0));
        ui.separator();

        let selected_named = selected.and_then(|e| named.get(e).ok());
        if ui
            .add_enabled(selected_named.is_some(), egui::Button::new("◆ Key selected"))
            .on_hover_text("Record the selected object's / bone's transform at the playhead")
            .clicked()
        {
            if let Some((name, transform)) = selected_named {
                let t = active.time;
                active.sequence.key_transform(name.as_str(), t, transform);
            }
        }
        if ui
            .add_enabled(selected_named.is_some(), egui::Button::new("✖ Delete key"))
            .clicked()
        {
            if let Some((name, _)) = selected_named {
                let t = active.time;
                let tol = 0.5 / active.sequence.fps.max(1.0);
                for track in &mut active.sequence.tracks {
                    if track.target.last().map(String::as_str) == Some(name.as_str()) {
                        track.remove_key_near(t, tol);
                    }
                }
            }
        }
        if ui.button("Save").clicked() {
            let path = assets_root()
                .join("sequences")
                .join(format!("{}.ron", active.sequence.name));
            *status = match active.sequence.save_ron(&path) {
                Ok(()) => format!("Saved {}", path.display()),
                Err(e) => format!("Save failed: {e}"),
            };
        }
        if ui.button("New").clicked() {
            *active = ActiveSequence::default();
        }
    });

    // Timeline
    let row_h = 18.0;
    let label_w = 170.0;
    let track_count = active.sequence.tracks.len();
    egui::ScrollArea::vertical().show(ui, |ui| {
        let height = row_h * (track_count.max(1) as f32 + 1.0);
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), height),
            egui::Sense::click_and_drag(),
        );
        let painter = ui.painter_at(rect);
        let timeline = egui::Rect::from_min_max(egui::pos2(rect.left() + label_w, rect.top()), rect.max);
        let length = active.sequence.length.max(0.01);
        let x_of = |t: f32| timeline.left() + t / length * timeline.width();

        painter.rect_filled(rect, 0.0, egui::Color32::from_gray(26));
        painter.rect_filled(
            egui::Rect::from_min_max(rect.min, egui::pos2(timeline.left(), rect.bottom())),
            0.0,
            egui::Color32::from_gray(34),
        );

        // Ruler: a tick per second, minor ticks per 0.25 s.
        let steps = (length * 4.0).ceil() as i32;
        for i in 0..=steps {
            let t = i as f32 * 0.25;
            let x = x_of(t);
            let major = i % 4 == 0;
            painter.line_segment(
                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                egui::Stroke::new(1.0_f32, egui::Color32::from_gray(if major { 60 } else { 38 })),
            );
            if major {
                painter.text(
                    egui::pos2(x + 3.0, rect.top() + 2.0),
                    egui::Align2::LEFT_TOP,
                    format!("{}s", i / 4),
                    egui::FontId::monospace(10.0),
                    egui::Color32::GRAY,
                );
            }
        }

        if track_count == 0 {
            painter.text(
                egui::pos2(rect.left() + 6.0, rect.top() + row_h * 1.5),
                egui::Align2::LEFT_CENTER,
                "No tracks: select an object, move it, and press ◆ Key selected. \
                 Or bake a clip from an animated model's Details panel.",
                egui::FontId::proportional(12.0),
                egui::Color32::LIGHT_GRAY,
            );
        }

        for (i, track) in active.sequence.tracks.iter().enumerate() {
            let y = rect.top() + row_h * (i as f32 + 1.0) + row_h * 0.5;
            painter.text(
                egui::pos2(rect.left() + 6.0, y),
                egui::Align2::LEFT_CENTER,
                track.label(),
                egui::FontId::proportional(12.0),
                egui::Color32::LIGHT_GRAY,
            );
            for key in &track.keys {
                let x = x_of(key.time);
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        egui::pos2(x, y - 5.0),
                        egui::pos2(x + 5.0, y),
                        egui::pos2(x, y + 5.0),
                        egui::pos2(x - 5.0, y),
                    ],
                    egui::Color32::from_rgb(240, 190, 60),
                    egui::Stroke::NONE,
                ));
            }
        }

        // Scrub by clicking / dragging on the timeline.
        if let Some(p) = response.interact_pointer_pos() {
            if p.x >= timeline.left() {
                active.time = ((p.x - timeline.left()) / timeline.width() * length).clamp(0.0, length);
                active.scrubbed = true;
            }
        }

        let x = x_of(active.time);
        painter.line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(255, 80, 40)),
        );
    });
}

// ---------------------------------------------------------------------------
// Viewport
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub fn ui_viewport(
    mut contexts: EguiContexts,
    mut state: ResMut<EditorState>,
    texture: Res<ViewportTexture>,
    target: Res<Ps2RenderTarget>,
    mode: Res<State<EngineMode>>,
    gizmo_settings: Res<GizmoSettings>,
    mut gizmo: Local<Gizmo>,
    cameras: Query<(&Camera, &GlobalTransform), With<EditorCamera>>,
    mut transforms: Query<&mut Transform>,
    globals: Query<&GlobalTransform>,
    parents: Query<&ChildOf>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else {
        return; // window closed / not ready
    };
    let editing = *mode.get() == EngineMode::Editing;
    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(egui::Color32::from_gray(12)))
        .show(ctx, |ui| {
            let (rect, _response) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
            let aspect = target.size.x as f32 / target.size.y as f32;
            let mut size = rect.size();
            if size.x / size.y.max(1.0) > aspect {
                size.x = size.y * aspect;
            } else {
                size.y = size.x / aspect;
            }
            let image_rect = egui::Rect::from_center_size(rect.center(), size);
            ui.painter().image(
                texture.0,
                image_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
            ui.painter().text(
                image_rect.left_top() + egui::vec2(8.0, 6.0),
                egui::Align2::LEFT_TOP,
                format!(
                    "Perspective · {}x{} · {:?}",
                    target.size.x,
                    target.size.y,
                    mode.get()
                ),
                egui::FontId::monospace(12.0),
                egui::Color32::from_rgb(230, 220, 120),
            );
            // Hover / click are read from raw pointer state rather than the
            // egui response: the gizmo places its own widget under the cursor,
            // which would otherwise steal hover and clicks from the viewport.
            let pointer = ui.input(|i| i.pointer.hover_pos());
            let over_viewport = pointer.is_some_and(|p| {
                rect.contains(p) && ui.ctx().layer_id_at(p) == Some(ui.layer_id())
            });
            state.viewport_hovered = over_viewport;
            let clicked = over_viewport && ui.input(|i| i.pointer.primary_clicked());

            if !editing {
                return;
            }

            // Transform gizmo for the selection.
            let mut over_gizmo = false;
            if let (Some(selected), Ok(camera)) = (state.selected, cameras.single()) {
                let ui = ui.new_child(egui::UiBuilder::new().max_rect(image_rect));
                over_gizmo = gizmo::viewport_gizmo(
                    &ui,
                    &mut gizmo,
                    &gizmo_settings,
                    image_rect,
                    camera,
                    selected,
                    &mut transforms,
                    &globals,
                    &parents,
                );
            }

            // Click to select (queued, resolved by `process_viewport_pick`).
            if clicked && !over_gizmo {
                if let Some(pos) = pointer {
                    if image_rect.contains(pos) {
                        let uv = (pos - image_rect.min) / image_rect.size();
                        state.pending_pick =
                            Some(Vec2::new(uv.x * target.size.x as f32, uv.y * target.size.y as f32));
                    }
                }
            }
        });
}
