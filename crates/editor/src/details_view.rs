//! Details' view options, as Unreal 5.8's: the settings button (a gear) at the
//! right of the search box opens a dropdown of check boxes; here **Show Only
//! Modified Properties** (Unreal's "Displays only properties which have been
//! changed from their default"). With it on, a row is drawn only where its
//! value differs from its default (where its reset arrow shows), and a
//! section's title only where one of its rows is; a section without rows
//! (Animation's buttons) always shows.
//!
//! [`begin`] and [`end`] go around the drawing of Details' sections; each row
//! asks [`shows_row`] before it draws itself, and each section asks
//! [`section_shows`] before its title. A section is first run unseen, its rows
//! only counted, to know whether any of them shows. A row that was shown stays
//! while something is dragged or typed into, or a colour is being picked, so a
//! value dragged, typed or picked through its default doesn't vanish under the
//! mouse (a colour picker whose row isn't drawn would end as Cancel); it goes
//! when that ends, as one reset to its default does at once.

use std::collections::HashSet;

use bevy_egui::egui;

use crate::theme::{self, icons};

/// Kept in egui's memory between frames.
#[derive(Clone, Default)]
struct Filter {
    /// Show Only Modified Properties, while Details' sections are drawn.
    on: bool,
    /// The section being drawn.
    section: String,
    /// While a section is run unseen: how many of its rows would show, and how
    /// many it has.
    counting: Option<(usize, usize)>,
    /// The rows shown this frame and the last, as (section, name).
    shown: HashSet<(String, String)>,
    shown_before: HashSet<(String, String)>,
}

const STATE: &str = "details view filter";

fn with<R>(ctx: &egui::Context, f: impl FnOnce(&mut Filter) -> R) -> R {
    ctx.data_mut(|d| f(d.get_temp_mut_or_default::<Filter>(egui::Id::new(STATE))))
}

/// Before Details' sections are drawn: whether only rows that differ from
/// their default show.
pub fn begin(ctx: &egui::Context, only_modified: bool) {
    with(ctx, |f| {
        f.on = only_modified;
        f.shown_before = std::mem::take(&mut f.shown);
        f.section.clear();
        f.counting = None;
    });
}

/// After Details' sections: every row shows again (World Settings, a model's
/// part).
pub fn end(ctx: &egui::Context) {
    with(ctx, |f| {
        f.on = false;
        f.counting = None;
    });
}

/// Whether the section `title` is drawn: always, unless only modified rows
/// show; then only if one of its rows would, or it has none (its buttons
/// aren't settings), found by running `rows` unseen (nothing in it can be
/// clicked; its rows are only counted).
pub fn section_shows(ui: &mut egui::Ui, title: &str, rows: impl FnOnce(&mut egui::Ui)) -> bool {
    let on = with(ui.ctx(), |f| {
        f.section = title.to_owned();
        f.on
    });
    if !on {
        return true;
    }
    with(ui.ctx(), |f| f.counting = Some((0, 0)));
    let mut unseen = ui.new_child(egui::UiBuilder::new().id_salt(("details count", title)).invisible());
    rows(&mut unseen);
    with(ui.ctx(), |f| f.counting.take()).is_some_and(|(shown, rows)| shown > 0 || rows == 0)
}

/// Whether the row `name` is drawn, `modified` saying if its value differs
/// from its default (a row without a default counts as modified). While a
/// section is counted ([`section_shows`]) this counts it and gives false.
pub fn shows_row(ui: &egui::Ui, name: &str, modified: bool) -> bool {
    let ctx = ui.ctx();
    // Dragged, typed into or a colour being picked: a row stays until that ends.
    let busy = ctx.dragged_id().is_some() || ctx.memory(|m| m.focused().is_some()) || crate::colour_picker::is_open(ctx);
    with(ctx, |f| {
        if !f.on {
            return true;
        }
        let key = (f.section.clone(), name.to_owned());
        let shows = modified || (busy && f.shown_before.contains(&key));
        if let Some((count, rows)) = &mut f.counting {
            *count += shows as usize;
            *rows += 1;
            return false;
        }
        if shows {
            f.shown.insert(key);
        }
        shows
    })
}

/// Opens the settings dropdown, as a click on its button would, until a click
/// elsewhere (screenshots, `--details-settings`).
pub fn open_settings(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(forced_id(), true));
}

fn forced_id() -> egui::Id {
    egui::Id::new("details settings forced")
}

/// The settings button at the right of Details' search box, as Unreal's
/// (`Icons.Settings`), and its dropdown.
pub fn settings_button(ui: &mut egui::Ui, only_modified: &mut bool) {
    let icon = egui::RichText::new(icons::GEAR_SIX).size(16.0);
    let button = ui.menu_button(icon, |ui| {
        if options(ui, only_modified) {
            ui.close_menu();
        }
    });
    let button = button.response.on_hover_text("View Options");
    let forced = ui.data(|d| d.get_temp::<bool>(forced_id())).unwrap_or(false);
    if forced {
        // Under the button, kept on the panel.
        let shown = egui::Area::new(egui::Id::new("forced_details_settings"))
            .kind(egui::UiKind::Menu)
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(button.rect.right_bottom() + egui::vec2(0.0, 2.0))
            .show(ui.ctx(), |ui| egui::Frame::menu(ui.style()).show(ui, |ui| options(ui, only_modified)).inner);
        let clicked_away = ui.input(|i| i.pointer.any_pressed()) && !shown.response.hovered();
        if shown.inner || clicked_away {
            ui.data_mut(|d| d.remove::<bool>(forced_id()));
        }
    }
}

