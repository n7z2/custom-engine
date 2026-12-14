//! Controls that answer the mouse and keys: buttons, check boxes, sliders, text
//! boxes and scroll boxes.
//!
//! The engine finds what the mouse is over itself, from where the UI was laid
//! out, in pixels of the picture the widget is drawn on: for the player's
//! screen widgets the screen's own pixels ([`Ps2RenderTarget::screen`]), whatever
//! the render scale. [`WidgetPointer`] says where the mouse is; what the
//! controls do comes out as [`WidgetEvent`]s.

use bevy::{
    input::{
        keyboard::{Key, KeyboardInput},
        mouse::{MouseScrollUnit, MouseWheel},
        ButtonState, InputSystem,
    },
    prelude::*,
    window::{CursorGrabMode, PrimaryWindow},
};

use super::{
    build::{show_widgets, WidgetPart, WidgetRoot},
    colour, ButtonLook, Rgba, SliderLook, TextBoxLook,
};
use crate::render::{Ps2RenderTarget, Ps2ScreenCamera};

pub(super) fn build(app: &mut App) {
    app.init_resource::<WidgetPointer>()
        .init_resource::<WidgetFocus>()
        .init_resource::<PictureCursor>()
        .add_event::<WidgetEvent>()
        .add_event::<KeyboardInput>()
        .add_event::<MouseWheel>()
        .add_systems(PreUpdate, read_mouse.after(InputSystem))
        .add_systems(Update, use_controls.in_set(super::WidgetSet::Controls))
        .add_systems(PostUpdate, show_controls.after(show_widgets).before(bevy::ui::UiSystem::Prepare));
}

/// The mouse, for widgets: where it is on which camera's picture, and its left
/// button this frame. The engine fills it in for the screen ([`Ps2ScreenCamera`]);
/// tests and other tools may set it themselves.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct WidgetPointer {
    /// The camera whose picture the mouse is on.
    pub camera: Option<Entity>,
    /// In the picture's pixels, from its top left corner.
    pub position: Option<Vec2>,
    /// The button is down.
    pub held: bool,
    /// It went down this frame.
    pub pressed: bool,
    /// It came up this frame.
    pub released: bool,
    /// Lines the wheel turned this frame, up is positive.
    pub scroll: f32,
}

/// Where the mouse is on the screen ([`Ps2RenderTarget::screen`]), set by
/// whatever shows it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub enum PictureCursor {
    /// The screen fills the window, as in a game.
    #[default]
    FillsWindow,
    /// Shown somewhere else, such as the editor's viewport: the mouse is here,
    /// in the screen's pixels, or not on it.
    At(Option<Vec2>),
}

/// The text box being typed in, if any. Keys typed then are meant for it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct WidgetFocus(pub Option<Entity>);

/// A control in a shown widget, and what the mouse is doing to it.
#[derive(Component, Clone, Debug)]
pub struct WidgetControl {
    /// The widget it's in (the entity with [`ShownWidget`](super::ShownWidget)).
    pub widget: Entity,
    /// The mouse is over it.
    pub hovered: bool,
    /// The button went down on it and is still down.
    pub held: bool,
    pub(crate) kind: ControlKind,
}

#[derive(Clone, Debug)]
pub(crate) enum ControlKind {
    Button(ButtonLook),
    CheckBox { mark: Entity, colour: Rgba },
    Slider { look: SliderLook, fill: Entity, handle: Entity },
    TextBox { look: TextBoxLook, typed: Entity, hint: Entity },
}

/// What a control holds now: a check box's tick, a slider's number, a text
/// box's writing.
#[derive(Component, Clone, Debug, PartialEq)]
pub enum WidgetValue {
    Checked(bool),
    Number(f32),
    Text(String),
}

/// Something a control did, from the widget it's in.
#[derive(Event, Clone, Debug, PartialEq)]
pub struct WidgetEvent {
    /// The entity with the [`ShownWidget`](super::ShownWidget).
    pub widget: Entity,
    /// The control's name in the widget.
    pub part: String,
    pub says: WidgetSays,
    /// The element game code made, if it was made from code (`widgets.add`).
    pub element: Option<Entity>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum WidgetSays {
    /// A button was clicked: pressed and let go on it (`OnClicked`).
    Clicked,
    /// A check box, slider or text box changed (`OnValueChanged`, `OnTextChanged`).
    Changed(WidgetValue),
    /// Enter was pressed in a text box (`OnTextCommitted`).
    Sent(String),
}

/// Scrolled by the wheel.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct ScrollArea {
    pub widget: Entity,
}

/// Wheel lines in picture pixels, at a 480-line design height.
const LINE: f32 = 20.0;

