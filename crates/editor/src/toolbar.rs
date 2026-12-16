//! The main toolbar, as Unreal 5.8's level editor's: on the left Save, the mode
//! selector and Quick Add; in the middle the Play group (Play and its options
//! while editing, Stop and the options while playing). Only what this editor can
//! do is on it (what Unreal has and we don't yet: [EDITOR.md](../../../docs/roadmap/EDITOR.md) 1).
//!
//! The buttons run the menu bar's commands ([`MenuCommand`]), so a button, its
//! menu line and its shortcut can't drift apart; their tooltips give the
//! command's name and shortcut, as Unreal's.

use bevy_egui::egui;

use crate::{
    menu::{self, MenuCommand, MenuContext},
    theme::{self, icons},
};

/// A button or dropdown of the main toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// Save Current Level.
    Save,
    /// The mode selector (Unreal's "Selection Mode"; ours is Select).
    Mode,
    /// Create (Unreal's Quick Add): everything that can be put in the level
    /// without a file.
    Create,
    Play,
    Stop,
    /// Play's options: the play modes.
    PlayOptions,
}

impl Tool {
    /// The command a button runs; `None` for a dropdown.
    pub fn command(self) -> Option<MenuCommand> {
        match self {
            Self::Save => Some(MenuCommand::SaveLevel),
            Self::Play => Some(MenuCommand::Play),
            Self::Stop => Some(MenuCommand::Stop),
            Self::Mode | Self::Create | Self::PlayOptions => None,
        }
    }

    /// `--toolbar-menu mode` (add, play-options): a dropdown by name.
    pub fn named(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "mode" => Some(Self::Mode),
            "create" | "add" => Some(Self::Create),
            "play-options" | "play" => Some(Self::PlayOptions),
            _ => None,
        }
    }
}

/// The toolbar from left to right, in Unreal's order: the left group, then the
/// Play group (drawn in the middle).
pub fn tools(playing: bool) -> Vec<Tool> {
    let play = if playing { Tool::Stop } else { Tool::Play };
    vec![Tool::Save, Tool::Mode, Tool::Create, play, Tool::PlayOptions]
}

/// The editor's modes (Unreal's Selection, Landscape, Foliage...): only
/// Select so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditorMode {
    #[default]
    Select,
}

impl EditorMode {
    pub const ALL: [Self; 1] = [Self::Select];

    pub fn name(self) -> &'static str {
        match self {
            Self::Select => "Select",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Select => icons::CURSOR,
        }
    }
}

/// Where Play plays (Unreal's play modes; its "Selected Viewport" is our
/// In Viewport): only in the viewport so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlayMode {
    #[default]
    InViewport,
}

impl PlayMode {
    pub const ALL: [Self; 1] = [Self::InViewport];

    pub fn name(self) -> &'static str {
        match self {
            Self::InViewport => "In Viewport",
        }
    }
}

/// A choice in a toolbar dropdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Mode(EditorMode),
    Play(PlayMode),
}

/// A line of a toolbar dropdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// A section's name in grey capitals.
    Heading(&'static str),
    /// One of several, of which one is chosen: a radio button.
    Radio(Choice),
    /// The Create menu (`add::add_menu`).
    CreateMenu,
}

/// What a dropdown holds, as Unreal's.
pub fn dropdown(tool: Tool) -> Vec<Line> {
    match tool {
        Tool::Mode => EditorMode::ALL.map(|m| Line::Radio(Choice::Mode(m))).to_vec(),
        Tool::PlayOptions => {
            let mut lines = vec![Line::Heading("MODES")];
            lines.extend(PlayMode::ALL.map(|m| Line::Radio(Choice::Play(m))));
            lines
        }
        Tool::Create => vec![Line::CreateMenu],
        Tool::Save | Tool::Play | Tool::Stop => Vec::new(),
    }
}

