//! Editor look & feel: a dark, Unreal-like egui theme.

use bevy::prelude::*;
use bevy_egui::{
    egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle},
    EguiContexts,
};
pub use egui_phosphor::regular as icons;

pub const ACCENT: Color32 = Color32::from_rgb(56, 132, 255);
pub const PLAY: Color32 = Color32::from_rgb(46, 150, 84);
pub const STOP: Color32 = Color32::from_rgb(196, 64, 58);
pub const TEXT: Color32 = Color32::from_rgb(208, 210, 216);
pub const TEXT_DIM: Color32 = Color32::from_rgb(132, 135, 144);

/// Between panels.
pub const BG_DARKEST: Color32 = Color32::from_rgb(15, 15, 18);
pub const BG_BAR: Color32 = Color32::from_rgb(21, 21, 25);
pub const BG_PANEL: Color32 = Color32::from_rgb(28, 28, 33);
pub const BG_WIDGET: Color32 = Color32::from_rgb(43, 44, 51);
pub const BG_HOVER: Color32 = Color32::from_rgb(54, 55, 64);
const BG_ACTIVE: Color32 = Color32::from_rgb(66, 68, 79);
const BORDER: Color32 = Color32::from_rgb(12, 12, 14);

/// Colour per kind of thing, the same in every panel.
pub mod kind {
    use super::Color32;
    pub const FOLDER: Color32 = Color32::from_rgb(214, 170, 92);
    pub const MODEL: Color32 = Color32::from_rgb(96, 176, 232);
    pub const SHAPE: Color32 = Color32::from_rgb(150, 158, 176);
    pub const PREFAB: Color32 = Color32::from_rgb(112, 136, 255);
    pub const LIGHT: Color32 = Color32::from_rgb(246, 208, 96);
    pub const SOUND: Color32 = Color32::from_rgb(78, 200, 172);
    pub const CHARACTER: Color32 = Color32::from_rgb(232, 128, 112);
    pub const EVENT: Color32 = Color32::from_rgb(196, 134, 240);
    pub const SKY: Color32 = Color32::from_rgb(134, 176, 250);
    pub const EFFECT: Color32 = Color32::from_rgb(236, 170, 220);
    pub const IMAGE: Color32 = Color32::from_rgb(214, 110, 140);
    pub const LEVEL: Color32 = Color32::from_rgb(240, 150, 80);
    /// A shader, green as Unreal's materials.
    pub const SHADER: Color32 = Color32::from_rgb(110, 190, 90);
}

pub fn fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        ("inter", include_bytes!("../fonts/Inter-Regular.ttf").as_slice()),
        ("inter_semibold", include_bytes!("../fonts/Inter-SemiBold.ttf")),
    ] {
        fonts.font_data.insert(name.into(), egui::FontData::from_static(bytes).into());
    }
    let icons = egui_phosphor::Variant::Regular.font_data();
    fonts.font_data.insert("icons".into(), icons.into());
    let normal = fonts.families.entry(FontFamily::Proportional).or_default();
    // Letters first: the icon font has empty ones.
    normal.splice(0..0, ["inter".into(), "icons".into()]);
    let mut bold = normal.clone();
    bold[0] = "inter_semibold".into();
    fonts.families.insert(FontFamily::Name("bold".into()), bold);
    fonts
}

/// Fonts arrive a frame after they're set; panels have to wait for them.
#[derive(Resource, Default)]
pub struct ThemeReady(bool);

pub fn ready(ready: Res<ThemeReady>) -> bool {
    ready.0
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// Applies the theme once, as soon as the egui context exists.
pub fn apply_theme(
    mut contexts: EguiContexts,
    mut done: Local<bool>,
    mut ready: ResMut<ThemeReady>,
) {
    if ready.0 {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    if *done {
        let bold = FontFamily::Name("bold".into());
        ready.0 = ctx.fonts(|fonts| fonts.families().contains(&bold));
        return;
    }

    ctx.set_fonts(fonts());
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG_PANEL;
    v.window_fill = BG_PANEL;
    v.extreme_bg_color = BG_DARKEST;
    v.faint_bg_color = Color32::from_rgb(33, 33, 39);
    v.code_bg_color = BG_DARKEST;
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(6);
    v.selection.bg_fill = ACCENT.gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.hyperlink_color = ACCENT;

    v.handle_shape = egui::style::HandleShape::Rect { aspect_ratio: 0.5 };
    v.slider_trailing_fill = true;

    let radius = CornerRadius::same(5);
    v.widgets.noninteractive.bg_fill = BG_PANEL;
    v.widgets.noninteractive.weak_bg_fill = BG_PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(44, 45, 52));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.noninteractive.corner_radius = radius;

    v.widgets.inactive.bg_fill = Color32::from_rgb(62, 64, 75);
    v.widgets.inactive.weak_bg_fill = BG_WIDGET;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    v.widgets.inactive.corner_radius = radius;

    v.widgets.hovered.bg_fill = BG_HOVER;
    v.widgets.hovered.weak_bg_fill = BG_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.hovered.expansion = 0.0;
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.hovered.corner_radius = radius;

    v.widgets.active.bg_fill = BG_ACTIVE;
    v.widgets.active.weak_bg_fill = BG_ACTIVE;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    v.widgets.active.expansion = 0.0;
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.active.corner_radius = radius;

    v.widgets.open = v.widgets.active;
    ctx.set_visuals(v);

    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.spacing.interact_size.y = 24.0;
        style.spacing.indent = 14.0;
        style.spacing.window_margin = egui::Margin::same(8);
        style.text_styles = [
            (TextStyle::Heading, bold(15.0)),
            (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(11.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace)),
        ]
        .into();
    });

    *done = true;
}