fn read_mouse(
    mut pointer: ResMut<WidgetPointer>,
    cursor: Res<PictureCursor>,
    target: Option<Res<Ps2RenderTarget>>,
    cameras: Query<(Entity, &Camera), With<Ps2ScreenCamera>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    buttons: Option<Res<ButtonInput<MouseButton>>>,
    mut wheel: EventReader<MouseWheel>,
) {
    // Nothing shows the screen: leave the pointer to whoever sets it.
    let Some(target) = target else { return };
    let screen = target.screen_size();
    let camera = cameras.iter().filter(|(_, c)| c.is_active).max_by_key(|(_, c)| c.order).map(|(e, _)| e);
    let window = windows.single().ok();
    let locked = window.is_some_and(|w| w.cursor_options.grab_mode != CursorGrabMode::None);
    let position = if locked {
        // Looking around with the mouse: it points at the middle.
        Some(screen.as_vec2() / 2.0)
    } else {
        match *cursor {
            PictureCursor::At(at) => at,
            PictureCursor::FillsWindow => window.and_then(|w| Some(picture_point(w.cursor_position()?, w.size(), screen))),
        }
    };
    let button = |f: fn(&ButtonInput<MouseButton>) -> bool| buttons.as_deref().is_some_and(f);
    *pointer = WidgetPointer {
        camera,
        position,
        held: button(|b| b.pressed(MouseButton::Left)),
        pressed: button(|b| b.just_pressed(MouseButton::Left)),
        released: button(|b| b.just_released(MouseButton::Left)),
        scroll: wheel
            .read()
            .map(|w| match w.unit {
                MouseScrollUnit::Line => w.y,
                MouseScrollUnit::Pixel => w.y / LINE,
            })
            .sum(),
    };
}

/// Whether a laid-out UI node covers `point`, in pixels of its camera's picture.
pub fn covers(node: &ComputedNode, at: &GlobalTransform, point: Vec2) -> bool {
    Rect::from_center_size(at.translation().truncate(), node.size()).contains(point)
}

/// A point in a window, in the picture that fills it.
pub(crate) fn picture_point(cursor: Vec2, window: Vec2, picture: UVec2) -> Vec2 {
    cursor / window.max(Vec2::ONE) * picture.as_vec2()
}

#[allow(clippy::type_complexity)]
fn use_controls(
    mut pointer: ResMut<WidgetPointer>,
    mut focus: ResMut<WidgetFocus>,
    roots: Query<&WidgetRoot>,
    mut controls: Query<(
        Entity,
        &mut WidgetControl,
        Option<&mut WidgetValue>,
        &WidgetPart,
        &ComputedNode,
        &GlobalTransform,
        Option<&InheritedVisibility>,
    )>,
    mut scrolls: Query<(&ScrollArea, &mut ScrollPosition, &ComputedNode, &GlobalTransform, Option<&InheritedVisibility>)>,
    mut keys: EventReader<KeyboardInput>,
    mut events: EventWriter<WidgetEvent>,
) {
    let on_picture = |widget: Entity| pointer.camera.is_some() && roots.get(widget).is_ok_and(|r| Some(r.camera) == pointer.camera);
    let under = |node: &ComputedNode, at: &GlobalTransform, shown: Option<&InheritedVisibility>| {
        shown.is_none_or(|v| v.get()) && pointer.position.is_some_and(|p| covers(node, at, p))
    };

    // The control on top under the mouse.
    let top = controls
        .iter()
        .filter(|(_, control, _, _, node, at, shown)| on_picture(control.widget) && under(node, at, *shown))
        .max_by_key(|(_, _, _, _, node, _, _)| node.stack_index)
        .map(|(entity, ..)| entity);
    let mut typing_in = None;

    for (entity, mut control, value, part, node, at, _) in &mut controls {
        let hovered = top == Some(entity);
        if control.hovered != hovered {
            control.hovered = hovered;
        }
        if pointer.pressed && control.held != hovered {
            control.held = hovered;
        }
        let (widget, name, element) = (control.widget, part.name.clone(), part.element);
        let says = move |says: WidgetSays| WidgetEvent { widget, part: name.clone(), says, element };
        let Some(mut value) = value else {
            // A button.
            if pointer.released && control.held {
                control.held = false;
                if hovered {
                    events.write(says(WidgetSays::Clicked));
                }
            }
            continue;
        };
        let mut changed = None;
        match (&control.kind, value.as_mut()) {
            (ControlKind::CheckBox { .. }, WidgetValue::Checked(checked)) if pointer.released && control.held && hovered => {
                *checked = !*checked;
                changed = Some(WidgetValue::Checked(*checked));
            }
            (ControlKind::Slider { look, .. }, WidgetValue::Number(number)) if control.held && pointer.held => {
                // Follows the mouse while held, even off the bar.
                if let Some(p) = pointer.position {
                    let left = at.translation().x - node.size().x / 2.0;
                    let along = ((p.x - left) / node.size().x.max(1.0)).clamp(0.0, 1.0);
                    let new = look.snap(look.min + along * (look.max - look.min));
                    if new != *number {
                        *number = new;
                        changed = Some(WidgetValue::Number(new));
                    }
                }
            }
            (ControlKind::TextBox { .. }, _) if pointer.pressed && hovered => typing_in = Some(entity),
            _ => {}
        }
        if let Some(value) = changed {
            events.write(says(WidgetSays::Changed(value)));
        }
        if pointer.released {
            control.held = false;
        }
    }
    if pointer.pressed && focus.0 != typing_in {
        focus.0 = typing_in;
    }

    // Typing into the text box with focus.
    let typed: Vec<KeyboardInput> = keys.read().filter(|k| k.state == ButtonState::Pressed).cloned().collect();
    if let Some((_, control, Some(mut value), part, ..)) = focus.0.and_then(|f| controls.get_mut(f).ok()) {
        if let (ControlKind::TextBox { look, .. }, WidgetValue::Text(text)) = (&control.kind, value.as_mut()) {
            let (widget, name, element) = (control.widget, &part.name, part.element);
            let says = |says: WidgetSays| WidgetEvent { widget, part: name.clone(), says, element };
            let (changed, done) = type_into(text, look.max_length, &typed);
            if changed {
                events.write(says(WidgetSays::Changed(WidgetValue::Text(text.clone()))));
            }
            if done == Some(true) {
                events.write(says(WidgetSays::Sent(text.clone())));
            }
            if done.is_some() {
                focus.0 = None;
            }
        }
    }

    // The wheel scrolls the scroll box under the mouse.
    if pointer.scroll != 0.0 {
        let top = scrolls
            .iter_mut()
            .filter(|(area, _, node, at, shown)| on_picture(area.widget) && under(node, at, *shown))
            .max_by_key(|(_, _, node, ..)| node.stack_index);
        if let Some((area, mut position, ..)) = top {
            let height = roots.get(area.widget).map_or(480, |r| r.height) as f32;
            // Bevy keeps it from going past the end.
            position.offset_y = (position.offset_y - pointer.scroll * LINE * height / 480.0).max(0.0);
        }
    }
    (pointer.pressed, pointer.released, pointer.scroll) = (false, false, 0.0);
}

