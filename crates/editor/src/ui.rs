//! Editor panels (egui). Each panel is its own system, chained so the
//! central viewport is laid out last.

use std::path::PathBuf;

use bevy::{ecs::system::InMut, prelude::*, window::WindowCloseRequested};
use bevy_egui::{egui, EguiContexts};
use ps2_engine::prelude::*;
use transform_gizmo_egui::Gizmo;

use crate::{
    add::add_menu,
    camera::{EditorCamera, EditorCameraPose},
    content::{content_browser, Content, DraggedAsset, Placing},
    gizmo::{self, GizmoSettings},
    history::{EditorHistory, HistoryRequest},
    layout::{window_menu, EditorLayout, EditorTab},
    outliner::Outliner,
    selection::Selection,
    sound_ui::volume_menu,
    theme::{self, icons},
    thumbs::Thumbnails,
    viewport::ViewportSettings,
};

/// Entities hidden from the outliner (editor cameras etc.).
#[derive(Component, Default, Clone, Copy)]
pub struct EditorHidden;

#[derive(Resource)]
pub struct ViewportTexture(pub egui::TextureId);

#[derive(Resource, Default)]
pub struct EditorState {
    /// Draw only what the game draws, without the shapes of lights (G).
    pub game_view: bool,
    /// Save a picture of the view next frame (F12, or the viewport's Options).
    pub take_screenshot: bool,
    pub selected: Selection,
    pub viewport_hovered: bool,
    /// The size in screen pixels of where the game's picture is drawn: the whole
    /// viewport, or the game's shape inside it (Preview Game Resolution).
    pub viewport_pixels: UVec2,
    /// The game window's shape to show the picture in, with bars around it
    /// (Options > Preview Game Resolution); `None` fills the viewport.
    pub picture_shape: Option<UVec2>,
    /// A tab to show next frame (Window menu's way: opened where it was, or
    /// brought to the front).
    pub open_tab: Option<EditorTab>,
    pub content: Content,
    pub status: String,
    pub outliner: Outliner,
    pub details_search: String,
    /// An asset to put in the level next frame.
    pub placing: Option<Placing>,
    /// An asset held over the viewport, shown where it would go.
    pub dragged_in: Option<Placing>,
    /// Put the selection on what's below it next frame (End).
    pub drop_to_floor: bool,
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
    editor_dir().join("last_level")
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

pub fn level_files() -> Vec<PathBuf> {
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
    asset_root()
}

/// The editor's own files for this project (last level, autosave), next to its `assets/`.
pub fn editor_dir() -> PathBuf {
    asset_root().join("../.editor")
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
    current: Res<CurrentLevel>,
    mut levels: EventWriter<LevelCommand>,
    mut commands: Commands,
    pose: Res<EditorCameraPose>,
    mut history: ResMut<EditorHistory>,
    mut volumes: ResMut<SoundVolumes>,
    classes: Res<ActorRegistry>,
    (mut layout, mut forced_window_menu): (ResMut<EditorLayout>, Local<Option<bool>>),
) {
    let Some(ctx) = contexts.try_ctx_mut() else {
        return; // window closed / not ready
    };
    let playing = *mode.get() == EngineMode::Playing;
    // `--window-menu`: the Window menu shown open until a click, for screenshots.
    let forced_window_menu =
        forced_window_menu.get_or_insert_with(|| std::env::args().any(|a| a == "--window-menu"));
    let mut window_button = None;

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
            let window = ui.menu_button("Window", |ui| window_menu(ui, &mut layout));
            window_button = Some(window.response.rect);
            ui.menu_button("Add", |ui| add_menu(ui, &pose, &classes, &mut commands));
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
                    "Viewport: hold RMB + WASD / Q E to fly, wheel while flying = speed, Shift = fast\n\
                     Wheel: forward and back (top, front… views: zoom)   RMB drag in top, front… views: pan\n\
                     Click: select (Alt+click: exact mesh)   W/E/R: move/rotate/scale   Ctrl+`: world/local\n\
                     Alt+2 wireframe, Alt+3 unlit, Alt+4 lit, Alt+5 lit wireframe, Alt+6 lighting only, Alt+7 light complexity\n\
                     Alt+G perspective, Alt+J top, Alt+H front, Alt+K left (Shift: bottom, back, right)\n\
                     Ctrl or Shift+click: several   Drag over the view: everything in the box   Ctrl+A: all\n\
                     H: hide   Ctrl+H: show all hidden   F: focus selected   End: drop to the floor\n\
                     G: Game View (hides the grid and the shapes of lights and sounds)   F12: screenshot\n\
                     F2: rename   Ctrl+D: duplicate   Delete: delete   Ctrl+Space: Content Browser on / off\n\
                     Ctrl+Z: undo   Ctrl+Y / Ctrl+Shift+Z: redo   Ctrl+S: save\n\
                     Play: WASD, Shift run, Space jump, E use, F flashlight, mouse look, V first/third person, Esc stop",
                );
            });
        });
    });

    if let (true, Some(button)) = (*forced_window_menu, window_button) {
        let at = button.left_bottom() + egui::vec2(0.0, 2.0);
        let shown = crate::viewport::forced_menu(ctx, "forced_window_menu", at, |ui| window_menu(ui, &mut layout));
        if ctx.input(|i| i.pointer.any_pressed()) && !shown.response.hovered() {
            *forced_window_menu = false;
        }
    }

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
                let add = format!("{}  Add", icons::PLUS);
                ui.add_enabled_ui(!playing, |ui| {
                    ui.menu_button(add, |ui| add_menu(ui, &pose, &classes, &mut commands))
                        .response
                        .on_hover_text("Put something in the level");
                });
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
                // Unreal's Content Drawer button.
                let open = layout.is_drawer_open();
                let drawer = egui::RichText::new(format!("{}  Content Drawer", icons::FOLDERS)).size(12.0);
                let button = theme::toggle(ui, open, drawer, "Open the Content Drawer (Ctrl+Space)");
                layout.set_drawer_button(button.rect);
                if button.clicked() {
                    layout.content_drawer();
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
// Content Browser and Sequencer tabs
// ---------------------------------------------------------------------------

pub fn ui_content_browser(
    InMut(ui): InMut<egui::Ui>,
    mut state: ResMut<EditorState>,
    mut commands: Commands,
    mut thumbs: ResMut<Thumbnails>,
    images: Res<Assets<Image>>,
    mut active: ResMut<ActiveSequence>,
    mode: Res<State<EngineMode>>,
) {
    let editing = *mode.get() == EngineMode::Editing;
    content_browser(ui, &mut state, &mut commands, &mut active, (&mut thumbs, &images), editing);
}

pub fn ui_sequencer(
    InMut(ui): InMut<egui::Ui>,
    mut state: ResMut<EditorState>,
    mut active: ResMut<ActiveSequence>,
    named: Query<(&Name, &Transform)>,
) {
    let selected = state.selected.main();
    sequencer(ui, &mut active, selected, &named, &mut state.status);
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

/// Where an asset dragged from the Content Browser would land in the viewport
/// drawn by `ui` in `image_rect`: the pointer, if it's over the picture and the
/// viewport itself is what's there (not the Content Drawer, a floating tab or a
/// menu over it, which take their own drops).
fn drop_point(ui: &egui::Ui, image_rect: egui::Rect) -> Option<egui::Pos2> {
    let pos = ui.ctx().pointer_interact_pos()?;
    (image_rect.contains(pos) && ui.ctx().layer_id_at(pos) == Some(ui.layer_id())).then_some(pos)
}

/// The asset let go over the viewport this frame, and where: taken, so
/// nothing else gets it.
fn take_drop(ui: &egui::Ui, image_rect: egui::Rect) -> Option<(String, egui::Pos2)> {
    let pos = drop_point(ui, image_rect)?;
    if !ui.input(|i| i.pointer.any_released()) {
        return None;
    }
    egui::DragAndDrop::take_payload::<DraggedAsset>(ui.ctx()).map(|asset| (asset.0.clone(), pos))
}

#[allow(clippy::too_many_arguments)]
pub fn ui_viewport(
    InMut(ui): InMut<egui::Ui>,
    mut state: ResMut<EditorState>,
    texture: Res<ViewportTexture>,
    target: Res<Ps2RenderTarget>,
    mode: Res<State<EngineMode>>,
    gizmo_settings: Res<GizmoSettings>,
    viewport: Res<ViewportSettings>,
    mut gizmo: Local<Gizmo>,
    cameras: Query<(&Camera, &GlobalTransform), With<EditorCamera>>,
    mut transforms: Query<&mut Transform>,
    globals: Query<&GlobalTransform>,
    parents: Query<&ChildOf>,
    locked: Query<(), With<Locked>>,
    // Where the mouse went down to drag a box.
    mut box_start: Local<Option<egui::Pos2>>,
    mut picture_cursor: ResMut<ps2_engine::widget::PictureCursor>,
) {
    let editing = *mode.get() == EngineMode::Editing;
    egui::CentralPanel::default()
        .frame(egui::Frame::default().fill(theme::BG_DARKEST))
        .show_inside(ui, |ui| {
            let (rect, _response) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
            // The picture fills the viewport, drawn at its size in real pixels
            // (as Unreal's), so it's sharp; `viewport::fit_picture` sizes it.
            // Previewing the game, it has the game window's shape, bars around.
            let ppp = ui.ctx().pixels_per_point();
            let pixels = (rect.size() * ppp).round();
            let (offset, size) = match state.picture_shape {
                Some(shape) => crate::viewport::letterbox(Vec2::new(pixels.x, pixels.y), shape),
                None => (Vec2::ZERO, Vec2::new(pixels.x, pixels.y)),
            };
            let image_rect = egui::Rect::from_min_size(
                rect.min + egui::vec2(offset.x, offset.y) / ppp,
                egui::vec2(size.x, size.y) / ppp,
            );
            let wanted = size.as_uvec2();
            if state.viewport_pixels != wanted {
                state.viewport_pixels = wanted;
            }
            if image_rect != rect {
                // Black, as Unreal's aspect ratio bars.
                ui.painter().rect_filled(rect, 0.0, egui::Color32::BLACK);
            }
            ui.painter().image(
                texture.0,
                image_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
            if viewport.show_fps {
                let fps = ui.input(|i| 1.0 / i.stable_dt.max(1e-4));
                ui.painter().text(
                    image_rect.right_top() + egui::vec2(-10.0, 8.0),
                    egui::Align2::RIGHT_TOP,
                    format!("{fps:.0} FPS  {:.1} ms", 1000.0 / fps),
                    egui::FontId::monospace(12.0),
                    egui::Color32::from_rgb(120, 230, 120),
                );
            }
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

            let on_target = |pos: egui::Pos2| {
                let uv = (pos - image_rect.min) / image_rect.size();
                Vec2::new(uv.x * target.size.x as f32, uv.y * target.size.y as f32)
            };
            // While playing, the screen's widgets answer the mouse, in the
            // screen's own pixels (not the 3D picture's, at its render scale).
            let screen = target.screen_size().as_vec2();
            let on_screen = |pos: egui::Pos2| {
                let uv = (pos - image_rect.min) / image_rect.size();
                Vec2::new(uv.x, uv.y) * screen
            };
            let on_picture = pointer.filter(|p| over_viewport && image_rect.contains(*p)).map(on_screen);
            picture_cursor.set_if_neq(ps2_engine::widget::PictureCursor::At(on_picture.filter(|_| !editing)));

            if !editing {
                *box_start = None;
                return;
            }
            // Something from the Content Browser.
            if egui::DragAndDrop::has_payload_of_type::<DraggedAsset>(ui.ctx()) {
                if let Some(pos) = drop_point(ui, image_rect) {
                    theme::drop_mark(ui, image_rect);
                    if let Some(asset) = egui::DragAndDrop::payload::<DraggedAsset>(ui.ctx()) {
                        let (path, pixel) = (asset.0.clone(), Some(on_target(pos)));
                        state.dragged_in = Some(Placing { path, pixel, animated: false });
                    }
                }
                if let Some((path, pos)) = take_drop(ui, image_rect) {
                    let pixel = Some(on_target(pos));
                    state.placing = Some(Placing { path, pixel, animated: false });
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
                    &viewport.snapping,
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

    /// A viewport filling the window, the Content Drawer over its bottom half
    /// with a folder tile that takes dropped assets; an asset dragged from it
    /// and let go over the drawer, then over the viewport.
    #[test]
    fn an_asset_dropped_on_the_drawer_goes_to_its_folder_not_into_the_level() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let drawer = egui::Rect::from_min_max(egui::pos2(0.0, 300.0), egui::pos2(800.0, 600.0));
        let mut time = 0.0;
        // What the viewport placed, and what the folder tile got.
        let mut frame = |events: Vec<egui::Event>, drag: bool| {
            time += 0.02;
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(time), events, ..Default::default() };
            let (mut placed, mut moved) = (None, None);
            let _ = ctx.run(input, |ctx| {
                if drag {
                    egui::DragAndDrop::set_payload(ctx, DraggedAsset("Meshes/sofa.glb".into()));
                }
                egui::CentralPanel::default().show(ctx, |ui| placed = take_drop(ui, ui.max_rect()));
                egui::Area::new("drawer".into())
                    .order(egui::Order::Middle)
                    .fixed_pos(drawer.min)
                    .show(ctx, |ui| {
                        ui.set_min_size(drawer.size());
                        let tile = ui.allocate_rect(drawer, egui::Sense::hover());
                        moved = tile.dnd_release_payload::<DraggedAsset>().map(|a| a.0.clone());
                    });
            });
            (placed, moved)
        };
        let at = |x: f32, y: f32| egui::pos2(x, y);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let over_drawer = at(400.0, 450.0);
        frame(vec![], false);
        frame(vec![egui::Event::PointerMoved(over_drawer), button(over_drawer, true)], true);
        frame(vec![egui::Event::PointerMoved(over_drawer + egui::vec2(5.0, 0.0))], false);
        let (placed, moved) = frame(vec![button(over_drawer, false)], false);
        assert_eq!(placed, None, "nothing placed in the level");
        assert_eq!(moved.as_deref(), Some("Meshes/sofa.glb"), "the folder got it");

        // Over the viewport, it's placed.
        let over_viewport = at(400.0, 150.0);
        frame(vec![egui::Event::PointerMoved(over_viewport), button(over_viewport, true)], true);
        frame(vec![egui::Event::PointerMoved(over_viewport + egui::vec2(5.0, 0.0))], false);
        let (placed, moved) = frame(vec![button(over_viewport, false)], false);
        assert_eq!(placed.map(|(path, _)| path).as_deref(), Some("Meshes/sofa.glb"));
        assert_eq!(moved, None);
    }
}