/// A row of buttons at the top of a panel shown as a tab (the tab says its
/// name), on the right, the first one outermost.
pub fn panel_bar(ui: &mut egui::Ui, buttons: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(2.0);
    ui.horizontal(|ui| ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), buttons));
    ui.add_space(2.0);
}

/// A section of a panel that can be folded away; gives its title (for a right-click menu).
pub fn section<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::Response {
    let text = egui::RichText::new(title).font(bold(12.5));
    ui.add_space(2.0);
    let shown = egui::CollapsingHeader::new(text).id_salt(title).default_open(true).show(ui, add);
    ui.add_space(2.0);
    ui.separator();
    shown.header_response
}

/// A button that is only an icon.
pub fn icon_button(ui: &mut egui::Ui, icon: &str, hint: &str) -> egui::Response {
    let button = egui::Button::new(egui::RichText::new(icon).size(16.0)).frame(false);
    ui.add(button).on_hover_text(hint)
}

pub fn search_field(ui: &mut egui::Ui, text: &mut String, hint: &str, width: f32) {
    let hint = format!("{}  {hint}", icons::MAGNIFYING_GLASS);
    ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .margin(egui::Margin::symmetric(8, 5))
            .desired_width(width),
    );
}

/// A filled, coloured toolbar button.
pub fn tool_button(ui: &mut egui::Ui, text: &str, fill: Color32, enabled: bool) -> egui::Response {
    let button = egui::Button::new(egui::RichText::new(text).color(Color32::WHITE).font(bold(13.0)))
        .fill(if enabled { fill } else { fill.gamma_multiply(0.3) })
        .min_size(egui::vec2(76.0, 28.0));
    ui.add_enabled(enabled, button)
}

/// A button that can stay pressed.
pub fn toggle(
    ui: &mut egui::Ui,
    on: bool,
    text: impl Into<egui::RichText>,
    hint: &str,
) -> egui::Response {
    let color = if on { Color32::WHITE } else { TEXT_DIM };
    let button = egui::Button::new(text.into().color(color))
        .fill(if on { ACCENT.gamma_multiply(0.45) } else { Color32::TRANSPARENT });
    let response = ui.add(button);
    if hint.is_empty() { response } else { response.on_hover_text(hint) }
}

/// Buttons side by side of which one is chosen, the chosen one lit: Unreal's
/// segmented control (Details > Transform > Mobility). Gives true if another
/// was chosen.
pub fn segmented<T: Copy + PartialEq>(ui: &mut egui::Ui, value: &mut T, choices: &[(T, &str, &str)]) -> bool {
    let before = *value;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        let last = choices.len().saturating_sub(1);
        for (i, (choice, text, hint)) in choices.iter().enumerate() {
            let on = *value == *choice;
            let round = |edge: bool| if edge { 4 } else { 0 };
            let corners = egui::CornerRadius { nw: round(i == 0), sw: round(i == 0), ne: round(i == last), se: round(i == last) };
            let label = egui::RichText::new(*text).size(12.5).color(if on { Color32::WHITE } else { TEXT_DIM });
            let button = egui::Button::new(label)
                .fill(if on { ACCENT.gamma_multiply(0.45) } else { BG_WIDGET })
                .corner_radius(corners)
                .min_size(egui::vec2(70.0, 22.0));
            let response = ui.add(button);
            let response = if hint.is_empty() { response } else { response.on_hover_text(*hint) };
            if response.clicked() {
                *value = *choice;
            }
        }
    });
    *value != before
}

/// A line in a tree of folders.
pub struct Row<'a> {
    pub depth: usize,
    /// `None`: nothing inside it.
    pub open: Option<bool>,
    pub icon: &'a str,
    pub color: Color32,
    pub text: &'a str,
    /// Small text at the right end.
    pub note: &'a str,
    pub selected: bool,
    /// Greyed out.
    pub faded: bool,
    /// Room kept free at the right end.
    pub room: f32,
}

