//! Input actions and mapping contexts: game code names what the player can do
//! ("Use", "Jump", "Move") and binds keys and mouse buttons to it in mapping
//! contexts it turns on and off. It reads the action, not the key, so the keys
//! can change while playing (an options menu rebinding them) without the code
//! that reads them changing. Unreal: Enhanced Input (`UInputAction`,
//! `UInputMappingContext`, `UEnhancedInputLocalPlayerSubsystem`); Unity: the
//! Input System's actions and action maps.
//!
//! Game code reaches it through `ctx.input()` ([`InputGroup`](crate::actor::group::InputGroup)),
//! in C++ `input.bind_key(...)`. The engine binds nothing itself: every action
//! and context is the game's, made while playing and forgotten when play stops.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use crate::{
    player::{InputMode, PlayerInput, PlayerKeysSet},
    widget, EngineMode,
};

pub struct InputActionsPlugin;

impl Plugin for InputActionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InputActions>()
            .add_systems(
                PreUpdate,
                // After the keys held through a mode change or typing were let go of.
                update_actions.run_if(in_state(EngineMode::Playing)).after(PlayerKeysSet),
            )
            .add_systems(OnExit(EngineMode::Playing), forget_actions);
    }
}

/// A key or a mouse button an action can be bound to. By name (for C++ and
/// fields): `"A"`–`"Z"`, `"0"`–`"9"`, `"F1"`–`"F12"`, `"Space"`, `"Enter"`,
/// `"Escape"`, `"Tab"`, `"Backspace"`, `"Shift"`, `"Ctrl"`, `"Alt"`,
/// `"RightShift"`, `"RightCtrl"`, `"RightAlt"`, `"Up"`, `"Down"`, `"Left"`,
/// `"Right"`, `"MouseLeft"`, `"MouseRight"`, `"MouseMiddle"`, `"MouseBack"`,
/// `"MouseForward"`.
/// Unreal: `FKey` (`EKeys`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InputKey {
    Key(KeyCode),
    Mouse(MouseButton),
}

impl From<KeyCode> for InputKey {
    fn from(key: KeyCode) -> Self {
        InputKey::Key(key)
    }
}

impl From<MouseButton> for InputKey {
    fn from(button: MouseButton) -> Self {
        InputKey::Mouse(button)
    }
}

impl InputKey {
    /// The key or button with this name, any case; `None` for one it doesn't know.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_uppercase().as_str() {
            "MOUSELEFT" => Some(MouseButton::Left.into()),
            "MOUSERIGHT" => Some(MouseButton::Right.into()),
            "MOUSEMIDDLE" => Some(MouseButton::Middle.into()),
            "MOUSEBACK" => Some(MouseButton::Back.into()),
            "MOUSEFORWARD" => Some(MouseButton::Forward.into()),
            _ => key_code(name).map(InputKey::Key),
        }
    }

    /// Its name as [`InputKey::from_name`] takes it ("E", "Space", "MouseLeft"),
    /// to show the player which key does what. A key without such a name (the
    /// number pad's) gets Bevy's, which `from_name` doesn't read back.
    pub fn name(self) -> String {
        use KeyCode::*;
        let key = match self {
            InputKey::Mouse(MouseButton::Left) => return "MouseLeft".into(),
            InputKey::Mouse(MouseButton::Right) => return "MouseRight".into(),
            InputKey::Mouse(MouseButton::Middle) => return "MouseMiddle".into(),
            InputKey::Mouse(MouseButton::Back) => return "MouseBack".into(),
            InputKey::Mouse(MouseButton::Forward) => return "MouseForward".into(),
            InputKey::Mouse(other) => return format!("Mouse{other:?}"),
            InputKey::Key(key) => key,
        };
        let debug = format!("{key:?}");
        if let Some(rest) = debug.strip_prefix("Key").or_else(|| debug.strip_prefix("Digit")) {
            return rest.into();
        }
        match key {
            ShiftLeft => "Shift",
            ControlLeft => "Ctrl",
            AltLeft => "Alt",
            ShiftRight => "RightShift",
            ControlRight => "RightCtrl",
            AltRight => "RightAlt",
            ArrowUp => "Up",
            ArrowDown => "Down",
            ArrowLeft => "Left",
            ArrowRight => "Right",
            _ => return debug, // Space, Enter, Escape, Tab, Backspace, F1...
        }
        .into()
    }
}