/// What's chosen in the toolbar's dropdowns.
#[derive(Clone, Copy, Debug, Default)]
pub struct ToolbarChoices {
    pub mode: EditorMode,
    pub play_mode: PlayMode,
}

impl ToolbarChoices {
    fn is_chosen(&self, choice: Choice) -> bool {
        match choice {
            Choice::Mode(mode) => self.mode == mode,
            Choice::Play(mode) => self.play_mode == mode,
        }
    }

    fn choose(&mut self, choice: Choice) {
        match choice {
            Choice::Mode(mode) => self.mode = mode,
            Choice::Play(mode) => self.play_mode = mode,
        }
    }
}

/// Width and height of a button, so the Play group's width is known to centre it.
const BUTTON: egui::Vec2 = egui::vec2(34.0, 30.0);
const GAP: f32 = 2.0;

/// Draws the toolbar under the menu bar; gives the command of a button clicked.
/// `quick_add` draws the Create menu. `forced` opens a dropdown once, for
/// `--toolbar-menu`.
pub fn draw(
    ctx: &egui::Context,
    now: &MenuContext,
    choices: &mut ToolbarChoices,
    quick_add: &mut dyn FnMut(&mut egui::Ui),
    forced: Option<Tool>,
) -> Option<MenuCommand> {
    let mut clicked = None;
    let mut dropdowns = Vec::new();
    egui::TopBottomPanel::top("toolbar")
        .frame(egui::Frame::default().fill(theme::BG_BAR).inner_margin(egui::Margin::symmetric(8, 4)))
        .show(ctx, |ui| {
            let whole = ui.max_rect();
            ui.horizontal(|ui| {
                flat(ui);
                ui.spacing_mut().item_spacing.x = GAP;
                let tools = tools(now.playing);
                let middle = tools.iter().position(|t| matches!(t, Tool::Play | Tool::Stop)).unwrap_or(tools.len());
                for tool in &tools[..middle] {
                    draw_tool(ui, *tool, now, choices, quick_add, &mut clicked, &mut dropdowns);
                    if *tool == Tool::Save {
                        ui.add_space(6.0);
                    }
                }
                // The Play group in the middle of the bar, or after the left one
                // if the window is too narrow.
                let group = &tools[middle..];
                let width = group.iter().map(|t| size(*t).x).sum::<f32>() + (group.len() as f32 - 1.0) * GAP;
                let start = (whole.center().x - width / 2.0).max(ui.cursor().left() + 16.0);
                ui.add_space(start - ui.cursor().left());
                for tool in group {
                    draw_tool(ui, *tool, now, choices, quick_add, &mut clicked, &mut dropdowns);
                }
            });
        });
    if let Some((parent, button)) = forced.and_then(|f| dropdowns.into_iter().find(|(t, _, _)| *t == f).map(|(_, p, b)| (p, b))) {
        menu::force_open(ctx, parent, &button);
    }
    clicked
}

/// The least size of a button (Play's options are narrow, as Unreal's).
fn size(tool: Tool) -> egui::Vec2 {
    if tool == Tool::PlayOptions { egui::vec2(22.0, BUTTON.y) } else { BUTTON }
}

/// Buttons without a frame until hovered, as Unreal's toolbar.
fn flat(ui: &mut egui::Ui) {
    let widgets = &mut ui.visuals_mut().widgets;
    widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
    widgets.inactive.bg_stroke = egui::Stroke::NONE;
    widgets.hovered.bg_stroke = egui::Stroke::NONE;
    widgets.active.bg_stroke = egui::Stroke::NONE;
}

/// A line of text in the toolbar's dropdown buttons, centred on the icons.
fn format(size: f32, color: egui::Color32) -> egui::TextFormat {
    egui::TextFormat { valign: egui::Align::Center, ..egui::TextFormat::simple(egui::FontId::proportional(size), color) }
}