pub const ROW_HEIGHT: f32 = 24.0;

impl Row<'_> {
    fn text_start(&self) -> f32 {
        4.0 + self.depth as f32 * 14.0 + 38.0
    }

    /// The whole width can be clicked and dragged. The second value is true if
    /// the arrow was clicked, not the row.
    pub fn show(self, ui: &mut egui::Ui, id: egui::Id) -> (egui::Response, bool) {
        let size = egui::vec2(ui.available_width(), ROW_HEIGHT);
        let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, 0.0);
        let rect = ui.allocate_space(size).1;
        ui.spacing_mut().item_spacing.y = gap;
        let response = ui.interact(rect, id, egui::Sense::click_and_drag());
        let text = self.text;
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));

        let start = rect.left() + self.text_start();
        let on_arrow = |p: egui::Pos2| p.x < start - 18.0 && p.x > start - 42.0;
        let arrow = self.open.is_some()
            && response.clicked()
            && response.interact_pointer_pos().is_some_and(on_arrow);
        if !ui.is_rect_visible(rect) {
            return (response, arrow);
        }
        let fill = if self.selected {
            ACCENT.gamma_multiply(0.45)
        } else if response.hovered() {
            BG_WIDGET
        } else {
            Color32::TRANSPARENT
        };
        let painter = ui.painter();
        painter.rect_filled(rect, 4.0, fill);
        let icon = |x: f32, icon: &str, size: f32, color| {
            let at = egui::pos2(x, rect.center().y);
            painter.text(at, egui::Align2::CENTER_CENTER, icon, FontId::proportional(size), color);
        };
        if let Some(open) = self.open {
            icon(start - 30.0, if open { icons::CARET_DOWN } else { icons::CARET_RIGHT }, 12.0, TEXT_DIM);
        }
        let color = if self.faded { self.color.gamma_multiply(0.4) } else { self.color };
        icon(start - 12.0, self.icon, 15.0, color);

        let mut end = rect.right() - 6.0 - self.room;
        if !self.note.is_empty() {
            let at = egui::pos2(end, rect.center().y);
            let font = FontId::proportional(11.0);
            let drawn = painter.text(at, egui::Align2::RIGHT_CENTER, self.note, font, TEXT_DIM);
            end = drawn.left() - 6.0;
        }
        let color = match (self.faded, self.selected) {
            (true, _) => TEXT_DIM.gamma_multiply(0.7),
            (_, true) => Color32::WHITE,
            _ => TEXT,
        };
        let galley = fitted(ui, self.text, FontId::proportional(13.0), color, end - start, 1);
        let at = egui::pos2(start, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, color);
        (response, arrow)
    }
}

/// Width of one [`row_switch`].
pub const SWITCH_WIDTH: f32 = 20.0;

/// A small icon at the right end of a row that can be clicked, the first one
/// furthest to the right. Drawn while the mouse is over the row, or always if
/// `on`. Comes after the row, so that it gets the click.
pub fn row_switch(ui: &egui::Ui, row: egui::Rect, place: usize, icon: &str, on: bool, hint: &str) -> bool {
    let middle = row.right() - 4.0 - SWITCH_WIDTH * (place as f32 + 0.5);
    let rect = egui::Rect::from_center_size(
        egui::pos2(middle, row.center().y),
        egui::vec2(SWITCH_WIDTH, row.height()),
    );
    if !(on || ui.rect_contains_pointer(row)) || !ui.is_rect_visible(row) {
        return false;
    }
    let id = ui.id().with((row.top() as i32, place, hint));
    let response = ui.interact(rect, id, egui::Sense::click()).on_hover_text(hint);
    let color = match (response.hovered(), on) {
        (true, _) => Color32::WHITE,
        (_, true) => TEXT,
        _ => TEXT_DIM.gamma_multiply(0.7),
    };
    let font = FontId::proportional(14.0);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, icon, font, color);
    response.clicked()
}

/// Text in at most `rows` lines, ending in … if it doesn't fit.
pub fn fitted(
    ui: &egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
    rows: usize,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width.max(10.0));
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = rows == 1;
    ui.fonts(|fonts| fonts.layout_job(job))
}

/// Shows that something can be dropped here.
pub fn drop_mark(ui: &egui::Ui, rect: egui::Rect) {
    let stroke = Stroke::new(1.5_f32, ACCENT);
    ui.painter().rect_stroke(rect, 4.0, stroke, egui::StrokeKind::Inside);
}

/// What's being dragged, next to the mouse.
pub fn drag_label(ui: &egui::Ui, icon: &str, text: &str) {
    let Some(at) = ui.ctx().pointer_latest_pos() else { return };
    egui::Area::new("drag_label".into())
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(at + egui::vec2(14.0, 8.0))
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(format!("{icon}  {text}"));
            });
        });
}