/// A key by the name printed on it: `"E"`, `"7"`, `"F1"`, `"Space"`, `"Shift"`,
/// `"Up"` (any case); `None` for one it doesn't know.
pub fn key_code(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    const LETTERS: [KeyCode; 26] = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO,
        KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    ];
    const DIGITS: [KeyCode; 10] =
        [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
    const FS: [KeyCode; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    let upper = name.to_ascii_uppercase();
    let mut chars = upper.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return match c {
            'A'..='Z' => Some(LETTERS[c as usize - 'A' as usize]),
            '0'..='9' => Some(DIGITS[c as usize - '0' as usize]),
            _ => None,
        };
    }
    if let Some(n) = upper.strip_prefix('F').and_then(|n| n.parse::<usize>().ok()) {
        return FS.get(n.wrapping_sub(1)).copied();
    }
    Some(match upper.as_str() {
        "SPACE" => Space,
        "ENTER" => Enter,
        "ESCAPE" => Escape,
        "TAB" => Tab,
        "BACKSPACE" => Backspace,
        "SHIFT" => ShiftLeft,
        "CTRL" => ControlLeft,
        "ALT" => AltLeft,
        "RIGHTSHIFT" => ShiftRight,
        "RIGHTCTRL" => ControlRight,
        "RIGHTALT" => AltRight,
        "UP" => ArrowUp,
        "DOWN" => ArrowDown,
        "LEFT" => ArrowLeft,
        "RIGHT" => ArrowRight,
        _ => return None,
    })
}

/// Whether the game reads the player's keys now: not while a text box has them,
/// nor in [`InputMode::Widgets`].
pub(crate) fn game_reads_keys(world: &World) -> bool {
    !widget::input::typing(world) && world.get_resource::<PlayerInput>().is_none_or(|i| i.mode != InputMode::Widgets)
}

/// One key bound to an action, and what it gives the action while held.
#[derive(Clone, Debug, PartialEq)]
struct Binding {
    action: String,
    key: InputKey,
    /// Added to the action's value while the key is held (Unreal: the
    /// mapping's Negate, Swizzle and Scalar modifiers on a key's 1).
    value: Vec3,
}

/// A named set of bindings, on (with a priority) or off.
#[derive(Clone, Debug, Default)]
struct MappingContext {
    name: String,
    /// While it's on; higher goes first.
    priority: Option<i32>,
    bindings: Vec<Binding>,
}

/// What an action did this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ActionState {
    /// The values of its held keys added up (zero when none is).
    pub value: Vec3,
    /// A key of it is held: its value isn't zero (Unreal: `ETriggerEvent::Triggered`
    /// with the default trigger).
    pub down: bool,
    /// It went down this frame (`ETriggerEvent::Started`).
    pub started: bool,
    /// It went up this frame (`ETriggerEvent::Completed`).
    pub completed: bool,
}

/// The game's mapping contexts and what its actions do this frame, worked out
/// as each frame starts. Made from game code with `ctx.input()`; empty as play
/// starts, forgotten when it stops.
#[derive(Resource, Default, Debug)]
pub struct InputActions {
    contexts: Vec<MappingContext>,
    actions: HashMap<String, ActionState>,
    /// The bindings that counted at the last update, and the keys held then.
    live: HashSet<Live>,
    held_before: HashSet<InputKey>,
    /// Bindings that went live while their key was held: left out until it's
    /// let go of (Unreal: `FModifyContextOptions::bIgnoreAllPressedKeysUntilRelease`).
    ignored: HashSet<Live>,
    /// Contexts turned on since the last update whose held keys count at once.
    keep_held: HashSet<String>,
}

/// A binding that counts: its context, action and key.
type Live = (String, String, InputKey);

impl InputActions {
    fn context_mut(&mut self, name: &str) -> &mut MappingContext {
        if let Some(i) = self.contexts.iter().position(|c| c.name == name) {
            return &mut self.contexts[i];
        }
        self.contexts.push(MappingContext { name: name.to_string(), ..default() });
        self.contexts.last_mut().unwrap()
    }

