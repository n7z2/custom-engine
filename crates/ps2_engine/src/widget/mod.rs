//! Widgets: a game's own interface, made of building blocks and kept in a
//! `.widget.ron` file, like an Unreal Widget Blueprint. Panels hold other
//! elements (canvas, boxes, overlay); elements show something (text, image,
//! border, progress bar).
//!
//! Put [`ShownWidget`] on an entity to draw a widget over a camera's picture.
//! Sizes are in pixels of a picture [`Widget::design_height`] lines high, and
//! grow or shrink with the real picture, so a widget made for the player's view
//! still reads on a small security camera.

mod build;
#[cfg(test)]
mod tests;

use std::path::Path;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub use build::{build_widget, Outline, ShownWidget, WidgetPart, WidgetRoot};

/// Files end in `.widget.ron`.
pub const WIDGET_EXTENSION: &str = "widget.ron";

pub struct WidgetPlugin;

impl Plugin for WidgetPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, build::show_widgets.before(bevy::ui::UiSystem::Prepare));
    }
}

/// A whole widget: one element, usually a canvas, and what it holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Widget {
    /// Sizes are in pixels of a picture this many lines high.
    pub design_height: f32,
    /// Always fills the picture.
    pub root: Element,
}

impl Default for Widget {
    fn default() -> Self {
        Self { design_height: 480.0, root: Element::new("Root", ElementKind::Canvas) }
    }
}

impl Widget {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::from_ron(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn from_ron(text: &str) -> Result<Self, String> {
        ron::from_str(text).map_err(|e| e.to_string())
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let config = ron::ser::PrettyConfig::default().struct_names(false);
        let text = ron::ser::to_string_pretty(self, config).map_err(|e| e.to_string())?;
        crate::level::write_safely(path, &text)
    }

    /// Picture pixels per design pixel, for a picture `height` lines high.
    pub fn scale(&self, height: u32) -> f32 {
        height as f32 / self.design_height.max(1.0)
    }
}

/// One building block, with where it goes and what it holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Element {
    /// To find it from code: "Clock", "RecDot".
    pub name: String,
    pub kind: ElementKind,
    pub layout: Layout,
    pub visible: bool,
    pub children: Vec<Element>,
}

impl Default for Element {
    fn default() -> Self {
        Self { name: String::new(), kind: ElementKind::Canvas, layout: Layout::default(), visible: true, children: vec![] }
    }
}

impl Element {
    pub fn new(name: &str, kind: ElementKind) -> Self {
        Self { name: name.into(), kind, ..default() }
    }

    pub fn with_layout(mut self, layout: Layout) -> Self {
        self.layout = layout;
        self
    }

    pub fn with_children(mut self, children: impl IntoIterator<Item = Element>) -> Self {
        self.children.extend(children);
        self
    }

    /// This element and everything inside it.
    pub fn count(&self) -> usize {
        1 + self.children.iter().map(Element::count).sum::<usize>()
    }
}

/// A colour as red, green, blue, alpha in sRGB, 0 to 1.
pub type Rgba = [f32; 4];

pub(crate) fn colour(c: Rgba) -> Color {
    Color::srgba(c[0], c[1], c[2], c[3])
}

/// What an element is. Panels lay out their children; the others show something
/// (a border or progress bar may still hold children).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ElementKind {
    /// Children placed freely, each by its anchor and offset (`UCanvasPanel`).
    Canvas,
    /// Children side by side, `gap` pixels apart (`UHorizontalBox`).
    HorizontalBox { gap: f32 },
    /// Children one under the other (`UVerticalBox`).
    VerticalBox { gap: f32 },
    /// Children on top of each other, the last on top (`UOverlay`).
    Overlay,
    /// Writing (`UTextBlock`).
    Text(TextLook),
    /// A picture from `assets/`, tinted; without a path, a plain block of the tint
    /// (`UImage`).
    Image {
        #[serde(default)]
        path: String,
        #[serde(default = "white")]
        tint: Rgba,
    },
    /// A box with a background, an edge and round corners; its children sit on
    /// top of each other inside it (`UBorder`).
    Border {
        #[serde(default)]
        background: Rgba,
        #[serde(default = "white")]
        edge: Rgba,
        #[serde(default)]
        edge_width: f32,
        #[serde(default)]
        corners: f32,
    },
    /// Empty space of its size (`USpacer`).
    Spacer,
    /// A bar filled from the left, `value` from 0 to 1 (`UProgressBar`).
    ProgressBar {
        #[serde(default)]
        value: f32,
        #[serde(default = "white")]
        fill: Rgba,
        #[serde(default)]
        background: Rgba,
    },
}

