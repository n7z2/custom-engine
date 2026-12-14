//! The editor's layout, as Unreal's: every panel is a tab that can be dragged
//! into another tab stack, docked beside one, floated in its own window and
//! closed, and **Window** opens it again where it was. **Window > Load Layout >
//! Default Editor Layout** puts everything back.
//!
//! The layout is the user's own editor setting, kept like Unreal's
//! `EditorLayout.ini` in the project's `.editor/` folder (never in the level or
//! `project.ron`): read at start, written when it changes.
//!
//! The tabs are drawn by [`egui_dock`]; each tab's contents are the panel's own
//! system, run with the tab's `Ui` ([`ui_dock`]).

use std::{collections::BTreeMap, path::{Path, PathBuf}};

use bevy::{
    ecs::system::SystemState,
    prelude::*,
};
use bevy_egui::{egui, EguiContexts};
use egui_dock::{DockArea, DockState, Node, NodeIndex, Split, SurfaceIndex, TabIndex, TabViewer, Tree};
use serde::{Deserialize, Serialize};

use crate::{
    theme::{self, icons},
    ui::EditorState,
};

/// A panel of the editor, shown as a tab.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum EditorTab {
    Viewport,
    ContentBrowser,
    Details,
    Outliner,
    WorldSettings,
    Sequencer,
}

impl EditorTab {
    /// Every tab, in the order of the Window menu (Unreal's Level Editor list:
    /// Viewports, Content Browser, Details, Outliner, World Settings).
    pub const ALL: [Self; 6] = [
        Self::Viewport,
        Self::ContentBrowser,
        Self::Details,
        Self::Outliner,
        Self::WorldSettings,
        Self::Sequencer,
    ];

    /// Its name on the tab and in the Window menu, as Unreal's.
    pub fn title(self) -> &'static str {
        match self {
            Self::Viewport => "Viewport 1",
            Self::ContentBrowser => "Content Browser 1",
            Self::Details => "Details",
            Self::Outliner => "Outliner",
            Self::WorldSettings => "World Settings",
            Self::Sequencer => "Sequencer",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Viewport => icons::MONITOR,
            Self::ContentBrowser => icons::FOLDERS,
            Self::Details => icons::SLIDERS_HORIZONTAL,
            Self::Outliner => icons::TREE_STRUCTURE,
            Self::WorldSettings => icons::GLOBE_HEMISPHERE_WEST,
            Self::Sequencer => icons::FILM_STRIP,
        }
    }

    fn shortcut(self) -> &'static str {
        match self {
            Self::ContentBrowser => "Ctrl+Space",
            _ => "",
        }
    }

    /// The tab named `name`: its title ("World Settings", "Viewport 1"), or that
    /// without spaces or the number ("Viewport", "contentbrowser"), any case.
    pub fn from_name(name: &str) -> Option<Self> {
        let squash = |s: &str| s.chars().filter(|c| c.is_alphabetic()).collect::<String>().to_lowercase();
        let wanted = squash(name);
        Self::ALL.into_iter().find(|tab| squash(tab.title()) == wanted)
    }
}

/// Which side of the tabs it was beside a tab sat on.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
enum Side {
    Left,
    Right,
    Above,
    Below,
}

impl Side {
    fn split(self) -> Split {
        match self {
            Self::Left => Split::Left,
            Self::Right => Split::Right,
            Self::Above => Split::Above,
            Self::Below => Split::Below,
        }
    }
}

/// Where a closed tab goes back to when opened again: the place Unreal's tab
/// manager keeps for it.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
enum Home {
    /// In the same tab stack as these.
    With(Vec<EditorTab>),
    /// Split off beside the stacks holding these, on `side`; `fraction` is the
    /// share of the left or top part, as it was.
    Beside { tabs: Vec<EditorTab>, side: Side, fraction: f32 },
}

/// Where a floated tab's window appears when nothing says where.
const FLOAT_AT: egui::Pos2 = egui::pos2(480.0, 140.0);
const FLOAT_SIZE: egui::Vec2 = egui::vec2(380.0, 520.0);

/// The editor's tabs and where they are.
#[derive(Resource, Clone, Serialize, Deserialize)]
pub struct EditorLayout {
    dock: DockState<EditorTab>,
    /// For each tab, where it was last: where the Window menu opens it again.
    #[serde(default)]
    homes: BTreeMap<EditorTab, Home>,
}

