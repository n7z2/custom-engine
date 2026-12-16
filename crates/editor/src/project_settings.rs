//! The Project Settings window (Edit > Project Settings), as Unreal 5.8's: the
//! sections in a list on the left under a heading, the chosen section's
//! settings on the right in rows as Properties' (name, value, an arrow back to
//! the default). A change goes to the engine's [`ProjectSettings`] and is saved
//! to the game's `project.ron` at once ([`ProjectSettings::save`]), as Unreal
//! writes its `Config/Default*.ini`; the game reads that file when it starts.
//!
//! The game's own sections for now: Description (its name) and Levels (the
//! level the game opens first, and the editor). More come with roadmap item 22
//! (input, collision, rendering, sound: [EDITOR.md](../../../docs/roadmap/EDITOR.md) 10).

use bevy::{ecs::system::InMut, prelude::*};
use bevy_egui::egui;
use ps2_engine::project::{ProjectDescription, ProjectLevels, ProjectSettings};

use crate::{
    asset_picker::{asset_picker_text, Choice, Library},
    content::ContentKind,
    theme::{self, icons},
    thumbs::Thumbnails,
    ui::EditorState,
};

/// A page of the window, chosen in its list (Unreal: a category of Project
/// Settings).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Description,
    Levels,
}

impl Section {
    pub const ALL: [Self; 2] = [Self::Description, Self::Levels];

    pub fn title(self) -> &'static str {
        match self {
            Self::Description => "Description",
            Self::Levels => "Levels",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Description => icons::INFO,
            Self::Levels => icons::MAP_TRIFOLD,
        }
    }

    /// The line under its title: what it's for.
    fn about(self) -> &'static str {
        match self {
            Self::Description => "What the game is called.",
            Self::Levels => "Which level opens first, in the game and in the editor.",
        }
    }

    /// `--project-settings levels`: a section by its title, any case.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.title().eq_ignore_ascii_case(name.trim()))
    }
}

fn chosen_id() -> egui::Id {
    egui::Id::new("project settings section")
}

/// The section shown, kept while the editor runs.
fn chosen(ctx: &egui::Context) -> Section {
    ctx.data(|d| d.get_temp(chosen_id())).unwrap_or_default()
}

/// Shows `section` in the window (the list's click, and `--project-settings`).
pub fn show_section(ctx: &egui::Context, section: Section) {
    ctx.data_mut(|d| d.insert_temp(chosen_id(), section));
}

/// Width of the list of sections.
const LIST_WIDTH: f32 = 180.0;
/// Width of a row's name.
const NAME_WIDTH: f32 = 150.0;

/// The Project Settings tab: draws it, and saves what changed.
pub fn ui_project_settings(
    InMut(ui): InMut<egui::Ui>,
    mut project: ResMut<ProjectSettings>,
    mut state: ResMut<EditorState>,
    mut commands: Commands,
    mut thumbs: Option<ResMut<Thumbnails>>,
    images: Option<Res<Assets<Image>>>,
) {
    let levels = state.content.files_of(ContentKind::Level);
    let in_browser = state.content.selected().map(str::to_owned);
    let pictures = thumbs.as_deref_mut().zip(images.as_deref());
    let library = Library::new(in_browser, pictures);
    let mut edited = project.clone();
    let ctx = ui.ctx().clone();
    let mut section = chosen(&ctx);
    egui::SidePanel::left("project settings list")
        .resizable(false)
        .exact_width(LIST_WIDTH)
        .frame(egui::Frame::NONE.inner_margin(egui::Margin { right: 8, ..default() }))
        .show_inside(ui, |ui| section_list(ui, &mut section));
    egui::CentralPanel::default().frame(egui::Frame::NONE.inner_margin(egui::Margin { left: 10, ..default() })).show_inside(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            page(ui, section, &mut edited, &levels, &library, &mut commands);
        });
    });
    show_section(&ctx, section);
    if edited != *project {
        if let Err(e) = edited.save(&ProjectSettings::file()) {
            state.toasts.fail(format!("Project Settings not saved: {e}"));
        }
        *project = edited;
    }
}

/// The list on the left: the sections under the GAME heading.
fn section_list(ui: &mut egui::Ui, section: &mut Section) {
    ui.add_space(4.0);
    theme::menu_heading(ui, "GAME");
    // Each row the list's whole width, its words on the left.
    ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
        ui.spacing_mut().button_padding = egui::vec2(8.0, 5.0);
        for each in Section::ALL {
            let text = egui::RichText::new(format!("{}  {}", each.icon(), each.title()));
            if ui.selectable_label(*section == each, text).clicked() {
                *section = each;
            }
        }
    });
}