/// Where a menu line's label starts: the icons are in a column before it.
const ICON_COLUMN: f32 = 28.0;

/// A line of a right-click menu as Unreal's: as wide as the menu and lit across
/// when hovered, the icon in a column on the left, the shortcut grey on the
/// right. Greyed out with "Not yet" when it isn't `enabled`. Closes the menu
/// when clicked.
pub fn menu_row(ui: &mut egui::Ui, icon: &str, label: &str, shortcut: &str, enabled: bool) -> egui::Response {
    menu_line(ui, icon, label, shortcut, enabled, "Not yet")
}

/// [`menu_row`], saying `why_not` on hover when it isn't `enabled`.
pub fn menu_line(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    shortcut: &str,
    enabled: bool,
    why_not: &str,
) -> egui::Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let small = egui::FontId::proportional(font.size - 1.0);
    let measure = |text: &str, font: &egui::FontId| {
        ui.painter().layout_no_wrap(text.to_owned(), font.clone(), TEXT).size().x
    };
    let wanted = ICON_COLUMN + measure(label, &font) + 28.0 + measure(shortcut, &small) + 8.0;
    let width = if ui.is_sizing_pass() { wanted } else { ui.available_width().max(wanted) };
    let height = ui.spacing().interact_size.y.max(24.0);
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    if ui.is_rect_visible(rect) {
        let lit = enabled && response.hovered();
        let (text, keys) = match (enabled, lit) {
            (false, _) => (TEXT_DIM.gamma_multiply(0.55), TEXT_DIM.gamma_multiply(0.55)),
            (true, true) => (Color32::WHITE, TEXT),
            (true, false) => (TEXT, TEXT_DIM),
        };
        let painter = ui.painter();
        if lit {
            painter.rect_filled(rect, 3.0, BG_HOVER);
        }
        let middle = rect.center().y;
        let icon_at = egui::pos2(rect.left() + ICON_COLUMN / 2.0, middle);
        painter.text(icon_at, egui::Align2::CENTER_CENTER, icon, font.clone(), text);
        let label_at = egui::pos2(rect.left() + ICON_COLUMN, middle);
        painter.text(label_at, egui::Align2::LEFT_CENTER, label, font, text);
        let keys_at = egui::pos2(rect.right() - 8.0, middle);
        painter.text(keys_at, egui::Align2::RIGHT_CENTER, shortcut, small, keys);
    }
    let response = if enabled || why_not.is_empty() { response } else { response.on_hover_text(why_not) };
    if response.clicked() {
        ui.close_menu();
    }
    response
}

/// A line that opens a submenu, laid out as [`menu_row`] with Unreal's arrow
/// (a chevron) at its right in place of egui's triangle.
pub fn submenu<R>(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    let font = egui::TextStyle::Button.resolve(ui.style());
    // egui draws the button from this: invisible, as wide as what's painted below.
    let hidden = egui::TextFormat::simple(font.clone(), Color32::TRANSPARENT);
    let mut room = egui::text::LayoutJob::default();
    room.append(label, ICON_COLUMN - ui.spacing().button_padding.x, hidden.clone());
    room.append(" ", 30.0, hidden);
    let shown = ui
        .scope(|ui| {
            // egui's own arrow, drawn in the text colour, made invisible too.
            ui.visuals_mut().override_text_color = Some(Color32::TRANSPARENT);
            ui.menu_button(room, |ui| {
                ui.visuals_mut().override_text_color = None;
                add(ui)
            })
        })
        .inner;
    let rect = shown.response.rect;
    if ui.is_rect_visible(rect) {
        let color = if shown.response.hovered() || shown.inner.is_some() { Color32::WHITE } else { TEXT };
        let painter = ui.painter();
        let middle = rect.center().y;
        let icon_at = egui::pos2(rect.left() + ICON_COLUMN / 2.0, middle);
        painter.text(icon_at, egui::Align2::CENTER_CENTER, icon, font.clone(), color);
        let label_at = egui::pos2(rect.left() + ICON_COLUMN, middle);
        painter.text(label_at, egui::Align2::LEFT_CENTER, label, font.clone(), color);
        let arrow_at = egui::pos2(rect.right() - 6.0, middle);
        painter.text(arrow_at, egui::Align2::RIGHT_CENTER, icons::CARET_RIGHT, font, color);
    }
    shown
}

/// A section's name in a menu, as Unreal's: small grey capitals.
pub fn menu_heading(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).small().strong().color(TEXT_DIM));
}

/// The look egui gives its own menus, for a menu shown in an [`egui::Area`].
pub fn menu_style(style: &mut egui::Style) {
    style.spacing.button_padding = egui::vec2(2.0, 0.0);
    style.visuals.widgets.active.bg_stroke = Stroke::NONE;
    style.visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    style.visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    style.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
}