impl Default for EditorLayout {
    /// Unreal's default layout: the viewport filling the left, the Outliner top
    /// right, Details below it with World Settings as a tab beside it; the
    /// Content Browser and Sequencer as tabs under the viewport.
    fn default() -> Self {
        let mut dock = DockState::new(vec![EditorTab::Viewport]);
        let tree = dock.main_surface_mut();
        let [viewport, right] = tree.split_right(NodeIndex::root(), 0.78, vec![EditorTab::Outliner]);
        tree.split_below(right, 0.38, vec![EditorTab::Details, EditorTab::WorldSettings]);
        tree.split_below(viewport, 0.7, vec![EditorTab::ContentBrowser, EditorTab::Sequencer]);
        // Nothing is focused until clicked.
        let mut layout = Self { dock, homes: BTreeMap::new() };
        layout.remember_homes();
        layout
    }
}

impl EditorLayout {
    /// The user's layout file for this project (Unreal: `EditorLayout.ini`).
    pub fn file() -> PathBuf {
        crate::ui::editor_dir().join("EditorLayout.ron")
    }

    /// The layout saved in `path`, if it's there and makes sense.
    pub fn load(path: &Path) -> Option<Self> {
        Self::from_ron(&std::fs::read_to_string(path).ok()?)
    }

    pub fn from_ron(text: &str) -> Option<Self> {
        let mut layout: Self = ron::from_str(text).ok()?;
        // Each tab at most once, else it isn't ours.
        let mut seen = Vec::new();
        for (_, tab) in layout.dock.iter_all_tabs() {
            if seen.contains(tab) {
                return None;
            }
            seen.push(*tab);
        }
        layout.remember_homes();
        Some(layout)
    }

    pub fn to_ron(&self) -> String {
        ron::ser::to_string(self).unwrap_or_default()
    }

    #[cfg(test)]
    pub fn is_open(&self, tab: EditorTab) -> bool {
        self.dock.find_tab(&tab).is_some()
    }

    /// The tabs in the layout, in no order.
    #[cfg(test)]
    pub fn open_tabs(&self) -> Vec<EditorTab> {
        self.dock.iter_all_tabs().map(|(_, tab)| *tab).collect()
    }

    /// Whether `tab` is shown: open and the one in front in its stack.
    pub fn is_in_front(&self, tab: EditorTab) -> bool {
        let Some((surface, node, index)) = self.dock.find_tab(&tab) else { return false };
        match &self.dock[surface][node] {
            Node::Leaf { active, .. } => *active == index,
            _ => false,
        }
    }

    /// Whether `tab` is in its own floating window.
    #[cfg(test)]
    pub fn is_floating(&self, tab: EditorTab) -> bool {
        self.dock.find_tab(&tab).is_some_and(|(surface, ..)| !surface.is_main())
    }

    /// The tabs in the same stack as `tab`, itself included.
    pub fn stack_of(&self, tab: EditorTab) -> Vec<EditorTab> {
        let Some((surface, node, _)) = self.dock.find_tab(&tab) else { return Vec::new() };
        self.dock[surface][node].tabs().map(<[EditorTab]>::to_vec).unwrap_or_default()
    }

    /// Shows `tab`, as Unreal's Window menu does: brought to the front if it's
    /// open; else back where it was when it closed (in its old stack, or split
    /// off beside the panels it was next to); else in a window of its own.
    pub fn open(&mut self, tab: EditorTab) {
        if let Some((surface, node, index)) = self.dock.find_tab(&tab) {
            self.bring_to_front(surface, node, index);
            return;
        }
        let home = self.homes.get(&tab).cloned().or_else(|| Self::default().homes.get(&tab).cloned());
        let placed = match home {
            Some(Home::With(tabs)) => self.put_with(tab, &tabs),
            Some(Home::Beside { tabs, side, fraction }) => self.put_beside(tab, &tabs, side, fraction),
            None => false,
        };
        if placed {
            return;
        }
        if self.dock.main_surface().is_empty() {
            self.dock.push_to_first_leaf(tab);
        } else {
            self.float_new(tab, FLOAT_AT);
        }
    }

    /// Takes `tab` out of the layout; the Window menu opens it again.
    pub fn close(&mut self, tab: EditorTab) {
        self.remember_homes();
        if let Some(found) = self.dock.find_tab(&tab) {
            self.dock.remove_tab(found);
        }
    }