/// The chosen section: its title, what it's for, where it's saved, its settings.
fn page(
    ui: &mut egui::Ui,
    section: Section,
    project: &mut ProjectSettings,
    levels: &[String],
    library: &Library,
    commands: &mut Commands,
) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(section.title()).font(theme::bold(16.0)));
    ui.label(egui::RichText::new(section.about()).color(theme::TEXT_DIM));
    ui.add_space(2.0);
    let file = ProjectSettings::file();
    let shown = file.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    ui.label(egui::RichText::new(format!("{}  Saved with the game in {shown}", icons::FILE_TEXT)).small().color(theme::TEXT_DIM))
        .on_hover_text(file.display().to_string());
    ui.add_space(6.0);
    match section {
        Section::Description => description(ui, &mut project.description),
        Section::Levels => start_levels(ui, &mut project.levels, levels, library, commands),
    }
}

fn description(ui: &mut egui::Ui, description: &mut ProjectDescription) {
    let default = ProjectDescription::default();
    theme::section(ui, "Game", |ui| {
        rows(ui, "project description", |ui| {
            let folder = ProjectSettings::default().name();
            setting(
                ui,
                "Name",
                "The game's name: the title of its window, and the folder each player's own settings are \
                 kept in. Empty: the name of the game's folder.",
                &mut description.name,
                &default.name,
                |ui, name| {
                    let edit = egui::TextEdit::singleline(name).hint_text(folder).desired_width(220.0);
                    ui.add(edit);
                },
            );
        });
    });
}

fn start_levels(ui: &mut egui::Ui, levels: &mut ProjectLevels, files: &[String], library: &Library, commands: &mut Commands) {
    let default = ProjectLevels::default();
    theme::section(ui, "Start Levels", |ui| {
        rows(ui, "project levels", |ui| {
            setting(
                ui,
                "Start Level",
                "The level the game opens when it starts (a --level file on its command line comes first).",
                &mut levels.start_level,
                &default.start_level,
                |ui, path| {
                    let choice = Choice { kind: ContentKind::Level, none: "None", files, required: false };
                    asset_picker_text(ui, "project start level", path, choice, library, commands);
                },
            );
            setting(
                ui,
                "Editor Start Level",
                "The level the editor opens when there's none from your last session. None: the Start Level.",
                &mut levels.editor_start_level,
                &default.editor_start_level,
                |ui, path| {
                    let choice = Choice { kind: ContentKind::Level, none: "Same as Start Level", files, required: false };
                    asset_picker_text(ui, "project editor start level", path, choice, library, commands);
                },
            );
        });
    });
}

/// A grid of settings, names in a column of their own.
fn rows(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id).num_columns(2).min_col_width(NAME_WIDTH).spacing(egui::vec2(12.0, 6.0)).show(ui, add);
}

/// A row: its name (its hint on hover), its value, and an arrow back to the
/// default when it isn't that, as Properties' rows.
fn setting<T: Clone + PartialEq>(
    ui: &mut egui::Ui,
    name: &str,
    hint: &str,
    value: &mut T,
    default: &T,
    widget: impl FnOnce(&mut egui::Ui, &mut T),
) {
    ui.label(name).on_hover_text(hint);
    ui.horizontal(|ui| {
        widget(ui, value);
        if value != default {
            let arrow = egui::RichText::new(icons::ARROW_COUNTER_CLOCKWISE).size(12.0).color(theme::TEXT_DIM);
            if ui.add(egui::Button::new(arrow).frame(false)).on_hover_text("Reset to Default").clicked() {
                *value = default.clone();
            }
        }
    });
    ui.end_row();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_are_found_by_name() {
        assert_eq!(Section::named("levels"), Some(Section::Levels));
        assert_eq!(Section::named(" Description "), Some(Section::Description));
        assert_eq!(Section::named("Maps"), None);
        assert_eq!(Section::default(), Section::Description, "the first one shows first");
    }

    /// Draws the window's page once in a headless egui, with `project`.
    fn draw(section: Section, project: &mut ProjectSettings, files: &[String]) -> Vec<String> {
        let ctx = egui::Context::default();
        ctx.set_fonts(theme::fonts());
        let mut texts = Vec::new();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let world = World::new();
        let mut commands = Commands::new(&mut queue, &world);
        let library = Library::default();
        for _ in 0..2 {
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| page(ui, section, project, files, &library, &mut commands));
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
    fn each_section_shows_its_settings() {
        let files = vec!["levels/Hall.level.ron".to_owned()];
        let mut project = ProjectSettings::default();
        let texts = draw(Section::Description, &mut project, &files);
        assert!(texts.iter().any(|t| t == "Name"), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("Saved with the game in project.ron")), "{texts:?}");

        project.levels.start_level = "levels/Hall.level.ron".into();
        let texts = draw(Section::Levels, &mut project, &files);
        for row in ["Start Level", "Editor Start Level", "Hall", "Same as Start Level"] {
            assert!(texts.iter().any(|t| t.contains(row)), "{row} in {texts:?}");
        }
        assert_eq!(project.levels.start_level, "levels/Hall.level.ron", "drawing changes nothing");
    }
}
