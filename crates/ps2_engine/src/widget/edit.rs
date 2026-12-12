//! Changing a widget's elements, found by their path: the child's place in its
//! parent at each step from the root, so `[]` is the root and `[2, 0]` the first
//! child of the root's third. The widget designer uses these, and game code can.

use super::{Element, ElementKind, Widget};

impl Widget {
    /// The element at `path`.
    pub fn get(&self, path: &[usize]) -> Option<&Element> {
        path.iter().try_fold(&self.root, |element, &i| element.children.get(i))
    }

    pub fn get_mut(&mut self, path: &[usize]) -> Option<&mut Element> {
        path.iter().try_fold(&mut self.root, |element, &i| element.children.get_mut(i))
    }

    /// The path of the first element called `name`, searching parents before
    /// their children.
    pub fn find(&self, name: &str) -> Option<Vec<usize>> {
        fn search(element: &Element, name: &str, path: &mut Vec<usize>) -> bool {
            if element.name == name {
                return true;
            }
            for (i, child) in element.children.iter().enumerate() {
                path.push(i);
                if search(child, name, path) {
                    return true;
                }
                path.pop();
            }
            false
        }
        let mut path = Vec::new();
        search(&self.root, name, &mut path).then_some(path)
    }

    /// Puts `element` into the one at `parent`, at `index` among its children (or
    /// last). Gives its path, or `None` if that one can't hold children.
    pub fn insert(&mut self, parent: &[usize], index: usize, element: Element) -> Option<Vec<usize>> {
        let holder = self.get_mut(parent).filter(|p| p.kind.holds_children())?;
        let index = index.min(holder.children.len());
        holder.children.insert(index, element);
        Some([parent, &[index]].concat())
    }

    /// Takes out the element at `path`. The root can't be taken out.
    pub fn remove(&mut self, path: &[usize]) -> Option<Element> {
        let (&last, parent) = path.split_last()?;
        let holder = self.get_mut(parent)?;
        (last < holder.children.len()).then(|| holder.children.remove(last))
    }

    /// Moves the element at `from` into the one at `parent`, at `index` among its
    /// children as they are before the move. Gives its new path; changes nothing
    /// if it can't go there (such as into itself).
    pub fn move_to(&mut self, from: &[usize], parent: &[usize], index: usize) -> Option<Vec<usize>> {
        if from.is_empty() || parent.starts_with(from) || !self.get(parent)?.kind.holds_children() {
            return None;
        }
        // Taking it out shifts what comes after it in the same parent.
        let (&last, old_parent) = from.split_last()?;
        let mut parent = parent.to_vec();
        let mut index = index;
        if old_parent == parent.as_slice() && last < index {
            index -= 1;
        } else if parent.len() > old_parent.len() && parent.starts_with(old_parent) && parent[old_parent.len()] > last {
            parent[old_parent.len()] -= 1;
        }
        let element = self.remove(from)?;
        self.insert(&parent, index, element)
    }

    /// `base`, or with a number after it, such that no element has that name.
    pub fn unique_name(&self, base: &str) -> String {
        let taken = |name: &str| self.find(name).is_some();
        if !taken(base) {
            return base.to_owned();
        }
        (2..).map(|n| format!("{base}{n}")).find(|name| !taken(name)).unwrap_or_default()
    }
}

impl ElementKind {
    /// Panels, borders, buttons, images, bars and overlays hold other elements;
    /// text, the controls you type in or drag, and other widgets don't.
    pub fn holds_children(&self) -> bool {
        !matches!(
            self,
            ElementKind::Text(_)
                | ElementKind::CheckBox(_)
                | ElementKind::Slider(_)
                | ElementKind::TextBox(_)
                | ElementKind::Widget { .. }
        )
    }

    /// Whether children are placed by anchor (in a canvas) rather than by
    /// alignment in a slot.
    pub fn places_by_anchor(&self) -> bool {
        matches!(self, ElementKind::Canvas)
    }

    /// One of each kind, with its defaults: what the designer's palette offers.
    pub fn every_kind() -> Vec<ElementKind> {
        use super::*;
        vec![
            ElementKind::Canvas,
            ElementKind::HorizontalBox { gap: 4.0 },
            ElementKind::VerticalBox { gap: 4.0 },
            ElementKind::Overlay,
            ElementKind::Grid { columns: 3, gap: [4.0, 4.0] },
            ElementKind::ScrollBox { gap: 4.0 },
            ElementKind::Text(TextLook::new("Text")),
            ElementKind::Image { path: String::new(), tint: [1.0; 4] },
            ElementKind::Border { background: [0.1, 0.1, 0.1, 0.8], edge: [1.0; 4], edge_width: 1.0, corners: 0.0 },
            ElementKind::Spacer,
            ElementKind::ProgressBar { value: 0.5, fill: [1.0; 4], background: [0.2, 0.2, 0.2, 1.0] },
            ElementKind::Button(ButtonLook::default()),
            ElementKind::CheckBox(CheckBoxLook::default()),
            ElementKind::Slider(SliderLook::default()),
            ElementKind::TextBox(TextBoxLook::default()),
            ElementKind::Widget { path: String::new() },
        ]
    }

    /// Its name in the designer: "Horizontal Box".
    pub fn label(&self) -> &'static str {
        match self {
            ElementKind::Canvas => "Canvas",
            ElementKind::HorizontalBox { .. } => "Horizontal Box",
            ElementKind::VerticalBox { .. } => "Vertical Box",
            ElementKind::Overlay => "Overlay",
            ElementKind::Text(_) => "Text",
            ElementKind::Image { .. } => "Image",
            ElementKind::Border { .. } => "Border",
            ElementKind::Spacer => "Spacer",
            ElementKind::ProgressBar { .. } => "Progress Bar",
            ElementKind::Grid { .. } => "Grid",
            ElementKind::ScrollBox { .. } => "Scroll Box",
            ElementKind::Button(_) => "Button",
            ElementKind::CheckBox(_) => "Check Box",
            ElementKind::Slider(_) => "Slider",
            ElementKind::TextBox(_) => "Text Box",
            ElementKind::Widget { .. } => "Widget",
        }
    }
}
