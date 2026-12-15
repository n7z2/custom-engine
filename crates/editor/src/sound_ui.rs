//! Everything about sound in the editor: choosing one from the assets,
//! listening to it, the settings of a placed sound, the volume sliders and the
//! shapes in the viewport.

use bevy::prelude::*;
use bevy_egui::egui;
use ps2_engine::{
    prelude::*,
    sound::{self, Voice},
};

use crate::{details::field, gizmo::LightShapes, theme::icons, ui::EditorState};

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
    let normal = SoundSource::default();
    egui::Grid::new("sound_grid").num_columns(2).show(ui, |ui| {
        field(ui, "Sound", "", &mut source.sound, &normal.sound, |ui, v| {
            sound_picker(ui, "placed", v, sounds, commands);
        });
        percent_field(ui, "Volume", "", &mut source.volume, normal.volume, 2.0);
        field(ui, "Pitch", "And speed", &mut source.pitch, &normal.pitch, |ui, v| {
            ui.add(egui::Slider::new(v, 0.25..=3.0));
        });
        let hint = "Random difference each time it plays";
        percent_field(ui, "Vary volume", hint, &mut source.vary_volume, normal.vary_volume, 1.0);
        percent_field(ui, "Vary pitch", hint, &mut source.vary_pitch, normal.vary_pitch, 0.5);
        let hint = "Off: wait for the event \"play\", for example from a trigger zone in game code";
        field(ui, "Starts with the game", hint, &mut source.auto_play, &normal.auto_play, |ui, v| drop(ui.checkbox(v, "")));
        field(ui, "Loop", "", &mut source.looping, &normal.looping, |ui, v| drop(ui.checkbox(v, "")));
        if source.looping {
            let hint = "Random silence between repeats: creaks, thunder";
            field(ui, "Pause", hint, &mut source.pause, &normal.pause, |ui, [min, max]| {
                let field = |v| egui::DragValue::new(v).speed(0.1).range(0.0..=600.0).suffix(" s");
                ui.add(field(min));
                ui.label("to");
                ui.add(field(max));
            });
            source.pause[1] = source.pause[1].max(source.pause[0]);
        }
        field(ui, "Fade", "In and out", &mut source.fade, &normal.fade, |ui, v| {
            ui.add(egui::DragValue::new(v).speed(0.05).range(0.0..=60.0).suffix(" s"));
        });
        field(ui, "Group", "Has its own volume in the Sound menu", &mut source.bus, &normal.bus, |ui, bus| {
            egui::ComboBox::from_id_salt("sound_bus").selected_text(format!("{bus:?}")).show_ui(ui, |ui| {
                for each in SoundBus::ALL {
                    ui.selectable_value(bus, each, format!("{each:?}"));
                }
            });
        });
        let mut everywhere = source.attenuation.is_none();
        let hint = "Equally loud in the whole level: music, wind";
        field(ui, "Everywhere", hint, &mut everywhere, &normal.attenuation.is_none(), |ui, v| drop(ui.checkbox(v, "")));
        if everywhere != source.attenuation.is_none() {
            source.attenuation = (!everywhere).then(Attenuation::default);
        }
    });
    let Some(attenuation) = &mut source.attenuation else {
        return;
    };
    ui.separator();
    let normal = Attenuation::default();
    egui::Grid::new("attenuation_grid").num_columns(2).show(ui, |ui| {
        let metres = |ui: &mut egui::Ui, v: &mut f32| drop(ui.add(egui::DragValue::new(v).speed(0.05).range(0.0..=1000.0).suffix(" m")));
        // By name, so a pasted name changes it.
        let shape_name = |shape: &SoundShape| if matches!(shape, SoundShape::Box { .. }) { "Box" } else { "Sphere" };
        let mut kind = shape_name(&attenuation.shape).to_owned();
        field(ui, "Shape", "Full volume inside it", &mut kind, &shape_name(&normal.shape).to_owned(), |ui, kind| {
            ui.horizontal(|ui| {
                for name in ["Sphere", "Box"] {
                    if ui.selectable_label(*kind == name, name).clicked() {
                        *kind = name.to_owned();
                    }
                }
            });
        });
        if kind != shape_name(&attenuation.shape) {
            match kind.as_str() {
                "Sphere" => attenuation.shape = SoundShape::Sphere { radius: 1.0 },
                "Box" => attenuation.shape = SoundShape::Box { size: [4.0, 2.7, 4.0] },
                _ => crate::property_menu::cannot_paste(ui.ctx(), "Shape", &kind),
            }
        }
        match &mut attenuation.shape {
            SoundShape::Sphere { radius } => field(ui, "Radius", "", radius, &1.0, metres),
            SoundShape::Box { size } => field(ui, "Size", "", size, &[4.0, 2.7, 4.0], |ui, size| {
                for side in size {
                    metres(ui, side);
                }
            }),
        }
        field(ui, "Falloff", "From the edge of the shape to silence", &mut attenuation.falloff, &normal.falloff, metres);
        field(ui, "Curve", "Steep: only clear up close", &mut attenuation.curve, &normal.curve, |ui, chosen| {
            egui::ComboBox::from_id_salt("sound_curve").selected_text(format!("{chosen:?}")).show_ui(ui, |ui| {
                for curve in [FalloffCurve::Linear, FalloffCurve::Natural, FalloffCurve::Steep] {
                    ui.selectable_value(chosen, curve, format!("{curve:?}"));
                }
            });
        });
        let hint = "Walls and closed doors, while playing";
        percent_field(ui, "Through walls", hint, &mut attenuation.through_walls, normal.through_walls, 1.0);
    });
}

/// A row of a part shown, copied and pasted in per cent (1 is `100%`), up to `max`.
fn percent_field(ui: &mut egui::Ui, label: &str, hint: &str, value: &mut f32, default: f32, max: f32) {
    let mut shown = *value * 100.0;
    let old = shown;
    field(ui, label, hint, &mut shown, &(default * 100.0), |ui, v| {
        ui.add(egui::Slider::new(v, 0.0..=max * 100.0).fixed_decimals(0).suffix("%"));
    });
    if shown != old {
        *value = shown.clamp(0.0, max * 100.0) / 100.0;
    }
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