/// The dropdown's check boxes. Gives true if one was clicked (the menu closes,
/// as Unreal's).
fn options(ui: &mut egui::Ui, only_modified: &mut bool) -> bool {
    theme::menu_style(ui.style_mut());
    ui.set_min_width(230.0);
    ui.checkbox(only_modified, "Show Only Modified Properties")
        .on_hover_text("Displays only properties which have been changed from their default")
        .clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame of `draw` inside [`begin`] and [`end`].
    fn frame(ctx: &egui::Context, only_modified: bool, events: Vec<egui::Event>, mut draw: impl FnMut(&mut egui::Ui)) {
        let _ = ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| {
            begin(ctx, only_modified);
            egui::CentralPanel::default().show(ctx, |ui| draw(ui));
            end(ctx);
        });
    }

    #[test]
    fn only_modified_rows_show_and_only_sections_with_one() {
        let ctx = egui::Context::default();
        let mut seen = Vec::new();
        // Off: everything shows.
        frame(&ctx, false, vec![], |ui| {
            assert!(section_shows(ui, "Light", |_| panic!("not counted while it's off")));
            seen.push(shows_row(ui, "Brightness", false));
            seen.push(shows_row(ui, "Reach", true));
        });
        assert_eq!(seen, [true, true]);

        seen.clear();
        frame(&ctx, true, vec![], |ui| {
            // Counted unseen: the rows give false, the section knows how many show.
            let mut counted = Vec::new();
            assert!(section_shows(ui, "Light", |ui| {
                counted.push(shows_row(ui, "Brightness", false));
                counted.push(shows_row(ui, "Reach", true));
            }));
            assert_eq!(counted, [false, false]);
            assert!(!section_shows(ui, "Rendering", |ui| {
                shows_row(ui, "Hidden in game", false);
            }));
            assert!(section_shows(ui, "Animation", |_| {}), "no rows: only buttons, shown");
            // Drawn: only the modified row.
            assert!(section_shows(ui, "Light", |ui| {
                shows_row(ui, "Reach", true);
            }));
            seen.push(shows_row(ui, "Brightness", false));
            seen.push(shows_row(ui, "Reach", true));
        });
        assert_eq!(seen, [false, true]);

        // After `end`, rows elsewhere (World Settings) show.
        let mut after = false;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| after = shows_row(ui, "Fog", false));
        });
        assert!(after);
    }

    #[test]
    fn a_shown_row_stays_while_it_is_typed_into_and_goes_after() {
        let ctx = egui::Context::default();
        let typing = egui::Id::new("a box");
        // A frame with a text box, focused or not, and the row.
        let row = |focused: bool, modified: bool| {
            let mut shows = false;
            frame(&ctx, true, vec![], |ui| {
                let mut text = String::new();
                ui.add(egui::TextEdit::singleline(&mut text).id(typing));
                if focused {
                    ui.memory_mut(|m| m.request_focus(typing));
                } else {
                    ui.memory_mut(|m| m.surrender_focus(typing));
                }
                section_shows(ui, "Light", |_| {});
                shows = shows_row(ui, "Reach", modified);
            });
            shows
        };
        let mut seen = vec![row(false, true)];
        // Typed back to its default while the box has focus: still there.
        seen.extend([row(true, false), row(true, false)]);
        // The box left: gone.
        seen.extend([row(false, false), row(false, false)]);
        // Never shown since: not kept by typing.
        seen.push(row(true, false));
        assert_eq!(seen, [true, true, true, false, false, false]);
    }

    #[test]
    fn a_shown_colour_row_stays_while_its_colour_is_picked() {
        use crate::colour_picker::{self, ColourPick};
        let ctx = egui::Context::default();
        let row = |modified: bool| {
            let mut shows = false;
            frame(&ctx, true, vec![], |ui| {
                section_shows(ui, "Light", |_| {});
                shows = shows_row(ui, "Colour", modified);
            });
            shows
        };
        let mut seen = vec![row(true)];
        // Picked back to its default (Hex sRGB FFFFFF and Enter: no box has
        // the focus any more), the picker still open: the row and its swatch
        // stay, so the picker doesn't end as Cancel.
        let pick = ColourPick::new(egui::Id::new("light_colour"), &[1.0, 0.85, 0.6], false, egui::Pos2::ZERO);
        colour_picker::store(&ctx, Some(pick));
        seen.extend([row(false), row(false)]);
        // OK or Cancel: gone.
        colour_picker::store(&ctx, None);
        seen.push(row(false));
        assert_eq!(seen, [true, true, true, false]);
    }
}
