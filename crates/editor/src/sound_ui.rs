//! Everything about sound in the editor: choosing one from the assets,
//! listening to it, the settings of a placed sound, the volume sliders and the
//! shapes in the viewport.

use bevy::prelude::*;
use bevy_egui::egui;
use ps2_engine::{
    prelude::*,
    sound::{self, Voice},
};

use crate::{gizmo::LightShapes, theme::icons, ui::EditorState};

/// Plays a sound in the editor, instead of the one playing now.
pub fn listen(commands: &mut Commands, sound: SoundSource, place: SoundPlace) {
    commands.queue(move |world: &mut World| {
        hush(world);
        // Files may have been added to a folder.
        world.insert_resource(sound::SoundPicker::default());
        sound::play(world, sound, place);
    });
}

fn hush(world: &mut World) {
    let mut voices = world.query::<&mut Voice>();
    voices.iter_mut(world).for_each(|mut voice| voice.stop(0.05));
}

pub fn listen_to_file(commands: &mut Commands, path: &str) {
    let sound = SoundSource { sound: path.to_owned(), ..default() };
    listen(commands, sound, SoundPlace::Everywhere);
}

/// Chooses a sound file or folder out of `sounds`, with a button to hear it.
/// Returns true if it changed.
pub fn sound_picker(
    ui: &mut egui::Ui,
    id: &str,
    sound: &mut String,
    sounds: &[String],
    commands: &mut Commands,
) -> bool {
    let before = sound.clone();
    ui.horizontal(|ui| {
        let show = |path: &str| {
            let short = path.strip_prefix("Sounds/").unwrap_or(path).to_owned();
            if sound::is_sound_file(path) { short } else { format!("{}  {short}", icons::FOLDER) }
        };
        let text = if sound.is_empty() { "None".to_owned() } else { show(sound) };
        let missing = !sound.is_empty() && !sounds.contains(sound);
        let text = egui::RichText::new(text);
        let text = if missing { text.color(egui::Color32::from_rgb(230, 120, 90)) } else { text };
        egui::ComboBox::from_id_salt(("sound", id))
            .selected_text(text)
            .width(150.0)
            .height(320.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(sound, String::new(), "None");
                for path in sounds {
                    let entry = ui.selectable_value(sound, path.clone(), show(path));
                    if !sound::is_sound_file(path) {
                        entry.on_hover_text("A random sound from this folder each time");
                    }
                }
            })
            .response
            .on_hover_text("Files and folders in assets/. Add your own, then Refresh in the Content Browser");
        if ui.add_enabled(!sound.is_empty(), egui::Button::new("▶")).on_hover_text("Listen").clicked() {
            listen_to_file(commands, sound);
        }
    });
    *sound != before
}

fn percent(value: &mut f32, max: f32) -> egui::Slider<'_> {
    egui::Slider::from_get_set(0.0..=f64::from(max * 100.0), |new| {
        if let Some(new) = new {
            *value = (new / 100.0) as f32;
        }
        f64::from(*value * 100.0)
    })
    .fixed_decimals(0)
    .suffix("%")
}

