//! Project Settings > Sound: the game's sound groups (`project.ron`'s `sound`,
//! the engine's [`ProjectSound`]), each with its own volume, reverb, whether
//! it's outdoors and whether it plays while the game is paused, and the group of
//! a sound that names none. A sound's
//! Group in Properties chooses one ([`group_list`]); Tools > Sound Volumes has a
//! slider for each while working. As Unreal 5.8's Sound Classes (Volume,
//! Reverb, Apply Ambient Volumes, Is UI Sound) and Project Settings > Audio's Default Sound
//! Class, listed here rather than as assets.
//!
//! Each change goes to the window's copy of the settings, which saves it
//! (`project_settings`).

use bevy_egui::egui;
use nos_engine::project::{clamp_group_volume, ProjectSound, ProjectSoundGroup};

use crate::{
    asset_picker::{dropdown_button, dropdown_menu, open_if_asked, MISSING},
    number_field::slider,
    project_input::unique_name,
    project_settings::{is_asked_row, rows, setting, text_box},
    theme::{self, icons},
};

/// Width of the group dropdowns.
const LIST_WIDTH: f32 = 170.0;

/// Whether `name` can be a group's name: not empty, and no other group (but
/// the `own`th) is called that. Names match as sounds find their group:
/// spaces around them left out, capitals counting.
pub fn name_is_free(sound: &ProjectSound, name: &str, own: Option<usize>) -> bool {
    let name = name.trim();
    let taken = sound.groups.iter().enumerate().any(|(i, g)| Some(i) != own && g.name.trim() == name);
    !name.is_empty() && !taken
}

/// Why a group's Name box kept its old name when `refused` was typed.
pub fn refused_name_hint(refused: &str) -> String {
    match refused {
        "" => "A group needs a name: kept the old one.".to_owned(),
        taken => format!("Another group is called \"{taken}\": kept the old name."),
    }
}

fn refused_id(group: usize) -> egui::Id {
    egui::Id::new(("sound group refused name", group))
}

/// Adds a group at full volume with reverb, named NewGroup, or NewGroup2...;
/// the first one added is the default group too.
pub fn add_group(sound: &mut ProjectSound) {
    let taken: Vec<&str> = sound.groups.iter().map(|g| g.name.as_str()).collect();
    let name = unique_name("NewGroup", &taken);
    if sound.groups.is_empty() && sound.default_group.trim().is_empty() {
        sound.default_group = name.clone();
    }
    sound.groups.push(ProjectSoundGroup { name, ..Default::default() });
}

/// Renames the `index`th group to `name`; the default group follows it.
pub fn rename_group(sound: &mut ProjectSound, index: usize, name: &str) {
    let name = name.trim().to_owned();
    let old = sound.groups[index].name.trim().to_owned();
    if !old.is_empty() && sound.default_group.trim() == old {
        sound.default_group = name.clone();
    }
    sound.groups[index].name = name;
}

/// A volume row shown in per cent (1 is `100%`).
fn volume_row(ui: &mut egui::Ui, name: &str, hint: &str, volume: &mut f32) {
    let mut shown = *volume * 100.0;
    let old = shown;
    setting(ui, name, hint, &mut shown, &100.0, |ui, v| {
        ui.add(slider(ui, v, 0.0..=100.0, "%").fixed_decimals(0));
    });
    if shown != old {
        *volume = clamp_group_volume(shown / 100.0);
    }
}