/// Play's filled green triangle and Stop's filled red square, as Unreal's.
fn paint_play_icon(ui: &egui::Ui, tool: Tool, rect: egui::Rect, enabled: bool) {
    let fade = |c: egui::Color32| if enabled { c } else { c.gamma_multiply(0.35) };
    let middle = rect.center();
    let shape = match tool {
        Tool::Play => egui::Shape::convex_polygon(
            vec![middle + egui::vec2(-6.0, -8.0), middle + egui::vec2(8.0, 0.0), middle + egui::vec2(-6.0, 8.0)],
            fade(theme::PLAY),
            egui::Stroke::NONE,
        ),
        _ => egui::Shape::rect_filled(egui::Rect::from_center_size(middle, egui::vec2(13.0, 13.0)), 1.5, fade(theme::STOP)),
    };
    ui.painter().add(shape);
}

#[allow(clippy::too_many_arguments)]
fn draw_tool(
    ui: &mut egui::Ui,
    tool: Tool,
    now: &MenuContext,
    choices: &mut ToolbarChoices,
    quick_add: &mut dyn FnMut(&mut egui::Ui),
    clicked: &mut Option<MenuCommand>,
    dropdowns: &mut Vec<(Tool, egui::Id, egui::Response)>,
) {
    if let Some(command) = tool.command() {
        let enabled = command.why_not(now).is_none();
        let icon = if matches!(tool, Tool::Play | Tool::Stop) { "" } else { command.icon() };
        let button = egui::Button::new(egui::RichText::new(icon).size(19.0).color(theme::TEXT)).min_size(BUTTON);
        let response = ui.add_enabled(enabled, button);
        if matches!(tool, Tool::Play | Tool::Stop) {
            paint_play_icon(ui, tool, response.rect, enabled);
        }
        let tip = command.tooltip(now);
        let response = if enabled { response.on_hover_text(tip) } else { response.on_disabled_hover_text(tip) };
        if response.clicked() {
            *clicked = Some(command);
        }
        return;
    }
    let caret = |text: &mut egui::text::LayoutJob| text.append(icons::CARET_DOWN, 4.0, format(10.0, theme::TEXT_DIM));
    let mut text = egui::text::LayoutJob::default();
    let big = |color| format(19.0, color);
    let (hint, enabled) = match tool {
        Tool::Mode => {
            text.append(choices.mode.icon(), 0.0, big(theme::TEXT));
            text.append(choices.mode.name(), 6.0, format(13.0, theme::TEXT));
            caret(&mut text);
            ("Choose the editor's mode", !now.playing)
        }
        Tool::Create => {
            text.append(icons::PLUS_SQUARE, 0.0, big(theme::PLAY));
            text.append("Create", 6.0, format(13.0, theme::TEXT));
            caret(&mut text);
            ("Create: put something in the level", !now.playing)
        }
        _ => {
            text.append(icons::DOTS_THREE_VERTICAL, 0.0, big(theme::TEXT));
            ("Play options", true)
        }
    };
    let button = egui::Button::new(text).min_size(size(tool));
    let mut parent = ui.id();
    let shown = ui
        .add_enabled_ui(enabled, |ui| {
            // The menu's state is kept under the id of the `Ui` its button is in.
            parent = ui.id();
            egui::menu::menu_custom_button(ui, button, |ui| {
                for line in dropdown(tool) {
                    match line {
                        Line::Heading(text) => theme::menu_heading(ui, text),
                        Line::Radio(choice) => {
                            let name = match choice {
                                Choice::Mode(mode) => mode.name(),
                                Choice::Play(mode) => mode.name(),
                            };
                            if ui.radio(choices.is_chosen(choice), name).clicked() {
                                choices.choose(choice);
                                ui.close_menu();
                            }
                        }
                        Line::CreateMenu => quick_add(ui),
                    }
                }
            })
        })
        .inner;
    let response = if enabled { shown.response.on_hover_text(hint) } else { shown.response.on_disabled_hover_text("Not while playing") };
    dropdowns.push((tool, parent, response));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_are_unreals_in_its_order() {
        use Tool::*;
        assert_eq!(tools(false), [Save, Mode, Create, Play, PlayOptions]);
        // While playing, Stop stands where Play was; Play isn't there.
        assert_eq!(tools(true), [Save, Mode, Create, Stop, PlayOptions]);
        assert_eq!(Tool::named("create"), Some(Create));
        assert_eq!(Tool::named("play-options"), Some(PlayOptions));
        assert_eq!(Tool::named("mode"), Some(Mode));
    }

    #[test]
    fn each_button_runs_its_command_from_the_menus_table() {
        assert_eq!(Tool::Save.command(), Some(MenuCommand::SaveLevel));
        assert_eq!(Tool::Play.command(), Some(MenuCommand::Play));
        assert_eq!(Tool::Stop.command(), Some(MenuCommand::Stop));
        for tool in [Tool::Mode, Tool::Create, Tool::PlayOptions] {
            assert_eq!(tool.command(), None, "{tool:?} is a dropdown");
            assert!(!dropdown(tool).is_empty());
        }
        // Each command is one of the table's, so it has its shortcut.
        for playing in [false, true] {
            for command in tools(playing).iter().filter_map(|t| t.command()) {
                assert!(MenuCommand::ALL.contains(&command));
                assert!(!command.shortcut_text().is_empty(), "{command:?}");
            }
        }
    }

    #[test]
    fn tooltips_give_the_name_and_shortcut() {
        let editing = MenuContext::default();
        assert_eq!(MenuCommand::SaveLevel.tooltip(&editing), "Save Current Level (Ctrl+S)");
        assert_eq!(MenuCommand::Play.tooltip(&editing), "Play (Alt+P)");
        let playing = MenuContext { playing: true, ..default() };
        assert_eq!(MenuCommand::Stop.tooltip(&playing), "Stop (Esc)");
        assert_eq!(MenuCommand::SaveLevel.tooltip(&playing), "Save Current Level (Ctrl+S)\nNot while playing");
    }

    #[test]
    fn play_modes_and_editor_modes_are_radio_buttons() {
        let play = dropdown(Tool::PlayOptions);
        assert_eq!(play[0], Line::Heading("MODES"));
        for mode in PlayMode::ALL {
            assert!(play.contains(&Line::Radio(Choice::Play(mode))), "{mode:?}");
        }
        assert!(play[1..].iter().all(|l| matches!(l, Line::Radio(Choice::Play(_)))));
        assert_eq!(dropdown(Tool::Mode), [Line::Radio(Choice::Mode(EditorMode::Select))]);
        // One is chosen, and choosing one is what's chosen.
        let mut choices = ToolbarChoices::default();
        assert!(choices.is_chosen(Choice::Play(PlayMode::InViewport)));
        assert!(choices.is_chosen(Choice::Mode(EditorMode::Select)));
        choices.choose(Choice::Play(PlayMode::InViewport));
        assert_eq!(choices.play_mode, PlayMode::InViewport);
        assert_eq!(dropdown(Tool::Create), [Line::CreateMenu]);
    }

    #[test]
    fn stop_only_while_playing_and_play_only_while_editing() {
        let editing = MenuContext::default();
        let playing = MenuContext { playing: true, ..default() };
        assert!(!tools(false).contains(&Tool::Stop));
        assert!(!tools(true).contains(&Tool::Play));
        assert_eq!(MenuCommand::Stop.why_not(&editing), Some("Not playing"));
        assert_eq!(MenuCommand::Play.why_not(&playing), Some("Already playing"));
        assert_eq!(MenuCommand::Stop.why_not(&playing), None);
        assert_eq!(MenuCommand::Play.why_not(&editing), None);
    }

    fn default<T: Default>() -> T {
        T::default()
    }
}
