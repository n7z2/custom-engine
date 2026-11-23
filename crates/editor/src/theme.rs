//! Editor look & feel: a dark, Unreal-like egui theme.

use bevy::prelude::*;
use bevy_egui::{
    egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle},
    EguiContexts,
};

pub const ACCENT: Color32 = Color32::from_rgb(38, 132, 255);
pub const PLAY: Color32 = Color32::from_rgb(70, 170, 90);
pub const STOP: Color32 = Color32::from_rgb(200, 70, 60);
pub const TEXT_DIM: Color32 = Color32::from_gray(140);

const BG_DARKEST: Color32 = Color32::from_gray(14);
const BG_PANEL: Color32 = Color32::from_gray(26);
const BG_WIDGET: Color32 = Color32::from_gray(40);
const BG_HOVER: Color32 = Color32::from_gray(54);
const BG_ACTIVE: Color32 = Color32::from_gray(66);
const BORDER: Color32 = Color32::from_gray(10);

/// Applies the theme once, as soon as the egui context exists.
pub fn apply_theme(mut contexts: EguiContexts, mut done: Local<bool>) {
    if *done {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG_PANEL;
    v.window_fill = BG_PANEL;
    v.extreme_bg_color = BG_DARKEST;
    v.faint_bg_color = Color32::from_gray(30);
    v.code_bg_color = BG_DARKEST;
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    v.window_corner_radius = CornerRadius::same(4);
    v.menu_corner_radius = CornerRadius::same(4);
    v.selection.bg_fill = ACCENT.gamma_multiply(0.55);
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.hyperlink_color = ACCENT;

    let radius = CornerRadius::same(3);
    v.widgets.noninteractive.bg_fill = BG_PANEL;
    v.widgets.noninteractive.weak_bg_fill = BG_PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_gray(38));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, Color32::from_gray(200));
    v.widgets.noninteractive.corner_radius = radius;

    v.widgets.inactive.bg_fill = BG_WIDGET;
    v.widgets.inactive.weak_bg_fill = BG_WIDGET;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, Color32::from_gray(215));
    v.widgets.inactive.corner_radius = radius;

    v.widgets.hovered.bg_fill = BG_HOVER;
    v.widgets.hovered.weak_bg_fill = BG_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.6));
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.hovered.corner_radius = radius;

    v.widgets.active.bg_fill = BG_ACTIVE;
    v.widgets.active.weak_bg_fill = BG_ACTIVE;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.active.corner_radius = radius;

    v.widgets.open = v.widgets.active;
    ctx.set_visuals(v);

    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 5.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.spacing.interact_size.y = 22.0;
        style.spacing.indent = 14.0;
        style.spacing.window_margin = egui::Margin::same(8);
        style.text_styles = [
            (TextStyle::Heading, FontId::new(15.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(13.5, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(13.5, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(11.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace)),
        ]
        .into();
    });

    *done = true;
}

/// A small-caps style panel title with a divider, like UE's panel tabs.
pub fn panel_title(ui: &mut egui::Ui, title: &str) {
    ui.add_space(2.0);
    ui.label(
        egui::RichText::new(title.to_uppercase())
            .size(11.5)
            .strong()
            .color(Color32::from_gray(185)),
    );
    ui.add_space(2.0);
    ui.separator();
}

/// A filled, coloured toolbar button.
pub fn tool_button(ui: &mut egui::Ui, text: &str, fill: Color32, enabled: bool) -> egui::Response {
    let button = egui::Button::new(egui::RichText::new(text).color(Color32::WHITE).strong())
        .fill(if enabled { fill } else { fill.gamma_multiply(0.35) })
        .min_size(egui::vec2(72.0, 26.0));
    ui.add_enabled(enabled, button)
}