    /// Closes `tab` if it's in front, else shows it (Ctrl+Space for the
    /// Content Browser).
    pub fn toggle(&mut self, tab: EditorTab) {
        if self.is_in_front(tab) {
            self.close(tab);
        } else {
            self.open(tab);
        }
    }

    /// Moves `tab` into a window of its own (as dragging it out of its stack).
    pub fn float(&mut self, tab: EditorTab) {
        self.remember_homes();
        if let Some(found) = self.dock.find_tab(&tab) {
            if self.stack_of(tab).len() == 1 && !found.0.is_main() {
                return; // already alone in a window
            }
            self.dock.remove_tab(found);
        }
        self.float_new(tab, FLOAT_AT);
    }

    fn float_new(&mut self, tab: EditorTab, at: egui::Pos2) {
        // Each new window a little lower and right than the last.
        let windows = self.dock.iter_surfaces().filter(|s| matches!(s, egui_dock::Surface::Window(..))).count();
        let at = at + egui::vec2(32.0, 32.0) * windows as f32;
        let surface = self.dock.add_window(vec![tab]);
        if let Some(window) = self.dock.get_window_state_mut(surface) {
            window.set_position(at).set_size(FLOAT_SIZE);
        }
    }

    fn bring_to_front(&mut self, surface: SurfaceIndex, node: NodeIndex, index: TabIndex) {
        self.dock.set_active_tab((surface, node, index));
        self.dock.set_focused_node_and_surface((surface, node));
    }

    fn put_with(&mut self, tab: EditorTab, with: &[EditorTab]) -> bool {
        let Some((surface, node, _)) = with.iter().find_map(|t| self.dock.find_tab(t)) else { return false };
        let tree = &mut self.dock[surface];
        tree[node].append_tab(tab);
        let index = TabIndex(tree[node].tabs_count() - 1);
        self.bring_to_front(surface, node, index);
        true
    }

    fn put_beside(&mut self, tab: EditorTab, beside: &[EditorTab], side: Side, fraction: f32) -> bool {
        let Some((surface, mut node, _)) = beside.iter().find_map(|t| self.dock.find_tab(t)) else { return false };
        let tree = &self.dock[surface];
        // The biggest part of the tree that holds only those tabs: what was
        // beside it before it closed.
        while let Some(parent) = node.parent() {
            if subtree_tabs(tree, parent).iter().all(|t| beside.contains(t)) {
                node = parent;
            } else {
                break;
            }
        }
        let [_, new] = self.dock.split((surface, node), side.split(), 0.5, Node::leaf(tab));
        if let Node::Horizontal { fraction: f, .. } | Node::Vertical { fraction: f, .. } = &mut self.dock[surface][node] {
            *f = fraction.clamp(0.05, 0.95);
        }
        self.bring_to_front(surface, new, TabIndex(0));
        true
    }

    /// Notes where every open tab is, for opening it there again after it closes.
    pub fn remember_homes(&mut self) {
        let mut found = Vec::new();
        for surface in self.dock.iter_surfaces() {
            let Some(tree) = surface.node_tree() else { continue };
            for (i, node) in tree.iter().enumerate() {
                let Some(tabs) = node.tabs() else { continue };
                for tab in tabs {
                    let others: Vec<EditorTab> = tabs.iter().copied().filter(|t| t != tab).collect();
                    if !others.is_empty() {
                        found.push((*tab, Home::With(others)));
                    } else if let Some(home) = beside_home(tree, NodeIndex(i)) {
                        found.push((*tab, home));
                    }
                }
            }
        }
        self.homes.extend(found);
    }
}

/// Where a tab alone in its stack sits: beside the other half of the split above it.
fn beside_home(tree: &Tree<EditorTab>, node: NodeIndex) -> Option<Home> {
    let parent = node.parent()?;
    let (fraction, across) = match &tree[parent] {
        Node::Horizontal { fraction, .. } => (*fraction, true),
        Node::Vertical { fraction, .. } => (*fraction, false),
        _ => return None,
    };
    let (other, side) = match (node.is_left(), across) {
        (true, true) => (parent.right(), Side::Left),
        (false, true) => (parent.left(), Side::Right),
        (true, false) => (parent.right(), Side::Above),
        (false, false) => (parent.left(), Side::Below),
    };
    let tabs = subtree_tabs(tree, other);
    (!tabs.is_empty()).then_some(Home::Beside { tabs, side, fraction })
}

