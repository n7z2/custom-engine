//! Widgets inside widgets: a `Widget { path }` element shows another widget file,
//! like a User Widget placed inside another in Unreal.

use std::{collections::HashMap, time::SystemTime};

use bevy::prelude::*;

use super::{Align, Element, ElementKind, Length, Widget};

/// How deep widgets may sit inside each other.
const MOST_DEPTH: usize = 8;

impl Widget {
    /// This widget with each `Widget` element holding the widget its path names,
    /// as `find` gives it, and those holding theirs. A widget that would end up
    /// inside itself, or one `find` doesn't have, is left out.
    pub fn expanded(&self, find: &mut impl FnMut(&str) -> Option<Widget>) -> Widget {
        let mut widget = self.clone();
        expand(&mut widget.root, find, &mut Vec::new());
        widget
    }

    /// The paths of the widget files this one shows inside it, not counting the
    /// ones inside those.
    pub fn includes(&self) -> Vec<String> {
        fn walk(element: &Element, out: &mut Vec<String>) {
            if let ElementKind::Widget { path } = &element.kind {
                if !path.is_empty() && !out.contains(path) {
                    out.push(path.clone());
                }
            }
            element.children.iter().for_each(|child| walk(child, out));
        }
        let mut out = Vec::new();
        walk(&self.root, &mut out);
        out
    }
}

/// `inside`: the paths of the widgets this element is already in.
fn expand(element: &mut Element, find: &mut impl FnMut(&str) -> Option<Widget>, inside: &mut Vec<String>) {
    let ElementKind::Widget { path } = &element.kind else {
        for child in &mut element.children {
            expand(child, find, inside);
        }
        return;
    };
    element.children.clear();
    if path.is_empty() {
        return;
    }
    if inside.contains(path) || inside.len() >= MOST_DEPTH {
        warn!("Widget: {path} would be inside itself");
        return;
    }
    let Some(widget) = find(path) else { return };
    // Its root fills this element, as it fills the picture when shown alone.
    let mut root = widget.root;
    (root.layout.width, root.layout.height) = (Length::Fill, Length::Fill);
    (root.layout.align_h, root.layout.align_v) = (Align::Fill, Align::Fill);
    inside.push(path.clone());
    expand(&mut root, find, inside);
    inside.pop();
    element.children.push(root);
}

/// Widget files read for showing inside others, kept until the file changes.
#[derive(Resource, Default)]
pub struct WidgetLibrary {
    /// By path in `assets/`, with when the file was changed (`None`: put in by
    /// code, not from a file).
    widgets: HashMap<String, (Option<SystemTime>, Widget)>,
    /// Files that couldn't be read, with when they were changed, so each
    /// mistake is told once.
    failed: HashMap<String, Option<SystemTime>>,
}

impl WidgetLibrary {
    /// The widget at `path` in `assets/`, read again if the file changed.
    pub fn get(&mut self, path: &str) -> Option<Widget> {
        let file = crate::asset_root().join(path);
        let changed = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
        match self.widgets.get(path) {
            Some((None, widget)) => return Some(widget.clone()),
            Some((when, widget)) if *when == changed && changed.is_some() => return Some(widget.clone()),
            _ => {}
        }
        match Widget::load(&file) {
            Ok(widget) => {
                self.widgets.insert(path.to_owned(), (changed, widget.clone()));
                Some(widget)
            }
            Err(e) => {
                if self.failed.insert(path.to_owned(), changed) != Some(changed) {
                    warn!("Widget: can't read {path}: {e}");
                }
                None
            }
        }
    }

    /// Uses `widget` for `path` instead of the file there (for tests and tools).
    pub fn insert(&mut self, path: &str, widget: Widget) {
        self.widgets.insert(path.to_owned(), (None, widget));
    }
}