    /// Binds `key` to `action` in `context` (made if it isn't there yet): while
    /// held, it adds `value` to the action's value. Bound again, the value
    /// changes. A key held as it's bound in a context that's on counts once it's
    /// let go of and pressed again. Unreal: `UInputMappingContext::MapKey` with
    /// modifiers.
    pub fn bind_key(&mut self, context: &str, action: &str, key: impl Into<InputKey>, value: Vec3) {
        let key = key.into();
        let bindings = &mut self.context_mut(context).bindings;
        match bindings.iter_mut().find(|b| b.action == action && b.key == key) {
            Some(binding) => binding.value = value,
            None => bindings.push(Binding { action: action.to_string(), key, value }),
        }
    }

    /// Takes `key` off `action` in `context`; false if it wasn't bound there.
    /// Unreal: `UInputMappingContext::UnmapKey`.
    pub fn unbind_key(&mut self, context: &str, action: &str, key: impl Into<InputKey>) -> bool {
        let key = key.into();
        let Some(c) = self.contexts.iter_mut().find(|c| c.name == context) else { return false };
        let before = c.bindings.len();
        c.bindings.retain(|b| !(b.action == action && b.key == key));
        c.bindings.len() != before
    }

    /// Takes every key off `action` in `context`. Unreal:
    /// `UInputMappingContext::UnmapAllKeysFromAction`.
    pub fn unbind_action(&mut self, context: &str, action: &str) {
        if let Some(c) = self.contexts.iter_mut().find(|c| c.name == context) {
            c.bindings.retain(|b| b.action != action);
        }
    }

    /// Turns `context` on with `priority` (made if it isn't there yet; already
    /// on, its priority changes). With `ignore_held_keys` (what Unreal does
    /// unless told otherwise), a key held now doesn't start its actions here
    /// until it's let go of and pressed again: the Tab that opened a menu doesn't
    /// close it through the menu's context. Unreal: `AddMappingContext` with
    /// `FModifyContextOptions::bIgnoreAllPressedKeysUntilRelease`.
    pub fn add_context(&mut self, context: &str, priority: i32, ignore_held_keys: bool) {
        self.context_mut(context).priority = Some(priority);
        if ignore_held_keys {
            self.keep_held.remove(context);
        } else {
            self.keep_held.insert(context.to_string());
        }
    }

    /// Turns `context` off; its bindings stay for when it's on again. A key it
    /// took from a lower context and that's still held counts there once it's
    /// pressed again. Unreal: `RemoveMappingContext`.
    pub fn remove_context(&mut self, context: &str) {
        if let Some(c) = self.contexts.iter_mut().find(|c| c.name == context) {
            c.priority = None;
        }
    }

    /// Unreal: `HasMappingContext`.
    pub fn has_context(&self, context: &str) -> bool {
        self.contexts.iter().any(|c| c.name == context && c.priority.is_some())
    }

    /// The contexts that are on, highest priority first (in the order they were
    /// made where equal), each with the bindings that count: a key bound in a
    /// context that's on is only that context's, and those of equal priority
    /// (Unreal: the action's Consume Input).
    fn live_bindings(&self) -> Vec<(&str, &Binding)> {
        let mut on: Vec<&MappingContext> = self.contexts.iter().filter(|c| c.priority.is_some()).collect();
        on.sort_by_key(|c| std::cmp::Reverse(c.priority));
        let mut owner: HashMap<InputKey, i32> = HashMap::new();
        for c in &on {
            for b in &c.bindings {
                owner.entry(b.key).or_insert(c.priority.unwrap_or_default());
            }
        }
        let owner = &owner;
        on.iter()
            .flat_map(|c| {
                c.bindings.iter().filter(move |b| owner.get(&b.key) == c.priority.as_ref()).map(|b| (c.name.as_str(), b))
            })
            .collect()
    }