/// Every tab in the part of `tree` under `node`.
fn subtree_tabs(tree: &Tree<EditorTab>, node: NodeIndex) -> Vec<EditorTab> {
    let Some(here) = tree.iter().nth(node.0) else { return Vec::new() };
    match here {
        Node::Leaf { tabs, .. } => tabs.clone(),
        Node::Horizontal { .. } | Node::Vertical { .. } => {
            let mut tabs = subtree_tabs(tree, node.left());
            tabs.extend(subtree_tabs(tree, node.right()));
            tabs
        }
        Node::Empty => Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// The Window menu
// ---------------------------------------------------------------------------

/// The Window menu, as Unreal's: every panel (open or not, opening it shows
/// it), then Load Layout.
pub fn window_menu(ui: &mut egui::Ui, layout: &mut EditorLayout) {
    ui.set_min_width(230.0);
    heading(ui, "LEVEL EDITOR");
    for tab in EditorTab::ALL {
        if theme::menu_row(ui, tab.icon(), tab.title(), tab.shortcut(), true).clicked() {
            layout.open(tab);
        }
    }
    ui.separator();
    heading(ui, "LAYOUT");
    ui.menu_button(format!("{}   Load Layout", icons::LAYOUT), |ui| {
        if theme::menu_row(ui, "", "Default Editor Layout", "", true).clicked() {
            *layout = EditorLayout::default();
        }
    });
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).small().strong().color(theme::TEXT_DIM));
}

// ---------------------------------------------------------------------------
// Drawing the tabs
// ---------------------------------------------------------------------------

/// Draws every open tab where the layout puts it.
pub fn ui_dock(world: &mut World, contexts: &mut SystemState<EguiContexts>) {
    let Some(ctx) = contexts.get_mut(world).try_ctx_mut().cloned() else { return };
    // Drop what was despawned from the selection, whichever panels are open.
    let all = world.resource::<EditorState>().selected.all().to_vec();
    let alive: Vec<Entity> = all.iter().copied().filter(|e| world.get_entity(*e).is_ok()).collect();
    let mut state = world.resource_mut::<EditorState>();
    if alive != all {
        state.selected.set(alive);
    }
    let asked = state.open_tab.take();
    state.viewport_hovered = false;

    world.resource_scope(|world, mut layout: Mut<EditorLayout>| {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Space)) {
            layout.toggle(EditorTab::ContentBrowser);
        }
        if let Some(tab) = asked {
            layout.open(tab);
        }
        layout.remember_homes();
        // Our words, set each frame: a saved layout carries egui_dock's own.
        set_tab_menu_words(&mut layout.bypass_change_detection().dock);
        let mut tabs = Tabs { world, shown: Vec::new() };
        DockArea::new(&mut layout.bypass_change_detection().dock)
            .id(egui::Id::new("editor_dock"))
            .style(dock_style(&ctx.style()))
            .show_close_buttons(true)
            .show_add_buttons(false)
            .tab_context_menus(true)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show(&ctx, &mut tabs);
        let shown = tabs.shown;
        after_tabs(world, &shown);
    });
}

/// The tab's right-click menu: Close Tab as Unreal's, and Undock (egui_dock's
/// "Eject" means something else in Unreal: F8 while playing).
fn set_tab_menu_words(dock: &mut DockState<EditorTab>) {
    let words = &mut dock.translations.tab_context_menu;
    if words.close_button != "Close Tab" || words.eject_button != "Undock" {
        words.close_button = "Close Tab".into();
        words.eject_button = "Undock".into();
    }
}

/// What a panel that wasn't drawn this frame mustn't keep: the Content
/// Browser's keys, and the viewport's mouse position (else a click in another
/// panel would press the game widget last under the mouse in the viewport).
fn after_tabs(world: &mut World, shown: &[EditorTab]) {
    if !shown.contains(&EditorTab::ContentBrowser) {
        world.resource_mut::<EditorState>().content.lose_keys();
    }
    if !shown.contains(&EditorTab::Viewport) {
        if let Some(mut cursor) = world.get_resource_mut::<ps2_engine::widget::PictureCursor>() {
            cursor.set_if_neq(ps2_engine::widget::PictureCursor::At(None));
        }
    }
}