fn white() -> Rgba {
    [1.0; 4]
}

/// How writing looks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextLook {
    pub text: String,
    /// Height in design pixels.
    pub size: f32,
    pub colour: Rgba,
    /// A font in `assets/` (`.ttf` or `.otf`), such as a pixel font. Empty for the
    /// engine's own.
    pub font: String,
    /// A one pixel edge around the letters, of this colour.
    pub outline: Option<Rgba>,
    pub shadow: Option<Shadow>,
}

impl Default for TextLook {
    fn default() -> Self {
        Self { text: String::new(), size: 16.0, colour: white(), font: String::new(), outline: None, shadow: None }
    }
}

impl TextLook {
    pub fn new(text: &str) -> Self {
        Self { text: text.into(), ..default() }
    }
}

/// A copy of the writing behind it, moved by `offset` design pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shadow {
    pub offset: [f32; 2],
    pub colour: Rgba,
}

impl Default for Shadow {
    fn default() -> Self {
        Self { offset: [1.0, 1.0], colour: [0.0, 0.0, 0.0, 0.8] }
    }
}

/// Where an element goes in its panel, and its size. In design pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    /// In a canvas: which point of the canvas it's placed from.
    pub anchor: Anchor,
    /// In a canvas: moved from its anchor, x to the right and y down.
    pub offset: [f32; 2],
    pub width: Length,
    pub height: Length,
    /// Smallest and largest size, 0 for no limit.
    pub min: [f32; 2],
    pub max: [f32; 2],
    /// Space inside its edges, around what it holds: left, top, right, bottom.
    pub padding: [f32; 4],
    /// In a box, overlay or border: where it sits in its slot.
    pub align_h: Align,
    pub align_v: Align,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            anchor: Anchor::TopLeft,
            offset: [0.0; 2],
            width: Length::Content,
            height: Length::Content,
            min: [0.0; 2],
            max: [0.0; 2],
            padding: [0.0; 4],
            align_h: Align::Start,
            align_v: Align::Start,
        }
    }
}

impl Layout {
    pub fn at(anchor: Anchor, offset: [f32; 2]) -> Self {
        Self { anchor, offset, ..default() }
    }

    pub fn sized(width: f32, height: f32) -> Self {
        Self { width: Length::Px(width), height: Length::Px(height), ..default() }
    }
}

/// The point of a canvas a child is placed from, as Unreal's anchor presets.
/// The child's own matching point goes there: a child anchored bottom right has
/// its bottom right corner in the canvas's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anchor {
    #[default]
    TopLeft,
    Top,
    TopRight,
    Left,
    Centre,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
    /// Covers the whole canvas.
    Stretch,
}

impl Anchor {
    /// Across and down: where along each side.
    pub fn sides(self) -> (Align, Align) {
        use Align::*;
        match self {
            Anchor::TopLeft => (Start, Start),
            Anchor::Top => (Centre, Start),
            Anchor::TopRight => (End, Start),
            Anchor::Left => (Start, Centre),
            Anchor::Centre => (Centre, Centre),
            Anchor::Right => (End, Centre),
            Anchor::BottomLeft => (Start, End),
            Anchor::Bottom => (Centre, End),
            Anchor::BottomRight => (End, End),
            Anchor::Stretch => (Fill, Fill),
        }
    }
}

/// A width or height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Length {
    /// As big as what it holds.
    #[default]
    Content,
    /// This many design pixels.
    Px(f32),
    /// All the room the panel gives it (shared with other `Fill`s in a box).
    Fill,
}

/// Where along a side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    #[default]
    Start,
    Centre,
    End,
    /// The whole side.
    Fill,
}