    /// Works out each action's value from the keys held now, and what went down
    /// and up since the last time.
    pub fn update(&mut self, held: &HashSet<InputKey>) {
        let live: Vec<(Live, Vec3)> = self
            .live_bindings()
            .into_iter()
            .map(|(c, b)| ((c.to_string(), b.action.clone(), b.key), b.value))
            .collect();
        // A binding that's begun to count (bound, its context on, a key taken
        // from or given back to another context) while its key was already held
        // waits for the key to be let go of.
        for (binding, _) in &live {
            let new = !self.live.contains(binding) && self.held_before.contains(&binding.2);
            if new && !self.keep_held.contains(&binding.0) {
                self.ignored.insert(binding.clone());
            }
        }
        self.live = live.iter().map(|(b, _)| b.clone()).collect();
        let still = &self.live;
        self.ignored.retain(|b| held.contains(&b.2) && still.contains(b));
        self.keep_held.clear();
        self.held_before = held.clone();

        let mut values: HashMap<String, Vec3> = HashMap::new();
        for (binding, add) in live {
            let held = held.contains(&binding.2) && !self.ignored.contains(&binding);
            let value = values.entry(binding.1).or_default();
            if held {
                *value += add;
            }
        }
        // Actions no longer bound go up too.
        for name in self.actions.keys() {
            values.entry(name.clone()).or_default();
        }
        for (name, value) in values {
            let state = self.actions.entry(name).or_default();
            let down = value != Vec3::ZERO;
            *state = ActionState { value, down, started: down && !state.down, completed: !down && state.down };
        }
        self.actions.retain(|_, s| s.down || s.completed);
    }

    /// What `action` does this frame; all zero for one that's not bound or held.
    pub fn state(&self, action: &str) -> ActionState {
        self.actions.get(action).copied().unwrap_or_default()
    }

    /// The keys bound to `action` in the contexts that are on and that count
    /// (none taken by a context of higher priority), highest priority first.
    /// Unreal: `QueryKeysMappedToAction`.
    pub fn keys_for_action(&self, action: &str) -> Vec<InputKey> {
        let mut keys = Vec::new();
        for (_, b) in self.live_bindings() {
            if b.action == action && !keys.contains(&b.key) {
                keys.push(b.key);
            }
        }
        keys
    }
}

/// Each frame's action values, from the keys and buttons held, when the game
/// reads them (none while a text box has the keys or in [`InputMode::Widgets`]:
/// what's held then goes up).
fn update_actions(world: &mut World) {
    let mut held: HashSet<InputKey> = HashSet::new();
    if game_reads_keys(world) {
        if let Some(keys) = world.get_resource::<ButtonInput<KeyCode>>() {
            held.extend(keys.get_pressed().map(|k| InputKey::Key(*k)));
        }
        if let Some(buttons) = world.get_resource::<ButtonInput<MouseButton>>() {
            held.extend(buttons.get_pressed().map(|b| InputKey::Mouse(*b)));
        }
    }
    world.get_resource_or_init::<InputActions>().update(&held);
}

/// The game makes its actions and contexts again when it plays again.
fn forget_actions(mut actions: ResMut<InputActions>) {
    *actions = InputActions::default();
}

#[cfg(test)]
mod tests {
    use bevy::input::ButtonState;

    use super::*;
    use crate::{
        player::set_input_mode,
        testing::{key, run, stop, test_app},
    };

    #[test]
    fn names_go_both_ways() {
        let names = [
            "E", "7", "F12", "Space", "Enter", "Escape", "Tab", "Shift", "Ctrl", "Alt", "RightShift", "RightCtrl",
            "RightAlt", "Up", "MouseLeft", "MouseRight", "MouseMiddle", "MouseBack", "MouseForward",
        ];
        for name in names {
            let key = InputKey::from_name(name).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(key.name(), name);
        }
        assert_eq!(InputKey::from_name("e"), Some(KeyCode::KeyE.into()));
        assert_eq!(InputKey::from_name("mouseleft"), Some(MouseButton::Left.into()));
        assert_eq!(InputKey::from_name("nothing"), None);
        assert_eq!(InputKey::from(KeyCode::Numpad1).name(), "Numpad1");
    }

    fn keys(list: &[InputKey]) -> HashSet<InputKey> {
        list.iter().copied().collect()
    }

