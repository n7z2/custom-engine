//! Project Settings > Collision: the game's trigger filters (`project.ron`'s
//! `collision`, the engine's [`ProjectCollision`]), which a collision volume's
//! Triggered By chooses from in Properties ([`triggered_by_list`]). As Unreal
//! 5.8's Project Settings > Collision presets, for what the engine tells apart
//! today: each kind of object (characters, physics objects, other movable ones)
//! sets a volume off or is ignored, as a preset's Overlap or Ignore per object
//! channel. The built-in Anything and Only Characters are listed first, greyed
//! out, as Unreal shows its own presets beside a game's.
//!
//! Each change goes to the window's copy of the settings, which saves it
//! (`project_settings`).

use bevy_egui::egui;
use nos_engine::{
    project::ProjectCollision,
    volume::{CollisionKind, TriggerFilter},
};

use crate::{
    asset_picker::{dropdown_button, dropdown_menu, open_if_asked, MISSING},
    project_input::unique_name,
    project_settings::{rows, setting, text_box},
    theme::{self, icons},
};

/// A kind's name in the editor, and what it covers.
pub fn kind_name(kind: CollisionKind) -> (&'static str, &'static str) {
    match kind {
        CollisionKind::Character => ("Characters", "The player and other characters."),
        CollisionKind::PhysicsObject => ("Physics Objects", "Objects with Simulate Physics on."),
        CollisionKind::Movable => ("Movable Objects", "Other objects that aren't Static: doors, lifts, things moved by code."),
    }
}

/// What sets a filter off, in words: "Characters, Physics Objects", or "Nothing".
pub fn counted(filter: &TriggerFilter) -> String {
    let names: Vec<&str> = CollisionKind::ALL.into_iter().filter(|k| filter.counts(*k)).map(|k| kind_name(k).0).collect();
    if names.is_empty() {
        "Nothing".to_owned()
    } else {
        names.join(", ")
    }
}

/// Whether `name` can be a filter's name: not empty, and no other filter
/// (built in, or the project's but the `own`th) is called that. Names match
/// as [`ProjectCollision::trigger_filter`] finds them: spaces around them left
/// out, capitals counting.
pub fn name_is_free(collision: &ProjectCollision, name: &str, own: Option<usize>) -> bool {
    let name = name.trim();
    let built_in = TriggerFilter::built_in().into_iter().any(|f| f.name == name);
    let taken = collision.trigger_filters.iter().enumerate().any(|(i, f)| Some(i) != own && f.name.trim() == name);
    !name.is_empty() && !built_in && !taken
}

/// Why a Name box kept its old name when `refused` was typed.
pub fn refused_name_hint(refused: &str) -> String {
    match refused {
        "" => "A filter needs a name: kept the old one.".to_owned(),
        taken => format!("Another filter is called \"{taken}\": kept the old name."),
    }
}

/// Where the name a filter's Name box refused is kept, to say why.
fn refused_id(filter: usize) -> egui::Id {
    egui::Id::new(("trigger filter refused name", filter))
}

/// Adds a filter where everything counts, named NewFilter, or NewFilter2...
pub fn add_filter(collision: &mut ProjectCollision) {
    let mut taken: Vec<String> = TriggerFilter::built_in().into_iter().map(|f| f.name).collect();
    taken.extend(collision.trigger_filters.iter().map(|f| f.name.clone()));
    let taken: Vec<&str> = taken.iter().map(String::as_str).collect();
    let name = unique_name("NewFilter", &taken);
    collision.trigger_filters.push(TriggerFilter { name, ..Default::default() });
}

