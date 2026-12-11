//! Editor panels (egui). Each panel is its own system, chained so the
//! central viewport is laid out last.

use std::path::{Path, PathBuf};

use bevy::{prelude::*, window::WindowCloseRequested};
use bevy_egui::{egui, EguiContexts};
use ps2_engine::{anim::SkeletonBakeJob, bake::clear_static, prelude::*};

use ron::{Number, Value};
use transform_gizmo_egui::{config::GizmoModeKind, Gizmo, GizmoOrientation};

use crate::{
    camera::{EditorCamera, EditorCameraPose},
    content::{content_browser, Content, DraggedAsset, Placing},
    gizmo::{self, GizmoSettings},
    history::{EditorHistory, HistoryRequest},
    outliner::{self, Outliner},
    selection::Selection,
    sound_ui::{sound_picker, sound_settings, volume_menu},
    theme::{self, icons},
    thumbs::Thumbnails,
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

#[derive(Resource, Default)]
pub struct EditorState {
    /// Draw only what the game draws, without the shapes of lights (G).
    pub game_view: bool,
    pub selected: Selection,
    pub viewport_hovered: bool,
    pub bottom_tab: BottomTab,
    pub content: Content,
    pub status: String,
    pub outliner: Outliner,
    /// An asset to put in the level next frame.
    pub placing: Option<Placing>,
    /// An asset held over the viewport, shown where it would go.
    pub dragged_in: Option<Placing>,
    /// Put the selection on what's below it next frame (End).
    pub drop_to_floor: bool,
    /// The Content Browser and Sequencer are folded away (Ctrl+Space).
    pub bottom_hidden: bool,
    /// Viewport click (render-target pixels) waiting to be ray-cast.
    pub pending_pick: Option<Vec2>,
    /// Box dragged in the viewport (render-target pixels).
    pub pending_box: Option<Rect>,
    /// About to open something else or exit.
    pub leaving: Option<Leaving>,
    pub show_save_as: bool,
    pub save_as_name: String,
}

/// What happens to the open level next.
#[derive(Clone)]
pub enum Leave {
    New(Box<Level>),
    Open(PathBuf),
    Exit,
}

pub struct Leaving {
    to: Leave,
    /// Frames since it was asked for or since saving started.
    age: u32,
    saving: bool,
}

impl Leaving {
    pub fn new(to: Leave) -> Self {
        Self { to, age: 0, saving: false }
    }
}

/// Opens another level or exits, as soon as nothing unsaved would be lost.
#[allow(clippy::too_many_arguments)]
pub fn leave_level(
    mut state: ResMut<EditorState>,
    mut history: ResMut<EditorHistory>,
    mode: Res<State<EngineMode>>,
    mut next_mode: ResMut<NextState<EngineMode>>,
    mut close: EventReader<WindowCloseRequested>,
    mut levels: EventWriter<LevelCommand>,
    mut exit: EventWriter<AppExit>,
) {
    if close.read().count() > 0 && state.leaving.is_none() {
        state.leaving = Some(Leaving::new(Leave::Exit));
    }
    let naming = state.show_save_as;
    let Some(leaving) = &mut state.leaving else { return };
    if *mode.get() == EngineMode::Playing {
        // Saving now would save where things were pushed to.
        next_mode.set(EngineMode::Editing);
        return;
    }
    if leaving.age == 0 {
        history.look_now = true; // also what's still being typed
    }
    if !(leaving.saving && naming) {
        leaving.age += 1;
    }
    if leaving.age < 3 {
        return;
    }
    if history.unsaved() {
        // Saving failed, or no name was chosen: ask again.
        leaving.saving = false;
        return;
    }
    match leaving.to.clone() {
        Leave::New(level) => {
            levels.write(LevelCommand::Replace(*level));
        }
        Leave::Open(path) => {
            levels.write(LevelCommand::Load(path));
        }
        Leave::Exit => {
            exit.write(AppExit::Success);
        }
    }
    state.leaving = None;
    state.selected.clear();
}

/// "Save the changes?"
pub fn ui_unsaved(
    mut contexts: EguiContexts,
    mut state: ResMut<EditorState>,
    mut history: ResMut<EditorHistory>,
    current: Res<CurrentLevel>,
    mut levels: EventWriter<LevelCommand>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else { return };
    let asking = |l: &Leaving| l.age >= 3 && !l.saving;
    if !state.leaving.as_ref().is_some_and(asking) || !history.unsaved() {
        return;
    }
    let mut answer = None;
    let modal = egui::Modal::new("unsaved".into()).show(ctx, |ui| {
        ui.set_width(340.0);
        let name = if current.name.is_empty() { "Untitled" } else { &current.name };
        ui.label(egui::RichText::new(format!("Save the changes to {name}?")).font(theme::bold(15.0)));
        ui.add_space(4.0);
        ui.label("They're lost if you don't.");
        if let Some(message) = current.message.as_ref().filter(|m| m.starts_with("Save failed")) {
            ui.colored_label(theme::STOP, message);
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if theme::tool_button(ui, "Save", theme::ACCENT, true).clicked() {
                answer = Some(Answer::Save);
            }
            if ui.button("Don't save").clicked() {
                answer = Some(Answer::Discard);
            }
            if ui.button("Cancel").clicked() {
                answer = Some(Answer::Cancel);
            }
        });
    });
    if modal.should_close() {
        answer = Some(Answer::Cancel);
    }
    match answer {
        Some(Answer::Save) => {
            save_level(&mut state, &current, &mut levels);
            if let Some(leaving) = &mut state.leaving {
                (leaving.age, leaving.saving) = (0, true);
            }
        }
        Some(Answer::Discard) => history.forget_changes(),
        Some(Answer::Cancel) => state.leaving = None,
        None => {}
    }
}