/// The settings of a placed sound.
pub fn sound_settings(
    ui: &mut egui::Ui,
    source: &mut SoundSource,
    sounds: &[String],
    entity: Entity,
    commands: &mut Commands,
) {
    ui.horizontal(|ui| {
        if ui.button("▶ Listen here").on_hover_text("From where the camera is").clicked() {
            listen(commands, source.clone(), SoundPlace::On(entity));
        }
        if ui.button("⏹ Stop").clicked() {
            commands.queue(hush);
        }
    });
    egui::Grid::new("sound_grid").num_columns(2).show(ui, |ui| {
        ui.label("Sound");
        sound_picker(ui, "placed", &mut source.sound, sounds, commands);
        ui.end_row();
        ui.label("Volume");
        ui.add(percent(&mut source.volume, 2.0));
        ui.end_row();
        ui.label("Pitch").on_hover_text("And speed");
        ui.add(egui::Slider::new(&mut source.pitch, 0.25..=3.0));
        ui.end_row();
        ui.label("Vary volume").on_hover_text("Random difference each time it plays");
        ui.add(percent(&mut source.vary_volume, 1.0));
        ui.end_row();
        ui.label("Vary pitch").on_hover_text("Random difference each time it plays");
        ui.add(percent(&mut source.vary_pitch, 0.5));
        ui.end_row();
        ui.label("Starts with the game");
        ui.checkbox(&mut source.auto_play, "")
            .on_hover_text("Off: wait for the event \"play\", for example from a trigger zone in game code");
        ui.end_row();
        ui.label("Loop");
        ui.checkbox(&mut source.looping, "");
        ui.end_row();
        if source.looping {
            ui.label("Pause").on_hover_text("Random silence between repeats: creaks, thunder");
            ui.horizontal(|ui| {
                let [min, max] = &mut source.pause;
                let field = |v| egui::DragValue::new(v).speed(0.1).range(0.0..=600.0).suffix(" s");
                ui.add(field(min));
                ui.label("to");
                ui.add(field(max));
                *max = max.max(*min);
            });
            ui.end_row();
        }
        ui.label("Fade").on_hover_text("In and out");
        ui.add(egui::DragValue::new(&mut source.fade).speed(0.05).range(0.0..=60.0).suffix(" s"));
        ui.end_row();
        ui.label("Group").on_hover_text("Has its own volume in the Sound menu");
        egui::ComboBox::from_id_salt("sound_bus")
            .selected_text(format!("{:?}", source.bus))
            .show_ui(ui, |ui| {
                for bus in SoundBus::ALL {
                    ui.selectable_value(&mut source.bus, bus, format!("{bus:?}"));
                }
            });
        ui.end_row();
    });

    ui.separator();
    let mut everywhere = source.attenuation.is_none();
    if ui
        .checkbox(&mut everywhere, "Everywhere")
        .on_hover_text("Equally loud in the whole level: music, wind")
        .changed()
    {
        source.attenuation = (!everywhere).then(Attenuation::default);
    }
    let Some(attenuation) = &mut source.attenuation else {
        return;
    };
    egui::Grid::new("attenuation_grid").num_columns(2).show(ui, |ui| {
        let metres = |v| egui::DragValue::new(v).speed(0.05).range(0.0..=1000.0).suffix(" m");
        ui.label("Shape").on_hover_text("Full volume inside it");
        ui.horizontal(|ui| {
            let is_box = matches!(attenuation.shape, SoundShape::Box { .. });
            if ui.selectable_label(!is_box, "Sphere").clicked() && is_box {
                attenuation.shape = SoundShape::Sphere { radius: 1.0 };
            }
            if ui.selectable_label(is_box, "Box").clicked() && !is_box {
                attenuation.shape = SoundShape::Box { size: [4.0, 2.7, 4.0] };
            }
        });
        ui.end_row();
        match &mut attenuation.shape {
            SoundShape::Sphere { radius } => {
                ui.label("Radius");
                ui.add(metres(radius));
            }
            SoundShape::Box { size } => {
                ui.label("Size");
                ui.horizontal(|ui| {
                    for side in size {
                        ui.add(metres(side));
                    }
                });
            }
        }
        ui.end_row();
        ui.label("Falloff").on_hover_text("From the edge of the shape to silence");
        ui.add(metres(&mut attenuation.falloff));
        ui.end_row();
        ui.label("Curve").on_hover_text("Steep: only clear up close");
        egui::ComboBox::from_id_salt("sound_curve")
            .selected_text(format!("{:?}", attenuation.curve))
            .show_ui(ui, |ui| {
                for curve in [FalloffCurve::Linear, FalloffCurve::Natural, FalloffCurve::Steep] {
                    ui.selectable_value(&mut attenuation.curve, curve, format!("{curve:?}"));
                }
            });
        ui.end_row();
        ui.label("Through walls").on_hover_text("Walls and closed doors, while playing");
        ui.add(percent(&mut attenuation.through_walls, 1.0));
        ui.end_row();
    });
}

/// The Sound menu: volumes while working. Not saved with the level.
pub fn volume_menu(ui: &mut egui::Ui, volumes: &mut SoundVolumes, commands: &mut Commands) {
    egui::Grid::new("volumes").num_columns(2).show(ui, |ui| {
        ui.label("Everything");
        ui.add(egui::Slider::new(&mut volumes.master, 0.0..=1.0));
        ui.end_row();
        for (bus, volume) in SoundBus::ALL.iter().zip(&mut volumes.buses) {
            ui.label(format!("{bus:?}"));
            ui.add(egui::Slider::new(volume, 0.0..=1.0));
            ui.end_row();
        }
    });
    if ui.button("⏹ Stop all sounds").clicked() {
        commands.queue(hush);
    }
}

/// A small cross where each sound is; the selected one shows how far it carries.
pub fn draw_sounds(
    state: Res<EditorState>,
    settings: Res<crate::viewport::ViewportSettings>,
    mut gizmos: Gizmos<LightShapes>,
    sounds: Query<(Entity, &SoundSource, &GlobalTransform), Without<HiddenInEditor>>,
) {
    if state.game_view || !settings.show.sounds {
        return;
    }
    for (entity, source, global) in &sounds {
        let place = global.to_isometry();
        let alpha = if state.selected.contains(entity) { 1.0 } else { 0.6 };
        let selected = state.selected.main() == Some(entity);
        let color = Color::srgba(0.3, 0.9, 1.0, alpha);
        gizmos.cross(place, 0.12, color);
        gizmos.sphere(place, 0.05, color);
        let (true, Some(attenuation)) = (selected, source.attenuation) else {
            continue;
        };
        let far = color.with_alpha(0.25);
        match attenuation.shape {
            SoundShape::Sphere { radius } => {
                gizmos.sphere(place, radius, color);
                gizmos.sphere(place, radius + attenuation.falloff, far);
            }
            SoundShape::Box { size } => {
                let cuboid = |size: Vec3| {
                    Transform::from_isometry(place).with_scale(size)
                };
                let size = Vec3::from(size);
                gizmos.cuboid(cuboid(size), color);
                gizmos.cuboid(cuboid(size + attenuation.falloff * 2.0), far);
            }
        }
    }
}