/// The Collision page: the trigger filters, built-in ones first.
pub fn collision_page(ui: &mut egui::Ui, collision: &mut ProjectCollision) {
    theme::section(ui, "Trigger Filters", |ui| {
        ui.label(
            egui::RichText::new(
                "What a collision volume's Triggered By can choose: which kinds of object set it off. Static walls \
                 and floors never do.",
            )
            .small()
            .color(theme::TEXT_DIM),
        );
        ui.add_space(4.0);
        let add = egui::Button::new(format!("{}  Add Filter", icons::PLUS));
        if ui.add(add).on_hover_text("A new filter, chosen by its name in a volume's Triggered By").clicked() {
            add_filter(collision);
        }
        ui.add_space(4.0);
        for (i, mut filter) in TriggerFilter::built_in().into_iter().enumerate() {
            let mut title = egui::text::LayoutJob::default();
            let format = |colour| egui::TextFormat { font_id: theme::bold(12.5), color: colour, ..Default::default() };
            title.append(&format!("{}  {}", icons::FUNNEL, filter.name), 0.0, format(theme::TEXT));
            title.append("built in", 8.0, egui::TextFormat { font_id: egui::FontId::proportional(11.0), color: theme::TEXT_DIM, ..Default::default() });
            egui::CollapsingHeader::new(title).id_salt(("built-in trigger filter", i)).default_open(true).icon(theme::tree_arrow).show(ui, |ui| {
                ui.add_enabled_ui(false, |ui| kind_rows(ui, &format!("built-in trigger filter rows {i}"), &mut filter, false))
                    .response
                    .on_disabled_hover_text("Built in: every game has it, as it is.");
            });
        }
        let mut remove = None;
        for i in 0..collision.trigger_filters.len() {
            let name = collision.trigger_filters[i].name.clone();
            let shown = if name.trim().is_empty() { "(no name)" } else { name.as_str() };
            let title = egui::RichText::new(format!("{}  {shown}", icons::FUNNEL)).font(theme::bold(12.5));
            egui::CollapsingHeader::new(title).id_salt(("trigger filter", i)).default_open(true).icon(theme::tree_arrow).show(ui, |ui| {
                rows(ui, &format!("trigger filter name {i}"), |ui| {
                    ui.label("Name").on_hover_text(
                        "What a volume's Triggered By calls it, and game code: volume.triggered_by = \"Name\". \
                         Not one another filter has.",
                    );
                    ui.horizontal(|ui| {
                        let mut typed = name.clone();
                        if text_box(ui, egui::Id::new(("trigger filter name", i)), &mut typed, "Name", 220.0) {
                            if name_is_free(collision, &typed, Some(i)) {
                                collision.trigger_filters[i].name = typed.trim().to_owned();
                                ui.data_mut(|d| d.remove::<String>(refused_id(i)));
                            } else {
                                ui.data_mut(|d| d.insert_temp(refused_id(i), typed.trim().to_owned()));
                            }
                        }
                        if theme::icon_button(ui, icons::TRASH, "Remove this filter (volumes that chose it count anything)").clicked() {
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
                kind_rows(ui, &format!("trigger filter rows {i}"), &mut collision.trigger_filters[i], true);
            });
        }
        if let Some(i) = remove {
            collision.trigger_filters.remove(i);
            // Names refused from it on belonged to other rows now.
            ui.data_mut(|d| {
                for after in i..=collision.trigger_filters.len() {
                    d.remove::<String>(refused_id(after));
                }
            });
        }
    });
}

/// A row per kind of object: Ignore or Overlap; with a reset arrow to
/// Overlap if it's `editable` (not for a built-in filter).
fn kind_rows(ui: &mut egui::Ui, id: &str, filter: &mut TriggerFilter, editable: bool) {
    let default = if editable { TriggerFilter::default() } else { filter.clone() };
    rows(ui, id, |ui| {
        for kind in CollisionKind::ALL {
            let (name, about) = kind_name(kind);
            let hint = format!("{about} Overlap: they set the volume off. Ignore: they don't.");
            setting(ui, name, &hint, filter.counts_mut(kind), &default.counts(kind), |ui, counts| {
                ui.radio_value(counts, false, "Ignore");
                ui.radio_value(counts, true, "Overlap");
            });
        }
    });
}

/// Width of the Triggered By dropdown.
const LIST_WIDTH: f32 = 150.0;

/// Properties > Collision Volume > Triggered By: a dropdown of the filters
/// (`filters`: the built-in ones, then the project's), the chosen one's radio
/// button on, each saying what it counts. A name there's no filter of shows in
/// the warning colour (it counts as Anything). `--properties-picker
/// "triggered by"` opens it.
pub fn triggered_by_list(ui: &mut egui::Ui, chosen: &mut String, filters: &[TriggerFilter]) {
    let popup = ui.make_persistent_id("triggered by");
    open_if_asked(ui, "triggered by", popup);
    let name = match chosen.trim() {
        "" => TriggerFilter::ANYTHING.to_owned(),
        name => name.to_owned(),
    };
    let found = filters.iter().find(|f| f.name == name);
    let (colour, hint) = match found {
        Some(filter) => (theme::TEXT, format!("Counts: {}", counted(filter))),
        None => (MISSING, format!("No trigger filter called \"{name}\" in Project Settings > Collision: counts anything")),
    };
    let button = dropdown_button(ui, popup, &name, colour, LIST_WIDTH).on_hover_text(hint);
    dropdown_menu(ui, popup, &button, |ui| {
        ui.set_min_width(LIST_WIDTH);
        for filter in filters {
            let response = ui.radio(filter.name == name, filter.name.as_str()).on_hover_text(format!("Counts: {}", counted(filter)));
            if response.clicked() {
                *chosen = filter.name.clone();
                ui.memory_mut(|m| m.close_popup());
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collision(names: &[&str]) -> ProjectCollision {
        let trigger_filters = names.iter().map(|n| TriggerFilter { name: (*n).into(), ..Default::default() }).collect();
        ProjectCollision { trigger_filters }
    }

    #[test]
    fn new_filters_get_a_free_name() {
        let mut project = collision(&["NewFilter"]);
        add_filter(&mut project);
        add_filter(&mut project);
        let names: Vec<&str> = project.trigger_filters.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["NewFilter", "NewFilter2", "NewFilter3"]);
        assert!(CollisionKind::ALL.into_iter().all(|k| project.trigger_filters[1].counts(k)), "everything counts at first");
    }

    #[test]
    fn a_filter_cant_take_a_name_that_is_taken() {
        let project = collision(&["Pushable", "Props"]);
        assert!(name_is_free(&project, "Pickups", Some(0)));
        assert!(name_is_free(&project, " Pushable ", Some(0)), "its own");
        assert!(!name_is_free(&project, "Props", Some(0)), "another's");
        assert!(name_is_free(&project, "props", Some(0)), "capitals count, as volumes find filters");
        assert!(!name_is_free(&project, "Only Characters", Some(0)), "a built-in one's");
        assert!(!name_is_free(&project, "  ", Some(0)), "empty");
        assert_eq!(refused_name_hint(""), "A filter needs a name: kept the old one.");
        assert_eq!(refused_name_hint("Props"), "Another filter is called \"Props\": kept the old name.");
    }

    #[test]
    fn a_filter_says_what_it_counts() {
        let [anything, characters] = TriggerFilter::built_in();
        assert_eq!(counted(&anything), "Characters, Physics Objects, Movable Objects");
        assert_eq!(counted(&characters), "Characters");
        let none = TriggerFilter { characters: false, physics_objects: false, movable_objects: false, ..Default::default() };
        assert_eq!(counted(&none), "Nothing");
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
    fn the_page_lists_built_in_filters_then_the_games() {
        let mut project = collision(&["Pushable"]);
        project.trigger_filters[0].movable_objects = false;
        let before = project.clone();
        let shown = texts(|ui| collision_page(ui, &mut project));
        for text in ["TRIGGER FILTERS", "Add Filter", "Anything", "Only Characters", "Pushable", "Name", "Characters", "Physics Objects", "Movable Objects", "Ignore", "Overlap"] {
            assert!(shown.iter().any(|t| t.contains(text)), "{text} in {shown:?}");
        }
        let at = |name: &str| shown.iter().position(|t| t.contains(name)).unwrap();
        assert!(at("Anything") < at("Only Characters") && at("Only Characters") < at("Pushable"), "built in first: {shown:?}");
        assert_eq!(project, before, "drawing changes nothing");
    }

    #[test]
    fn a_refused_name_says_why_under_its_box() {
        let mut project = collision(&["Pushable", "Props"]);
        let ctx = egui::Context::default();
        ctx.set_fonts(theme::fonts());
        ctx.data_mut(|d| d.insert_temp(refused_id(1), "Pushable".to_owned()));
        let mut shown = Vec::new();
        for _ in 0..2 {
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| collision_page(ui, &mut project));
            });
            shown = output.shapes.iter().filter_map(|c| match &c.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            }).collect::<Vec<_>>();
        }
        assert!(shown.iter().any(|t| t == "Another filter is called \"Pushable\": kept the old name."), "{shown:?}");
        assert_eq!(project.trigger_filters[1].name, "Props");
    }

    #[test]
    fn triggered_by_shows_the_chosen_filter_or_a_missing_one() {
        let filters = ProjectCollision::default().trigger_filter_names();
        let filters: Vec<TriggerFilter> = filters.iter().filter_map(|n| ProjectCollision::default().trigger_filter(n)).collect();
        let mut chosen = "Only Characters".to_owned();
        assert!(texts(|ui| triggered_by_list(ui, &mut chosen, &filters)).iter().any(|t| t == "Only Characters"));
        let mut chosen = String::new();
        assert!(texts(|ui| triggered_by_list(ui, &mut chosen, &filters)).iter().any(|t| t == "Anything"), "empty is Anything");
        let mut chosen = "Ghosts".to_owned();
        assert!(texts(|ui| triggered_by_list(ui, &mut chosen, &filters)).iter().any(|t| t == "Ghosts"));
        assert_eq!(chosen, "Ghosts", "drawing changes nothing");
    }
}