enum Answer {
    Save,
    Discard,
    Cancel,
}

/// Spawns a level object next frame and selects it.
pub fn place_object(commands: &mut Commands, data: LevelObjectData) {
    commands.queue(move |world: &mut World| {
        let id = spawn_object(world, &data);
        world.resource_mut::<EditorState>().selected.set([id]);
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
        save_level(&mut state, &current, &mut levels);
    }
}

fn save_level(state: &mut EditorState, current: &CurrentLevel, levels: &mut EventWriter<LevelCommand>) {
    match &current.path {
        Some(path) => {
            levels.write(LevelCommand::Save(path.clone()));
        }
        None => open_save_as(state, current),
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
    time: Res<Time>,
    mut gizmo_settings: ResMut<GizmoSettings>,
    current: Res<CurrentLevel>,
    mut levels: EventWriter<LevelCommand>,
    mut commands: Commands,
    pose: Res<EditorCameraPose>,
    mut history: ResMut<EditorHistory>,
    mut volumes: ResMut<SoundVolumes>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else {
        return; // window closed / not ready
    };
    let playing = *mode.get() == EngineMode::Playing;

    egui::TopBottomPanel::top("menu_bar").show(ctx, |ui| {
        egui::menu::bar(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("New Empty Level").clicked() {
                    state.leaving = Some(Leaving::new(Leave::New(Level::empty("Untitled").into())));
                    ui.close_menu();
                }
                if ui.button("New Demo Level").clicked() {
                    state.leaving = Some(Leaving::new(Leave::New(demo_level().into())));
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
                            state.leaving = Some(Leaving::new(Leave::Open(file)));
                            ui.close_menu();
                        }
                    }
                });
                ui.separator();
                // While playing, things aren't where they belong.
                let save = egui::Button::new("Save").shortcut_text("Ctrl+S");
                if ui.add_enabled(!playing, save).clicked() {
                    save_level(&mut state, &current, &mut levels);
                    ui.close_menu();
                }
                if ui.add_enabled(!playing, egui::Button::new("Save As…")).clicked() {
                    open_save_as(&mut state, &current);
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Exit").clicked() {
                    state.leaving = Some(Leaving::new(Leave::Exit));
                    ui.close_menu();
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
                ui.separator();
                let drop = egui::Button::new("Drop to the floor").shortcut_text("End");
                if ui.add_enabled(!playing && !state.selected.all().is_empty(), drop).clicked() {
                    state.drop_to_floor = true;
                    ui.close_menu();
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
                let items: [(&str, LevelObjectData); 13] = [
                    ("Cube", LevelObjectData::new("Cube", tf.with_translation(at + Vec3::Y * 0.5), prim(Shape::Cuboid { size: [1.0; 3] })).with_static()),
                    ("Plane (subdivided)", LevelObjectData::new("Plane", tf, prim(Shape::Plane { size: [10.0, 10.0], subdivisions: 19 })).with_static()),
                    ("Sphere", LevelObjectData::new("Sphere", tf.with_translation(at + Vec3::Y * 0.5), prim(Shape::Sphere { radius: 0.5 })).with_static()),
                    ("Crate (physics)", LevelObjectData::new("Crate", tf.with_translation(at + Vec3::Y * 0.4), wood).with_blob_shadow().with_physics(30.0)),
                    ("Barrel (physics)", LevelObjectData::new("Barrel", tf.with_translation(at + Vec3::Y * 0.5), prim(Shape::Cylinder { radius: 0.35, height: 1.0 })).with_blob_shadow().with_physics(40.0)),
                    ("Point Light", LevelObjectData::new("Point Light", tf.with_translation(at + Vec3::Y * 2.0), lamp(0.0))),
                    ("Tube Light (light bar, neon)", LevelObjectData::new("Tube Light", tf.with_translation(at + Vec3::Y * 2.0), lamp(1.2))),
                    ("Spot Light", LevelObjectData::new("Spot Light", down, spot)),
                    ("Sound", LevelObjectData::new("Sound", tf.with_translation(at + Vec3::Y), ObjectKind::Sound(SoundSource::ambient("")))),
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
            ui.menu_button("Sound", |ui| {
                let mut edited = volumes.clone();
                volume_menu(ui, &mut edited, &mut commands);
                volumes.set_if_neq(edited);
            });
            ui.menu_button("Help", |ui| {
                ui.label(
                    "Viewport: hold RMB + WASD / Q E to fly, scroll = speed, Shift = fast\n\
                     Click: select (Alt+click: exact mesh)   W/E/R: move/rotate/scale\n\
                     Ctrl or Shift+click: several   Drag over the view: everything in the box   Ctrl+A: all\n\
                     H: hide   Ctrl+H: show all hidden   F: focus selected   End: drop to the floor\n\
                     G: hide light and sound shapes   F12: screenshot\n\
                     F2: rename   Ctrl+D: duplicate   Delete: delete   Ctrl+Space: Content Browser on / off\n\
                     Ctrl+Z: undo   Ctrl+Y / Ctrl+Shift+Z: redo   Ctrl+S: save\n\
                     Play: WASD, Shift run, Space jump, E use, F flashlight, mouse look, V first/third person, Esc stop",
                );
            });
        });
    });

    egui::TopBottomPanel::top("toolbar")
        .frame(
            egui::Frame::default()
                .fill(theme::BG_BAR)
                .inner_margin(egui::Margin::symmetric(8, 6)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if playing {
                    let stop = format!("{}  Stop", icons::STOP);
                    if theme::tool_button(ui, &stop, theme::STOP, true).on_hover_text("Esc").clicked() {
                        next_mode.set(EngineMode::Editing);
                        state.status.clear();
                    }
                } else {
                    let play = format!("{}  Play", icons::PLAY);
                    if theme::tool_button(ui, &play, theme::PLAY, true).clicked() {
                        next_mode.set(EngineMode::Playing);
                        state.status = "Press Esc to stop".into();
                    }
                }
                ui.separator();
                ui.spacing_mut().item_spacing.x = 4.0;
                // Gizmo mode (W / E / R), space and snapping.
                for (kind, icon, hint) in [
                    (GizmoModeKind::Translate, icons::ARROWS_OUT_CARDINAL, "Move (W)"),
                    (GizmoModeKind::Rotate, icons::ARROW_CLOCKWISE, "Rotate (E)"),
                    (GizmoModeKind::Scale, icons::RESIZE, "Scale (R)"),
                ] {
                    let icon = egui::RichText::new(icon).size(17.0);
                    let on = gizmo_settings.kind == kind;
                    if theme::toggle(ui, on, icon, hint).clicked() {
                        gizmo_settings.kind = kind;
                    }
                }
                ui.separator();
                let world = gizmo_settings.orientation == GizmoOrientation::Global;
                let axes = if world {
                    format!("{}  World", icons::GLOBE)
                } else {
                    format!("{}  Local", icons::CUBE)
                };
                if theme::toggle(ui, false, axes, "Along the axes of the world or of the object").clicked() {
                    gizmo_settings.orientation =
                        if world { GizmoOrientation::Local } else { GizmoOrientation::Global };
                }
                let snap = format!("{}  Snap", icons::MAGNET);
                if theme::toggle(ui, gizmo_settings.snapping, snap, "Steps of 0.5 m, 15° and 0.25").clicked() {
                    gizmo_settings.snapping = !gizmo_settings.snapping;
                }
                ui.separator();
                let bake_button = format!("{}  Bake lighting", icons::LIGHTBULB);
                if theme::toggle(ui, false, bake_button, "Work out the light of Baked lights on Static objects").clicked() {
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
        .exact_height(26.0)
        .frame(
            egui::Frame::default()
                .fill(theme::BG_DARKEST)
                .inner_margin(egui::Margin::symmetric(8, 3)),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                let open = !state.bottom_hidden;
                let drawer = egui::RichText::new(format!("{}  Content Browser", icons::FOLDERS)).size(12.0);
                if theme::toggle(ui, open, drawer, "Show or hide the panel (Ctrl+Space)").clicked() {
                    state.bottom_hidden = open;
                }
                ui.separator();
                let (dot, label) = if playing {
                    (theme::PLAY, "PLAYING")
                } else {
                    (theme::ACCENT, "EDITING")
                };
                let (_, at) = ui.allocate_space(egui::vec2(8.0, 8.0));
                ui.painter().circle_filled(at.center(), 4.0, dot);
                ui.label(egui::RichText::new(label).small().strong());
                ui.separator();
                let level = if current.name.is_empty() { "Untitled" } else { &current.name };
                ui.label(egui::RichText::new(format!("Level: {level}")).small());
                if history.unsaved() {
                    ui.label(egui::RichText::new("Not saved").small().color(theme::kind::LEVEL))
                        .on_hover_text("Ctrl+S saves");
                }
                if let Some(message) = &current.message {
                    ui.label(egui::RichText::new(message).small().color(theme::TEXT_DIM));
                }
                ui.separator();
                let fps = 1.0 / time.delta_secs().max(1e-4);
                ui.label(egui::RichText::new(format!("{fps:.0} fps")).small().color(theme::TEXT_DIM));
                ui.separator();
                ui.label(
                    egui::RichText::new(format!(
                        "Light baked in {:.0} ms",
                        report.millis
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
// Details / World Settings
// ---------------------------------------------------------------------------

fn vec3_row(ui: &mut egui::Ui, label: &str, v: &mut Vec3, speed: f64) -> bool {
    let mut changed = false;
    ui.label(label);
    ui.horizontal(|ui| {
        changed |= ui.add(egui::DragValue::new(&mut v.x).speed(speed).max_decimals(2).prefix("X ")).changed();
        changed |= ui.add(egui::DragValue::new(&mut v.y).speed(speed).max_decimals(2).prefix("Y ")).changed();
        changed |= ui.add(egui::DragValue::new(&mut v.z).speed(speed).max_decimals(2).prefix("Z ")).changed();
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
    mut sources: Query<&mut SoundSource>,
    objects: Query<(&LevelObject, Option<&PhysicsProp>, Option<&ActorData>, Option<&Footsteps>)>,
    classes: Res<ActorRegistry>,
    mut env: ResMut<Ps2Environment>,
    libraries: Query<&AnimationLibrary>,
    clips: Res<Assets<AnimationClip>>,
    bake_job: Option<Res<SkeletonBakeJob>>,
    names: Query<&Name>,
    locked: Query<(), With<Locked>>,
    parents: Query<&ChildOf>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else {
        return; // window closed / not ready
    };
    let kind = |e: Entity| objects.get(e).ok().map(|o| &o.0 .0);
    let is_solid = |e: Entity| {
        use ObjectKind::*;
        matches!(kind(e), Some(Primitive { .. } | Model { .. } | Tv { .. }))
    };
    // Also parts of models, people and the player, but not lights and sounds.
    let has_surface = |e: Entity| {
        use ObjectKind::*;
        !matches!(kind(e), Some(PointLight { .. } | SpotLight { .. } | Sound(_) | Empty))
    };

    // Drop a selection whose entity was despawned.
    if state.selected.all().iter().any(|e| flags.get(*e).is_err()) {
        state.selected.retain(|e| flags.contains(e));
    }

    egui::SidePanel::right("details")
        .default_width(310.0)
        .resizable(true)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let Some(entity) = state.selected.main() else {
                    world_settings(ui, &mut env);
                    return;
                };
                let sounds = state.content.sounds();
                let all = state.selected.all().to_vec();
                let others: Vec<Entity> = all.iter().copied().filter(|e| *e != entity).collect();

                theme::panel_title(ui, "Details", |ui| {
                    if theme::icon_button(ui, icons::X, "Deselect").clicked() {
                        state.selected.clear();
                    }
                    if theme::icon_button(ui, icons::TRASH, "Delete (Del)").clicked() {
                        let all = all.clone();
                        commands.queue(move |world: &mut World| outliner::delete(world, &all));
                    }
                });
                if !others.is_empty() {
                    ui.label(egui::RichText::new(format!("{} objects", all.len())).font(theme::bold(15.0)));
                    let shown = names.get(entity).map_or("the last one", Name::as_str);
                    ui.label(
                        egui::RichText::new(format!("Showing {shown}. What you change here changes in all of them."))
                            .size(11.5)
                            .color(theme::TEXT_DIM),
                    );
                    ui.add_space(4.0);
                } else if let Ok(name) = names.get(entity) {
                    let mut text = name.to_string();
                    let field = egui::TextEdit::singleline(&mut text)
                        .font(theme::bold(13.5))
                        .margin(egui::Margin::symmetric(8, 5))
                        .desired_width(f32::INFINITY);
                    if ui.add(field).changed() {
                        commands.entity(entity).insert(Name::new(text));
                    }
                    ui.add_space(4.0);
                }

                // Transform
                let is_locked = locked.contains(entity);
                let moved_too = gizmo::movable(&state.selected, &locked, &parents);
                let mut moved = None;
                if let Ok(mut tf) = transforms.get_mut(entity) {
                    let mut t = tf.translation;
                    let (ry, rx, rz) = tf.rotation.to_euler(EulerRot::YXZ);
                    let mut r = Vec3::new(rx.to_degrees(), ry.to_degrees(), rz.to_degrees());
                    let mut s = tf.scale;
                    let mut changed = false;
                    theme::section(ui, "Transform", |ui| {
                            if is_locked {
                                ui.weak(format!("{}  Locked. Unlock it in the Outliner.", icons::LOCK_SIMPLE));
                                ui.disable();
                            }
                            egui::Grid::new("transform_grid").num_columns(2).show(ui, |ui| {
                                changed |= vec3_row(ui, "Location", &mut t, 0.05);
                                changed |= vec3_row(ui, "Rotation", &mut r, 0.5);
                                changed |= vec3_row(ui, "Scale", &mut s, 0.01);
                            });
                        });
                    if changed {
                        let before = *tf;
                        tf.translation = t;
                        tf.rotation = Quat::from_euler(
                            EulerRot::YXZ,
                            r.y.to_radians(),
                            r.x.to_radians(),
                            r.z.to_radians(),
                        );
                        tf.scale = s;
                        moved = Some((before, *tf));
                    }
                }
                if let Some((before, after)) = moved {
                    for other in moved_too.iter().filter(|e| **e != entity) {
                        if let Ok(mut tf) = transforms.get_mut(*other) {
                            *tf = move_along(*tf, before, after);
                        }
                    }
                }

                // Flags
                if let Ok((is_static, has_blob)) = flags.get(entity) {
                    theme::section(ui, "Rendering", |ui| {
                            let mut s = is_static;
                            if ui
                                .checkbox(&mut s, "Static (receives / casts baked lighting)")
                                .changed()
                            {
                                for &entity in all.iter().filter(|e| has_surface(**e)) {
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
                            }
                            let mut b = has_blob;
                            if ui.checkbox(&mut b, "Blob shadow (dynamic)").changed() {
                                for &entity in all.iter().filter(|e| has_surface(**e)) {
                                    if b {
                                        commands.entity(entity).insert(BlobShadow::default());
                                    } else {
                                        commands.entity(entity).remove::<BlobShadow>();
                                    }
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
                    footsteps,
                )) = objects.get(entity)
                {
                    theme::section(ui, "Physics", |ui| {
                            let mut on = prop.is_some();
                            if ui
                                .checkbox(&mut on, "Simulate (falls, can be pushed)")
                                .on_hover_text("While playing. Turns off Static.")
                                .changed()
                            {
                                for &entity in all.iter().filter(|e| is_solid(**e)) {
                                    if on {
                                        commands.queue(move |world: &mut World| clear_static(world, entity));
                                        commands.entity(entity).insert(PhysicsProp::default());
                                    } else {
                                        commands.entity(entity).remove::<PhysicsProp>();
                                    }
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
                                        let simulated = |e: &Entity| objects.get(*e).is_ok_and(|o| o.1.is_some());
                                        for entity in all.iter().copied().filter(simulated) {
                                            commands.entity(entity).insert(PhysicsProp { mass });
                                        }
                                    }
                                });
                            }
                            ui.horizontal(|ui| {
                                ui.label("Footsteps").on_hover_text("The sound of walking on it");
                                let mut sound = footsteps.map(|f| f.0.clone()).unwrap_or_default();
                                if sound_picker(ui, "footsteps", &mut sound, &sounds, &mut commands) {
                                    for &entity in all.iter().filter(|e| is_solid(**e)) {
                                        if sound.is_empty() {
                                            commands.entity(entity).remove::<Footsteps>();
                                        } else {
                                            commands.entity(entity).insert(Footsteps(sound.clone()));
                                        }
                                    }
                                }
                            });
                        });
                }

                // Sound
                let mut edited_sound = None;
                if let Ok(mut placed) = sources.get_mut(entity) {
                    let mut source = placed.clone();
                    theme::section(ui, "Sound", |ui| {
                        sound_settings(ui, &mut source, &sounds, entity, &mut commands);
                    });
                    if *placed != source {
                        edited_sound = Some((placed.clone(), source.clone()));
                        *placed = source;
                    }
                }
                if let Some((before, after)) = edited_sound {
                    for other in &others {
                        if let Ok(mut source) = sources.get_mut(*other) {
                            copy_sound_changes(&mut source, &before, &after);
                        }
                    }
                }

                // Game code
                if let Ok((_, _, actor, _)) = objects.get(entity) {
                    theme::section(ui, "Actor class", |ui| {
                            let mut edited = actor.cloned();
                            actor_settings(ui, &classes, &mut edited, &sounds, &mut commands);
                            if edited.as_ref() != actor {
                                for &other in all.iter().filter(|e| objects.contains(**e)) {
                                    let old = objects.get(other).ok().and_then(|o| o.2);
                                    match actor_changes(old, actor, edited.as_ref()) {
                                        Some(actor) => commands.entity(other).insert(actor),
                                        None => commands.entity(other).remove::<ActorData>(),
                                    };
                                }
                            }
                        });
                }

                // Light
                let mut edited_light = None;
                if let Ok(mut placed) = lights.get_mut(entity) {
                    let mut light = placed.clone();
                    theme::section(ui, if light.angle.is_some() { "Spot Light" } else { "Point / Tube Light" }, |ui| {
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
                    if *placed != light {
                        edited_light = Some((placed.clone(), light.clone()));
                        *placed = light;
                    }
                }
                if let Some((before, after)) = edited_light {
                    for other in &others {
                        if let Ok(mut light) = lights.get_mut(*other) {
                            copy_light_changes(&mut light, &before, &after);
                        }
                    }
                }

                // Animation
                if let Ok(library) = libraries.get(entity) {
                    theme::section(ui, "Animation", |ui| {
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

/// Does to `other` what was done to the main object: moves it just as far, and
/// sets the turn and size that were edited.
fn move_along(mut other: Transform, before: Transform, after: Transform) -> Transform {
    other.translation += after.translation - before.translation;
    if after.rotation != before.rotation {
        other.rotation = after.rotation;
    }
    for axis in 0..3 {
        if after.scale[axis] != before.scale[axis] {
            other.scale[axis] = after.scale[axis];
        }
    }
    other
}

/// Copies each of these fields that was edited.
macro_rules! copy_changes {
    ($to:expr, $before:expr, $after:expr, $($field:ident)*) => {
        $(if $before.$field != $after.$field {
            $to.$field = $after.$field.clone();
        })*
    };
}

fn copy_light_changes(to: &mut Ps2PointLight, before: &Ps2PointLight, after: &Ps2PointLight) {
    copy_changes!(to, before, after, color intensity range mode length shadows);
    // Only between spots: it's what makes a light one.
    if to.angle.is_some() && after.angle.is_some() {
        copy_changes!(to, before, after, angle);
    }
}

fn copy_sound_changes(to: &mut SoundSource, before: &SoundSource, after: &SoundSource) {
    copy_changes!(to, before, after, sound volume pitch vary_volume vary_pitch looping pause auto_play fade bus attenuation);
}

/// What another object's class becomes after editing the main one's from
/// `before` to `after`. Objects of a different class keep it, unless the class
/// itself was changed.
fn actor_changes(
    old: Option<&ActorData>,
    before: Option<&ActorData>,
    after: Option<&ActorData>,
) -> Option<ActorData> {
    let class = |actor: Option<&ActorData>| actor.map(|a| a.class.clone());
    let (Some(before), Some(after)) = (before, after.filter(|_| class(before) == class(after))) else {
        return after.cloned();
    };
    let mut new = old.cloned()?;
    if new.class != after.class {
        return Some(new);
    }
    for name in before.fields.keys().chain(after.fields.keys()) {
        if before.fields.get(name) != after.fields.get(name) {
            match after.fields.get(name) {
                Some(value) => new.fields.insert(name.clone(), value.clone()),
                None => new.fields.remove(name),
            };
        }
    }
    Some(new)
}

/// Class picker and the class's fields. Only fields that differ from the
/// defaults are stored; the arrow resets one.
///
/// Text fields with "sound" in their name get a list of the sounds in `assets/`.
fn actor_settings(
    ui: &mut egui::Ui,
    classes: &ActorRegistry,
    actor: &mut Option<ActorData>,
    sounds: &[String],
    commands: &mut Commands,
) {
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
                Value::String(text) if name.contains("sound") => {
                    sound_picker(ui, name, text, sounds, commands)
                }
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
    theme::panel_title(ui, "World Settings", |_| ());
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

#[allow(clippy::too_many_arguments)]
pub fn ui_bottom_panel(
    mut contexts: EguiContexts,
    mut state: ResMut<EditorState>,
    mut commands: Commands,
    mut thumbs: ResMut<Thumbnails>,
    images: Res<Assets<Image>>,
    mut active: ResMut<ActiveSequence>,
    named: Query<(&Name, &Transform)>,
    mode: Res<State<EngineMode>>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else {
        return; // window closed / not ready
    };
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Space)) {
        state.bottom_hidden = !state.bottom_hidden;
    }
    egui::TopBottomPanel::bottom("bottom_panel")
        .resizable(true)
        .default_height(290.0)
        .min_height(140.0)
        .show_animated(ctx, !state.bottom_hidden, |ui| {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (tab, icon, name) in [
                    (BottomTab::Content, icons::FOLDERS, "Content Browser"),
                    (BottomTab::Sequencer, icons::FILM_STRIP, "Sequencer"),
                ] {
                    let on = state.bottom_tab == tab;
                    if theme::toggle(ui, on, format!("{icon}  {name}"), "").clicked() {
                        state.bottom_tab = tab;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::icon_button(ui, icons::CARET_DOWN, "Hide (Ctrl+Space)").clicked() {
                        state.bottom_hidden = true;
                    }
                });
            });
            ui.separator();
            let tab = state.bottom_tab;
            match tab {
                BottomTab::Content => {
                    content_browser(
                        ui,
                        &mut state,
                        &mut commands,
                        &mut active,
                        (&mut thumbs, &images),
                        *mode.get() == EngineMode::Editing,
                    );
                }
                BottomTab::Sequencer => {
                    let selected = state.selected.main();
                    sequencer(ui, &mut active, selected, &named, &mut state.status);
                }
            }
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
    locked: Query<(), With<Locked>>,
    // Where the mouse went down to drag a box.
    mut box_start: Local<Option<egui::Pos2>>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else {
        return; // window closed / not ready
    };
    let editing = *mode.get() == EngineMode::Editing;
    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(theme::BG_DARKEST))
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
                image_rect.left_top() + egui::vec2(10.0, 8.0),
                egui::Align2::LEFT_TOP,
                format!("{} × {}", target.size.x, target.size.y),
                egui::FontId::proportional(11.5),
                egui::Color32::from_white_alpha(110),
            );
            // Hover / click are read from raw pointer state rather than the
            // egui response: the gizmo places its own widget under the cursor,
            // which would otherwise steal hover and clicks from the viewport.
            let pointer = ui.input(|i| i.pointer.hover_pos());
            let over_viewport = pointer.is_some_and(|p| {
                rect.contains(p) && ui.ctx().layer_id_at(p) == Some(ui.layer_id())
            });
            state.viewport_hovered = over_viewport;
            let (pressed, down) =
                ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down()));

            if !editing {
                *box_start = None;
                return;
            }

            let on_target = |pos: egui::Pos2| {
                let uv = (pos - image_rect.min) / image_rect.size();
                Vec2::new(uv.x * target.size.x as f32, uv.y * target.size.y as f32)
            };
            // Something from the Content Browser.
            if egui::DragAndDrop::has_payload_of_type::<DraggedAsset>(ui.ctx()) {
                if let Some(pos) = ui.ctx().pointer_interact_pos().filter(|p| image_rect.contains(*p)) {
                    theme::drop_mark(ui, image_rect);
                    if let Some(asset) = egui::DragAndDrop::payload::<DraggedAsset>(ui.ctx()) {
                        let (path, pixel) = (asset.0.clone(), Some(on_target(pos)));
                        state.dragged_in = Some(Placing { path, pixel, animated: false });
                    }
                    if ui.input(|i| i.pointer.any_released()) {
                        if let Some(asset) = egui::DragAndDrop::take_payload::<DraggedAsset>(ui.ctx()) {
                            let (path, pixel) = (asset.0.clone(), Some(on_target(pos)));
                            state.placing = Some(Placing { path, pixel, animated: false });
                        }
                    }
                }
                return;
            }

            // Transform gizmo for the selection.
            let mut over_gizmo = false;
            if let Ok(camera) = cameras.single() {
                let objects = gizmo::movable(&state.selected, &locked, &parents);
                let ui = ui.new_child(egui::UiBuilder::new().max_rect(image_rect));
                over_gizmo = gizmo::viewport_gizmo(
                    &ui,
                    &mut gizmo,
                    &gizmo_settings,
                    image_rect,
                    camera,
                    &objects,
                    &mut transforms,
                    &globals,
                    &parents,
                );
            }

            // Click to select, or drag a box (queued, resolved by
            // `process_viewport_pick` and `process_viewport_box`).
            if pressed {
                let start = pointer.filter(|p| over_viewport && !over_gizmo && image_rect.contains(*p));
                *box_start = start;
            }
            let (Some(start), Some(now)) = (*box_start, ui.ctx().pointer_latest_pos()) else { return };
            let now = now.clamp(image_rect.min, image_rect.max);
            let is_box = start.distance(now) > 6.0;
            if down {
                if is_box {
                    let area = egui::Rect::from_two_pos(start, now);
                    let stroke = egui::Stroke::new(1.0_f32, theme::ACCENT);
                    ui.painter().rect_filled(area, 0.0, theme::ACCENT.gamma_multiply(0.12));
                    ui.painter().rect_stroke(area, 0.0, stroke, egui::StrokeKind::Inside);
                }
                return;
            }
            *box_start = None;
            if is_box {
                state.pending_box = Some(Rect::from_corners(on_target(start), on_target(now)));
            } else {
                state.pending_pick = Some(on_target(start));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn others_only_take_over_what_was_edited() {
        let lamp = |intensity, range| Ps2PointLight { intensity, range, ..default() };
        let (before, after) = (lamp(1.0, 5.0), lamp(2.0, 5.0));
        let mut other = Ps2PointLight { angle: Some(30.0), ..lamp(7.0, 9.0) };
        copy_light_changes(&mut other, &before, &after);
        assert_eq!((other.intensity, other.range, other.angle), (2.0, 9.0, Some(30.0)));

        let at = Transform::from_xyz;
        let mut edited = at(1.0, 3.0, 0.0);
        edited.scale.y = 2.0;
        let moved = move_along(at(5.0, 1.0, 0.0).with_scale(Vec3::splat(4.0)), at(1.0, 0.0, 0.0), edited);
        assert_eq!(moved.translation, Vec3::new(5.0, 4.0, 0.0));
        assert_eq!(moved.scale, Vec3::new(4.0, 2.0, 4.0));
    }

    #[test]
    fn classes_of_others() {
        let door = |fields: &[(&str, &str)]| {
            let mut door = ActorData::new("Door");
            fields.iter().for_each(|(name, value)| door.set(name, value).unwrap());
            door
        };
        let (before, after) = (door(&[("speed", "1")]), door(&[("speed", "2")]));
        let edit = |old: Option<&ActorData>| actor_changes(old, Some(&before), Some(&after));
        // The other door stays locked, and a switch stays a switch.
        let expected = door(&[("locked", "true"), ("speed", "2")]);
        assert_eq!(edit(Some(&door(&[("locked", "true")]))), Some(expected));
        let switch = ActorData::new("Switch");
        assert_eq!(edit(Some(&switch)), Some(switch.clone()));
        assert_eq!(edit(None), None);
        // Choosing or removing a class does it to all.
        assert_eq!(actor_changes(None, None, Some(&after)), Some(after.clone()));
        assert_eq!(actor_changes(Some(&switch), Some(&before), None), None);
    }
}