/// The Sound page: the default group, then each group.
pub fn sound_page(ui: &mut egui::Ui, sound: &mut ProjectSound) {
    theme::section(ui, "Groups", |ui| {
        rows(ui, "project sound", |ui| {
            let names = sound.group_names();
            setting(
                ui,
                "Default Group",
                "The group of a sound whose Group is left on Default: sounds placed in a level, and those game \
                 code plays without choosing one.",
                &mut sound.default_group,
                &String::new(),
                |ui, chosen| {
                    let popup = egui::Id::new("project default sound group");
                    if is_asked_row(ui, "Default Group") {
                        ui.memory_mut(|m| m.open_popup(popup));
                    }
                    let missing = !chosen.trim().is_empty() && !names.iter().any(|n| n == chosen.trim());
                    let shown = if chosen.trim().is_empty() { "None" } else { chosen.trim() };
                    let colour = if missing { MISSING } else { theme::TEXT };
                    let button = dropdown_button(ui, popup, shown, colour, LIST_WIDTH);
                    if missing {
                        button.clone().on_hover_text(format!("No group called \"{shown}\" below: such sounds play as they are"));
                    }
                    dropdown_menu(ui, popup, &button, |ui| {
                        ui.set_min_width(LIST_WIDTH);
                        let hint = "Sounds without a group play as they are";
                        if ui.radio(chosen.trim().is_empty(), "None").on_hover_text(hint).clicked() {
                            chosen.clear();
                            ui.memory_mut(|m| m.close_popup());
                        }
                        for name in &names {
                            if ui.radio(chosen.trim() == name, name.as_str()).clicked() {
                                *chosen = name.clone();
                                ui.memory_mut(|m| m.close_popup());
                            }
                        }
                    });
                },
            );
        });
    });
    theme::section(ui, "Sound Groups", |ui| {
        ui.label(
            egui::RichText::new(
                "Each sound plays in a group, chosen by its Group in Properties: the group's volume, whether it \
                 echoes in a sound zone, whether it's outdoors, whether it plays in a pause. \
                 Tools > Sound Volumes turns them up and down while \
                 working.",
            )
            .small()
            .color(theme::TEXT_DIM),
        );
        ui.add_space(4.0);
        let add = egui::Button::new(format!("{}  Add Group", icons::PLUS));
        if ui.add(add).on_hover_text("A new sound group, chosen by its name in a sound's Group").clicked() {
            add_group(sound);
        }
        ui.add_space(4.0);
        let mut remove = None;
        for i in 0..sound.groups.len() {
            let name = sound.groups[i].name.clone();
            let shown = if name.trim().is_empty() { "(no name)" } else { name.as_str() };
            let is_default = !name.trim().is_empty() && sound.default_group.trim() == name.trim();
            let mut title = egui::text::LayoutJob::default();
            let bold = egui::TextFormat { font_id: theme::bold(12.5), color: theme::TEXT, ..Default::default() };
            title.append(&format!("{}  {shown}", icons::SPEAKER_HIGH), 0.0, bold);
            if is_default {
                let dim = egui::TextFormat { font_id: egui::FontId::proportional(11.0), color: theme::TEXT_DIM, ..Default::default() };
                title.append("default", 8.0, dim);
            }
            egui::CollapsingHeader::new(title).id_salt(("sound group", i)).default_open(true).icon(theme::tree_arrow).show(ui, |ui| {
                rows(ui, &format!("sound group name {i}"), |ui| {
                    ui.label("Name").on_hover_text(
                        "What a sound's Group calls it. Not one another group has; sounds that named the old \
                         name show it in the warning colour until they're given another.",
                    );
                    ui.horizontal(|ui| {
                        let mut typed = name.clone();
                        if text_box(ui, egui::Id::new(("sound group name", i)), &mut typed, "Name", 220.0) {
                            if name_is_free(sound, &typed, Some(i)) {
                                rename_group(sound, i, &typed);
                                ui.data_mut(|d| d.remove::<String>(refused_id(i)));
                            } else {
                                ui.data_mut(|d| d.insert_temp(refused_id(i), typed.trim().to_owned()));
                            }
                        }
                        if theme::icon_button(ui, icons::TRASH, "Remove this group (its sounds then play as they are)").clicked() {
                            remove = Some(i);
                        }
                    });
                    ui.end_row();
                    if let Some(refused) = ui.data(|d| d.get_temp::<String>(refused_id(i))) {
                        ui.label("");
                        ui.label(egui::RichText::new(refused_name_hint(&refused)).small().color(theme::WARNING));
                        ui.end_row();
                    }
                });
                group_rows(ui, i, &mut sound.groups[i]);
            });
        }
        if let Some(i) = remove {
            sound.groups.remove(i);
            // Names refused from it on belonged to other rows now.
            ui.data_mut(|d| {
                for after in i..=sound.groups.len() {
                    d.remove::<String>(refused_id(after));
                }
            });
        }
    });
}