    const E: InputKey = InputKey::Key(KeyCode::KeyE);
    const W: InputKey = InputKey::Key(KeyCode::KeyW);
    const S: InputKey = InputKey::Key(KeyCode::KeyS);
    const D: InputKey = InputKey::Key(KeyCode::KeyD);
    const SPACE: InputKey = InputKey::Key(KeyCode::Space);
    const MOUSE: InputKey = InputKey::Mouse(MouseButton::Left);

    #[test]
    fn held_keys_add_their_values() {
        let mut actions = InputActions::default();
        actions.bind_key("Walk", "Move", W, Vec3::NEG_Z);
        actions.bind_key("Walk", "Move", D, Vec3::X);
        actions.bind_key("Walk", "Move", S, Vec3::Z);
        actions.update(&keys(&[W, D]));
        assert_eq!(actions.state("Move"), ActionState::default(), "a context that's off does nothing");

        actions.update(&keys(&[]));
        actions.add_context("Walk", 0, true);
        assert!(actions.has_context("Walk") && !actions.has_context("Drive"));
        actions.update(&keys(&[W, D]));
        let move_ = actions.state("Move");
        assert_eq!(move_.value, Vec3::new(1.0, 0.0, -1.0));
        assert!(move_.down && move_.started && !move_.completed);
        actions.update(&keys(&[W, D]));
        assert!(actions.state("Move").down && !actions.state("Move").started, "started only once");

        // W and S cancel out: zero is up.
        actions.update(&keys(&[W, S]));
        assert!(!actions.state("Move").down && actions.state("Move").completed);
        actions.update(&keys(&[]));
        assert_eq!(actions.state("Move"), ActionState::default());
        assert_eq!(actions.state("Nothing"), ActionState::default());
    }

    #[test]
    fn keys_change_and_contexts_turn_off() {
        let mut actions = InputActions::default();
        actions.bind_key("Game", "Use", E, Vec3::X);
        actions.add_context("Game", 0, true);
        assert_eq!(actions.keys_for_action("Use"), [E]);
        actions.update(&keys(&[E]));
        assert!(actions.state("Use").started);

        // Rebound while held: it goes up, and the new key works.
        assert!(actions.unbind_key("Game", "Use", E));
        assert!(!actions.unbind_key("Game", "Use", E), "already gone");
        actions.bind_key("Game", "Use", MOUSE, Vec3::X);
        actions.update(&keys(&[E]));
        assert!(actions.state("Use").completed);
        actions.update(&keys(&[MOUSE]));
        assert!(actions.state("Use").started);
        assert_eq!(actions.keys_for_action("Use"), [MOUSE]);

        // Bound again, the value changes rather than adding a second binding.
        actions.bind_key("Game", "Use", MOUSE, Vec3::Y * 2.0);
        actions.update(&keys(&[MOUSE]));
        assert_eq!(actions.state("Use").value, Vec3::Y * 2.0);

        actions.remove_context("Game");
        actions.update(&keys(&[MOUSE]));
        assert!(actions.state("Use").completed && actions.keys_for_action("Use").is_empty());
        actions.update(&keys(&[]));
        actions.add_context("Game", 0, true);
        actions.unbind_action("Game", "Use");
        actions.update(&keys(&[MOUSE]));
        assert!(!actions.state("Use").down && actions.keys_for_action("Use").is_empty());
    }

    #[test]
    fn a_higher_context_takes_its_keys_from_lower_ones() {
        let mut actions = InputActions::default();
        actions.bind_key("Walk", "Use", E, Vec3::X);
        actions.bind_key("Walk", "Jump", SPACE, Vec3::X);
        actions.bind_key("Menu", "Close", E, Vec3::X);
        actions.add_context("Walk", 0, true);
        actions.add_context("Menu", 1, true);
        actions.update(&keys(&[E, SPACE]));
        assert!(actions.state("Close").down && !actions.state("Use").down, "E is the menu's");
        assert!(actions.state("Jump").down, "keys the menu doesn't bind still work");
        assert!(actions.keys_for_action("Use").is_empty());

        // Of equal priority, both get it (once it's pressed again: see below).
        actions.add_context("Menu", 0, true);
        actions.update(&keys(&[]));
        actions.update(&keys(&[E]));
        assert!(actions.state("Close").down && actions.state("Use").down);
    }