/// Runs a panel's system in a tab.
struct Tabs<'w> {
    world: &'w mut World,
    /// The tabs drawn this frame.
    shown: Vec<EditorTab>,
}

/// Runs a panel's system (`fn(InMut<egui::Ui>, ...)`) with the tab's `Ui`.
macro_rules! run_panel {
    ($world:expr, $ui:expr, $system:path) => {
        if let Err(e) = $world.run_system_cached_with($system, $ui) {
            warn_once!("A panel couldn't be drawn: {e}");
        }
    };
}

impl TabViewer for Tabs<'_> {
    type Tab = EditorTab;

    fn title(&mut self, tab: &mut EditorTab) -> egui::WidgetText {
        format!("{}  {}", tab.icon(), tab.title()).into()
    }

    fn id(&mut self, tab: &mut EditorTab) -> egui::Id {
        egui::Id::new(("editor_tab", *tab))
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut EditorTab) {
        self.shown.push(*tab);
        match tab {
            EditorTab::Viewport => {
                run_panel!(self.world, ui, crate::viewport::ui_viewport_toolbar);
                run_panel!(self.world, ui, crate::ui::ui_viewport);
            }
            EditorTab::Outliner => run_panel!(self.world, ui, crate::outliner::ui_outliner),
            EditorTab::Details => crate::details::details_tab(ui, self.world),
            EditorTab::WorldSettings => crate::details::world_settings_tab(ui, self.world),
            EditorTab::ContentBrowser => run_panel!(self.world, ui, crate::ui::ui_content_browser),
            EditorTab::Sequencer => run_panel!(self.world, ui, crate::ui::ui_sequencer),
        }
    }

    fn scroll_bars(&self, _tab: &EditorTab) -> [bool; 2] {
        [false, false] // the panels scroll by themselves
    }

    fn tab_style_override(&self, tab: &EditorTab, global: &egui_dock::TabStyle) -> Option<egui_dock::TabStyle> {
        // The picture goes to the tab's edges.
        (*tab == EditorTab::Viewport).then(|| {
            let mut style = global.clone();
            style.tab_body.inner_margin = egui::Margin::ZERO;
            style
        })
    }
}

/// The tabs' look: dark gaps between panels, the tab in front the colour of
/// its panel, the others darker, as Unreal's.
fn dock_style(egui_style: &egui::Style) -> egui_dock::Style {
    let mut style = egui_dock::Style::from_egui(egui_style);
    let panel = egui_style.visuals.panel_fill;
    style.dock_area_padding = None;
    style.main_surface_border_stroke = egui::Stroke::NONE;
    style.separator.width = 3.0;
    style.separator.color_idle = theme::BG_DARKEST;
    style.separator.color_hovered = theme::BG_HOVER;
    style.separator.color_dragged = theme::ACCENT;
    style.tab_bar.bg_fill = theme::BG_DARKEST;
    style.tab_bar.height = 26.0;
    style.tab_bar.hline_color = egui::Color32::TRANSPARENT;
    style.tab_bar.corner_radius = egui::CornerRadius::ZERO;
    let tab = |bg: egui::Color32, text: egui::Color32| egui_dock::TabInteractionStyle {
        outline_color: egui::Color32::TRANSPARENT,
        corner_radius: egui::CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 },
        bg_fill: bg,
        text_color: text,
    };
    style.tab.active = tab(panel, theme::TEXT);
    style.tab.focused = tab(panel, egui::Color32::WHITE);
    style.tab.hovered = tab(theme::BG_BAR, egui::Color32::WHITE);
    style.tab.inactive = tab(theme::BG_BAR, theme::TEXT_DIM);
    style.tab.active_with_kb_focus = style.tab.active.clone();
    style.tab.focused_with_kb_focus = style.tab.focused.clone();
    style.tab.inactive_with_kb_focus = style.tab.inactive.clone();
    style.tab.hline_below_active_tab_name = false;
    style.tab.tab_body.bg_fill = panel;
    style.tab.tab_body.stroke = egui::Stroke::NONE;
    style.tab.tab_body.corner_radius = egui::CornerRadius::ZERO;
    style.tab.tab_body.inner_margin = egui::Margin::symmetric(6, 4);
    style.buttons.close_tab_bg_fill = theme::BG_HOVER;
    style.buttons.close_tab_color = theme::TEXT_DIM;
    style.buttons.close_tab_active_color = egui::Color32::WHITE;
    style.overlay.selection_color = theme::ACCENT.gamma_multiply(0.35);
    style.overlay.button_color = theme::TEXT_DIM;
    style
}