/// A group's Volume, Reverb, Outdoors and Plays While Paused.
fn group_rows(ui: &mut egui::Ui, index: usize, group: &mut ProjectSoundGroup) {
    let default = ProjectSoundGroup::default();
    rows(ui, &format!("sound group rows {index}"), |ui| {
        volume_row(ui, "Volume", "How loud its sounds are, before Tools > Sound Volumes and the game's own options.", &mut group.volume);
        setting(ui, "Reverb", "Its sounds echo in a sound zone's room. Off for music and the interface.", &mut group.reverb, &default.reverb, |ui, on| {
            ui.checkbox(on, "");
        });
        let hint = "Its sounds that play everywhere (wind, rain) come from outside: quieter in a sound zone, by \
                    its Outside. Sounds placed in the level follow where they are anyway.";
        setting(ui, "Outdoors", hint, &mut group.outdoors, &default.outdoors, |ui, on| {
            ui.checkbox(on, "");
        });
        let hint = "Its sounds start and go on while the game has paused itself, for a menu's clicks and music; \
                    the other groups' wait until it goes on. Pause in the editor stops them all.";
        setting(ui, "Plays While Paused", hint, &mut group.plays_while_paused, &default.plays_while_paused, |ui, on| {
            ui.checkbox(on, "");
        });
    });
}