    #[test]
    fn a_key_held_as_its_binding_goes_live_waits_to_be_pressed_again() {
        // E uses something, which turns on a vehicle's context where E gets out:
        // the E still held doesn't get out at once.
        let mut actions = InputActions::default();
        actions.bind_key("Walk", "Use", E, Vec3::X);
        actions.add_context("Walk", 0, true);
        actions.update(&keys(&[E]));
        assert!(actions.state("Use").started);
        actions.bind_key("Vehicle", "Exit", E, Vec3::X);
        actions.add_context("Vehicle", 1, true);
        actions.update(&keys(&[E]));
        assert!(!actions.state("Exit").down && actions.state("Use").completed, "E held through: nothing");
        actions.update(&keys(&[E]));
        assert!(!actions.state("Exit").down);
        actions.update(&keys(&[]));
        actions.update(&keys(&[E]));
        assert!(actions.state("Exit").started, "pressed again, it counts");

        // The vehicle's context off with E held: E isn't Use again until pressed again.
        actions.remove_context("Vehicle");
        actions.update(&keys(&[E]));
        assert!(!actions.state("Use").down && actions.state("Exit").completed);
        actions.update(&keys(&[]));
        actions.update(&keys(&[E]));
        assert!(actions.state("Use").started);

        // A key bound while held, in a context that's on, waits too.
        actions.bind_key("Walk", "Inspect", E, Vec3::X);
        actions.update(&keys(&[E]));
        assert!(actions.state("Use").down && !actions.state("Inspect").down);

        // Unless the context is turned on keeping held keys.
        actions.bind_key("Menu", "Close", SPACE, Vec3::X);
        actions.update(&keys(&[SPACE]));
        actions.add_context("Menu", 2, false);
        actions.update(&keys(&[SPACE]));
        assert!(actions.state("Close").started, "held keys count at once");
        // A key pressed only after its binding went live counts at once.
        actions.bind_key("Menu", "Back", W, Vec3::X);
        actions.update(&keys(&[SPACE, W]));
        assert!(actions.state("Back").started);
    }

    fn app_with_use() -> App {
        let mut app = test_app(60.0);
        let mut actions = app.world_mut().resource_mut::<InputActions>();
        actions.bind_key("Game", "Use", KeyCode::KeyE, Vec3::X);
        actions.bind_key("Game", "Fire", MouseButton::Left, Vec3::X);
        actions.add_context("Game", 0, true);
        app
    }

    #[test]
    fn actions_follow_the_keys_and_mouse_while_playing() {
        let mut app = app_with_use();
        key(&mut app, KeyCode::KeyE, ButtonState::Pressed);
        app.update();
        let state = app.world().resource::<InputActions>().state("Use");
        assert!(state.started && state.down && state.value == Vec3::X);
        app.update();
        assert!(!app.world().resource::<InputActions>().state("Use").started);
        key(&mut app, KeyCode::KeyE, ButtonState::Released);
        app.update();
        assert!(app.world().resource::<InputActions>().state("Use").completed);

        app.world_mut().send_event(bevy::input::mouse::MouseButtonInput {
            button: MouseButton::Left,
            state: ButtonState::Pressed,
            window: Entity::PLACEHOLDER,
        });
        app.update();
        assert!(app.world().resource::<InputActions>().state("Fire").started);
    }

    #[test]
    fn the_widgets_mode_lets_go_of_actions_and_stop_forgets_them() {
        let mut app = app_with_use();
        key(&mut app, KeyCode::KeyE, ButtonState::Pressed);
        app.update();
        assert!(app.world().resource::<InputActions>().state("Use").down);
        set_input_mode(app.world_mut(), InputMode::Widgets);
        app.update();
        assert!(app.world().resource::<InputActions>().state("Use").completed, "goes up, as Unreal's flush");
        run(&mut app, 0.1);
        assert!(!app.world().resource::<InputActions>().state("Use").down);

        stop(&mut app);
        let actions = app.world().resource::<InputActions>();
        assert!(!actions.has_context("Game") && actions.keys_for_action("Use").is_empty());
    }
}