// ---------------------------------------------------------------------------
// Keeping it between sessions
// ---------------------------------------------------------------------------

/// Screenshot runs (`--ui-screenshot`, `--screenshot`) start from the default
/// layout and keep nothing, so pictures don't depend on the user's layout or
/// change it.
fn is_screenshot_run() -> bool {
    std::env::args().any(|a| a == "--ui-screenshot" || a == "--screenshot")
}

/// The user's layout, or Unreal's default.
pub fn startup_layout() -> EditorLayout {
    if is_screenshot_run() {
        return EditorLayout::default();
    }
    EditorLayout::load(&EditorLayout::file()).unwrap_or_default()
}

/// Writes the layout to the user's file when it has changed (looked at twice a second).
pub fn save_layout(layout: Res<EditorLayout>, mut frames: Local<u32>, mut written: Local<Option<String>>) {
    *frames += 1;
    if *frames % 30 != 0 || is_screenshot_run() {
        return;
    }
    let text = layout.to_ron();
    let file = EditorLayout::file();
    let last = written.get_or_insert_with(|| std::fs::read_to_string(&file).unwrap_or_default());
    if *last == text {
        return;
    }
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match std::fs::write(&file, &text) {
        Ok(()) => *last = text,
        Err(e) => warn_once!("Can't save the editor layout to {}: {e}", file.display()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn where_is(layout: &EditorLayout, tab: EditorTab) -> Option<(SurfaceIndex, NodeIndex)> {
        layout.dock.find_tab(&tab).map(|(s, n, _)| (s, n))
    }

    #[test]
    fn default_layout_is_unreals() {
        let layout = EditorLayout::default();
        for tab in EditorTab::ALL {
            assert!(layout.is_open(tab), "{tab:?} open");
            assert!(!layout.is_floating(tab), "{tab:?} docked");
        }
        assert_eq!(layout.open_tabs().len(), EditorTab::ALL.len(), "each tab once");
        // World Settings is a tab beside Details, Details in front.
        assert_eq!(layout.stack_of(EditorTab::Details), vec![EditorTab::Details, EditorTab::WorldSettings]);
        assert!(layout.is_in_front(EditorTab::Details));
        assert!(!layout.is_in_front(EditorTab::WorldSettings));
        // The Outliner is above Details, on the right of the viewport.
        let tree = layout.dock.main_surface();
        let (_, outliner) = where_is(&layout, EditorTab::Outliner).unwrap();
        let (_, details) = where_is(&layout, EditorTab::Details).unwrap();
        let (_, viewport) = where_is(&layout, EditorTab::Viewport).unwrap();
        assert_eq!(outliner.parent(), details.parent());
        assert!(outliner.is_left() && matches!(tree[outliner.parent().unwrap()], Node::Vertical { .. }));
        let right = outliner.parent().unwrap();
        assert!(right.is_right() && matches!(tree[right.parent().unwrap()], Node::Horizontal { .. }));
        assert!(!viewport.is_right(), "the viewport is on the left");
        assert_eq!(layout.stack_of(EditorTab::ContentBrowser), vec![EditorTab::ContentBrowser, EditorTab::Sequencer]);
    }

    #[test]
    fn closing_and_opening_a_tab_puts_it_back_in_its_stack() {
        let mut layout = EditorLayout::default();
        layout.close(EditorTab::WorldSettings);
        assert!(!layout.is_open(EditorTab::WorldSettings));
        assert_eq!(layout.stack_of(EditorTab::Details), vec![EditorTab::Details]);
        layout.open(EditorTab::WorldSettings);
        assert_eq!(layout.stack_of(EditorTab::Details), vec![EditorTab::Details, EditorTab::WorldSettings]);
        assert!(layout.is_in_front(EditorTab::WorldSettings), "opened in front");
        assert!(!layout.is_floating(EditorTab::WorldSettings));
    }

    #[test]
    fn a_tab_alone_in_its_stack_goes_back_beside_its_neighbours() {
        let mut layout = EditorLayout::default();
        let before = where_is(&layout, EditorTab::Outliner);
        layout.close(EditorTab::Outliner);
        assert!(!layout.is_open(EditorTab::Outliner));
        // Details takes the whole right column meanwhile.
        let (_, details) = where_is(&layout, EditorTab::Details).unwrap();
        assert!(details.is_right());
        layout.open(EditorTab::Outliner);
        assert_eq!(where_is(&layout, EditorTab::Outliner), before, "top right again");
        let (_, details) = where_is(&layout, EditorTab::Details).unwrap();
        let (_, outliner) = where_is(&layout, EditorTab::Outliner).unwrap();
        assert_eq!(outliner.parent(), details.parent());
        match layout.dock.main_surface()[outliner.parent().unwrap()] {
            Node::Vertical { fraction, .. } => assert!((fraction - 0.38).abs() < 1e-4, "same size: {fraction}"),
            _ => panic!("Outliner above Details"),
        }
    }

    #[test]
    fn a_tab_with_nowhere_to_go_floats() {
        let mut layout = EditorLayout::default();
        layout.close(EditorTab::ContentBrowser);
        layout.close(EditorTab::Sequencer);
        // Last alone under the viewport: back there, not floating.
        layout.open(EditorTab::Sequencer);
        assert!(layout.is_open(EditorTab::Sequencer));
        assert!(!layout.is_floating(EditorTab::Sequencer), "under the viewport again");
        let (_, sequencer) = where_is(&layout, EditorTab::Sequencer).unwrap();
        let (_, viewport) = where_is(&layout, EditorTab::Viewport).unwrap();
        assert_eq!(sequencer.parent(), viewport.parent());
        // With only a closed tab to go back to: a window of its own, as Unreal's.
        layout.close(EditorTab::Sequencer);
        layout.homes.insert(EditorTab::Sequencer, Home::With(vec![EditorTab::ContentBrowser]));
        layout.open(EditorTab::Sequencer);
        assert!(layout.is_floating(EditorTab::Sequencer), "a window of its own");
    }

    #[test]
    fn opening_an_open_tab_brings_it_to_the_front() {
        let mut layout = EditorLayout::default();
        layout.open(EditorTab::WorldSettings);
        assert!(layout.is_in_front(EditorTab::WorldSettings));
        assert!(!layout.is_in_front(EditorTab::Details));
        assert_eq!(layout.open_tabs().len(), EditorTab::ALL.len(), "not opened twice");
    }

    #[test]
    fn floating_a_tab_and_loading_the_default_layout() {
        let mut layout = EditorLayout::default();
        layout.float(EditorTab::Details);
        assert!(layout.is_floating(EditorTab::Details));
        assert_eq!(layout.stack_of(EditorTab::Details), vec![EditorTab::Details]);
        assert_eq!(layout.stack_of(EditorTab::WorldSettings), vec![EditorTab::WorldSettings]);
        // Closed from its window and opened again: back with World Settings.
        layout.close(EditorTab::Details);
        layout.homes.remove(&EditorTab::Details);
        layout.open(EditorTab::Details);
        assert!(!layout.is_floating(EditorTab::Details));
        assert_eq!(layout.stack_of(EditorTab::Details), vec![EditorTab::WorldSettings, EditorTab::Details]);
        let layout = EditorLayout::default();
        assert!(!layout.is_floating(EditorTab::Details));
    }

    #[test]
    fn ctrl_space_toggles_the_content_browser() {
        let mut layout = EditorLayout::default();
        layout.toggle(EditorTab::ContentBrowser);
        assert!(!layout.is_open(EditorTab::ContentBrowser));
        layout.toggle(EditorTab::ContentBrowser);
        assert!(layout.is_in_front(EditorTab::ContentBrowser));
        // Behind the Sequencer it comes to the front rather than closing.
        layout.open(EditorTab::Sequencer);
        layout.toggle(EditorTab::ContentBrowser);
        assert!(layout.is_in_front(EditorTab::ContentBrowser));
    }

    #[test]
    fn the_layout_is_saved_and_restored() {
        let mut layout = EditorLayout::default();
        layout.close(EditorTab::Sequencer);
        layout.float(EditorTab::WorldSettings);
        layout.remember_homes(); // as every frame
        let text = layout.to_ron();
        let back = EditorLayout::from_ron(&text).expect("reads back");
        assert!(!back.is_open(EditorTab::Sequencer));
        assert!(back.is_floating(EditorTab::WorldSettings));
        assert_eq!(back.to_ron(), text);
        // Where a closed tab goes is kept too.
        let mut back = back;
        back.open(EditorTab::Sequencer);
        assert_eq!(back.stack_of(EditorTab::Sequencer), vec![EditorTab::ContentBrowser, EditorTab::Sequencer]);
        // A broken file, or one with a tab twice, isn't used.
        assert!(EditorLayout::from_ron("not a layout").is_none());
        let doubled = EditorLayout {
            dock: DockState::new(vec![EditorTab::Viewport, EditorTab::Viewport]),
            homes: BTreeMap::new(),
        };
        assert!(EditorLayout::from_ron(&doubled.to_ron()).is_none());
    }

    #[test]
    fn a_hidden_viewport_lets_go_of_the_mouse() {
        use ps2_engine::widget::PictureCursor;
        let mut world = World::new();
        world.init_resource::<EditorState>();
        world.insert_resource(PictureCursor::At(Some(Vec2::new(100.0, 80.0))));
        after_tabs(&mut world, &[EditorTab::Viewport, EditorTab::Outliner]);
        assert_eq!(*world.resource::<PictureCursor>(), PictureCursor::At(Some(Vec2::new(100.0, 80.0))));
        after_tabs(&mut world, &[EditorTab::Outliner, EditorTab::Details]);
        assert_eq!(*world.resource::<PictureCursor>(), PictureCursor::At(None), "closed or behind another tab");
    }

    #[test]
    fn the_tab_menu_says_close_tab_and_undock_even_from_an_old_file() {
        let mut layout = EditorLayout::from_ron(&EditorLayout::default().to_ron()).unwrap();
        assert_eq!(layout.dock.translations.tab_context_menu.eject_button, "Eject", "egui_dock's, saved");
        set_tab_menu_words(&mut layout.dock);
        assert_eq!(layout.dock.translations.tab_context_menu.close_button, "Close Tab");
        assert_eq!(layout.dock.translations.tab_context_menu.eject_button, "Undock");
    }

    #[test]
    fn tabs_are_found_by_name() {
        assert_eq!(EditorTab::from_name("World Settings"), Some(EditorTab::WorldSettings));
        assert_eq!(EditorTab::from_name("viewport"), Some(EditorTab::Viewport));
        assert_eq!(EditorTab::from_name("Content Browser 1"), Some(EditorTab::ContentBrowser));
        assert_eq!(EditorTab::from_name("Nothing"), None);
    }

    /// What the Window menu shows, and what clicking a line does.
    struct MenuTest {
        ctx: egui::Context,
        time: f64,
    }

    impl MenuTest {
        fn frame(&mut self, layout: &mut EditorLayout, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
            self.time += 0.01;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 600.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let output = self.ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| window_menu(ui, layout));
            });
            let texts = output.shapes.iter().filter_map(|shape| match &shape.shape {
                egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.pos + t.galley.size() / 2.0)),
                _ => None,
            });
            texts.collect()
        }

        fn click(&mut self, layout: &mut EditorLayout, at: egui::Pos2) {
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            self.frame(layout, vec![egui::Event::PointerMoved(at)]);
            self.frame(layout, vec![button(true)]);
            self.frame(layout, vec![button(false)]);
        }
    }

    #[test]
    fn the_window_menu_lists_every_tab_and_opens_it() {
        let mut layout = EditorLayout::default();
        let mut test = MenuTest { ctx: egui::Context::default(), time: 0.0 };
        let texts = test.frame(&mut layout, vec![]);
        let texts = test.frame(&mut layout, vec![]).into_iter().chain(texts).collect::<Vec<_>>();
        for tab in EditorTab::ALL {
            assert!(texts.iter().any(|(t, _)| t == tab.title()), "{} in the Window menu", tab.title());
        }
        assert!(texts.iter().any(|(t, _)| t.contains("Load Layout")));

        // A closed tab is still listed, and clicking it opens it.
        layout.close(EditorTab::Outliner);
        let texts = test.frame(&mut layout, vec![]);
        let (_, at) = texts.iter().find(|(t, _)| t == "Outliner").expect("listed while closed").clone();
        test.click(&mut layout, at);
        assert!(layout.is_open(EditorTab::Outliner));
    }
}