/// Properties > Sound > Group: a dropdown of the project's groups with
/// Default (the project's Default Group, saved as an empty name) first, the
/// chosen one's radio button on. A name there's no group of shows in the
/// warning colour (it plays at full volume). `--properties-picker "group"`
/// opens it.
pub fn group_list(ui: &mut egui::Ui, chosen: &mut String, sound: &ProjectSound) {
    let popup = ui.make_persistent_id("sound group");
    open_if_asked(ui, "group", popup);
    let names = sound.group_names();
    let default = match sound.default_group.trim() {
        "" => "Default".to_owned(),
        name => format!("Default ({name})"),
    };
    let name = chosen.trim().to_owned();
    let name = name.as_str();
    let (shown, colour, hint) = match name {
        "" => (default.as_str(), theme::TEXT, "The project's Default Group (Project Settings > Sound)".to_owned()),
        name if names.iter().any(|n| n == name) => (name, theme::TEXT, format!("Plays in the group \"{name}\"")),
        name => (name, MISSING, format!("No sound group called \"{name}\" in Project Settings > Sound: plays at full volume")),
    };
    let button = dropdown_button(ui, popup, shown, colour, LIST_WIDTH).on_hover_text(hint);
    dropdown_menu(ui, popup, &button, |ui| {
        ui.set_min_width(LIST_WIDTH);
        if ui.radio(name.is_empty(), default.as_str()).on_hover_text("The project's Default Group").clicked() {
            chosen.clear();
            ui.memory_mut(|m| m.close_popup());
        }
        for each in &names {
            if ui.radio(name == each, each.as_str()).clicked() {
                *chosen = each.clone();
                ui.memory_mut(|m| m.close_popup());
            }
        }
        if names.is_empty() {
            ui.label(egui::RichText::new("No groups yet: Edit > Project Settings > Sound").small().color(theme::TEXT_DIM));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(names: &[&str]) -> ProjectSound {
        let groups = names.iter().map(|n| ProjectSoundGroup { name: (*n).into(), ..Default::default() }).collect();
        ProjectSound { default_group: names.first().map(|n| n.to_string()).unwrap_or_default(), groups }
    }

    #[test]
    fn new_groups_get_a_free_name_and_the_first_is_the_default() {
        let mut project = ProjectSound::default();
        add_group(&mut project);
        add_group(&mut project);
        let names: Vec<&str> = project.groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["NewGroup", "NewGroup2"]);
        assert_eq!(project.default_group, "NewGroup");
        let group = &project.groups[1];
        assert!(group.volume == 1.0 && group.reverb && !group.outdoors && !group.plays_while_paused, "full volume, with reverb");
    }

    #[test]
    fn a_group_cant_take_a_name_that_is_taken_and_the_default_follows_a_rename() {
        let mut project = sound(&["Effects", "Music"]);
        assert!(name_is_free(&project, "Voice", Some(0)));
        assert!(name_is_free(&project, " Effects ", Some(0)), "its own");
        assert!(!name_is_free(&project, "Music", Some(0)), "another's");
        assert!(name_is_free(&project, "music", Some(0)), "capitals count, as sounds find groups");
        assert!(!name_is_free(&project, " ", Some(0)), "empty");
        assert_eq!(refused_name_hint("Music"), "Another group is called \"Music\": kept the old name.");
        assert_eq!(refused_name_hint(""), "A group needs a name: kept the old one.");

        rename_group(&mut project, 0, " Sounds ");
        assert_eq!((project.groups[0].name.as_str(), project.default_group.as_str()), ("Sounds", "Sounds"));
        rename_group(&mut project, 1, "Songs");
        assert_eq!(project.default_group, "Sounds", "only the default's own rename moves it");
    }

    /// The texts drawn by `add` once in a headless egui.
    fn texts(mut add: impl FnMut(&mut egui::Ui)) -> Vec<String> {
        let ctx = egui::Context::default();
        ctx.set_fonts(theme::fonts());
        let mut texts = Vec::new();
        for _ in 0..2 {
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| add(ui));
            });
            texts = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
        }
        texts
    }

    #[test]
    fn the_page_shows_the_default_and_each_group() {
        let mut project = sound(&["Effects", "Music"]);
        project.groups[1].reverb = false;
        let before = project.clone();
        let shown = texts(|ui| sound_page(ui, &mut project));
        for text in ["GROUPS", "Default Group", "SOUND GROUPS", "Add Group", "Effects", "Music", "default", "Name", "Volume", "Reverb", "Outdoors", "Plays While Paused"] {
            assert!(shown.iter().any(|t| t.contains(text)), "{text} in {shown:?}");
        }
        assert_eq!(project, before, "drawing changes nothing");
    }

    #[test]
    fn a_refused_name_says_why_under_its_box() {
        let mut project = sound(&["Effects", "Music"]);
        let ctx = egui::Context::default();
        ctx.set_fonts(theme::fonts());
        ctx.data_mut(|d| d.insert_temp(refused_id(1), "Effects".to_owned()));
        let mut shown = Vec::new();
        for _ in 0..2 {
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| sound_page(ui, &mut project));
            });
            shown = output
                .shapes
                .iter()
                .filter_map(|c| match &c.shape {
                    egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>();
        }
        assert!(shown.iter().any(|t| t == "Another group is called \"Effects\": kept the old name."), "{shown:?}");
        assert_eq!(project.groups[1].name, "Music");
    }

    #[test]
    fn group_shows_the_default_the_chosen_or_a_missing_one() {
        let project = sound(&["Effects", "Music"]);
        let mut chosen = String::new();
        assert!(texts(|ui| group_list(ui, &mut chosen, &project)).iter().any(|t| t == "Default (Effects)"));
        let mut chosen = "Music".to_owned();
        assert!(texts(|ui| group_list(ui, &mut chosen, &project)).iter().any(|t| t == "Music"));
        let mut chosen = "Voices".to_owned();
        assert!(texts(|ui| group_list(ui, &mut chosen, &project)).iter().any(|t| t == "Voices"));
        assert_eq!(chosen, "Voices", "drawing changes nothing");
        let mut chosen = String::new();
        assert!(texts(|ui| group_list(ui, &mut chosen, &ProjectSound::default())).iter().any(|t| t == "Default"));
    }
}