/// Types `keys` into `text`. Gives whether it changed, and whether it was
/// finished: sent with Enter (`Some(true)`) or left with Escape (`Some(false)`).
fn type_into(text: &mut String, max_length: u32, keys: &[KeyboardInput]) -> (bool, Option<bool>) {
    let mut changed = false;
    for key in keys {
        match &key.logical_key {
            Key::Backspace => changed |= text.pop().is_some(),
            Key::Enter => return (changed, Some(true)),
            Key::Escape => return (changed, Some(false)),
            _ => {
                for letter in key.text.as_deref().unwrap_or("").chars().filter(|c| !c.is_control()) {
                    if max_length == 0 || text.chars().count() < max_length as usize {
                        text.push(letter);
                        changed = true;
                    }
                }
            }
        }
    }
    (changed, None)
}

/// Controls look like what's happening to them.
#[allow(clippy::type_complexity)]
fn show_controls(
    focus: Res<WidgetFocus>,
    mut controls: Query<(Entity, Ref<WidgetControl>, Option<Ref<WidgetValue>>, Option<&mut BackgroundColor>)>,
    mut pieces: Query<(&mut BackgroundColor, &mut Node), Without<WidgetControl>>,
    mut texts: Query<&mut Text, Without<WidgetControl>>,
) {
    for (entity, control, value, background) in &mut controls {
        let focus_moved = focus.is_changed();
        if !control.is_changed() && !value.as_ref().is_some_and(|v| v.is_changed()) && !focus_moved {
            continue;
        }
        match (&control.kind, value.as_deref()) {
            (ControlKind::Button(look), _) => {
                let now = match (control.hovered, control.held) {
                    (_, true) => look.pressed,
                    (true, false) => look.hovered,
                    _ => look.normal,
                };
                if let Some(mut background) = background {
                    background.set_if_neq(BackgroundColor(colour(now)));
                }
            }
            (ControlKind::CheckBox { mark, colour: c }, Some(WidgetValue::Checked(checked))) => {
                if let Ok((mut mark, _)) = pieces.get_mut(*mark) {
                    mark.set_if_neq(BackgroundColor(colour(*c).with_alpha(if *checked { c[3] } else { 0.0 })));
                }
            }
            (ControlKind::Slider { look, fill, handle }, Some(WidgetValue::Number(number))) => {
                let along = Val::Percent(look.fraction(*number) * 100.0);
                if let Ok((_, mut node)) = pieces.get_mut(*fill) {
                    if node.width != along {
                        node.width = along;
                    }
                }
                if let Ok((_, mut node)) = pieces.get_mut(*handle) {
                    if node.left != along {
                        node.left = along;
                    }
                }
            }
            (ControlKind::TextBox { look, typed, hint }, Some(WidgetValue::Text(text))) => {
                let focused = focus.0 == Some(entity);
                let caret = if focused { "_" } else { "" };
                if let Ok(mut shown) = texts.get_mut(*typed) {
                    shown.set_if_neq(Text(format!("{text}{caret}")));
                }
                if let Ok(mut shown) = texts.get_mut(*hint) {
                    let hint = if text.is_empty() && !focused { look.hint.clone() } else { String::new() };
                    shown.set_if_neq(Text(hint));
                }
            }
            _ => {}
        }
    }
}
