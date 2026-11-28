//! Data-driven input bindings.
//!
//! A game defines its actions as an enum and binds them to keys and gamepad
//! buttons in a `*.input.toml` asset:
//!
//! ```toml
//! [confirm]
//! keys = ["Enter", "Space"]
//! gamepad = ["South"]
//! ```
//!
//! Section names are the action enum's variants (use
//! `#[serde(rename_all = "snake_case")]`), key names are [`KeyCode`] variants
//! and gamepad names are [`GamepadButton`] variants. Unknown actions, keys or
//! buttons are load errors.
//!
//! Register the enum with [`InputActionAppExt::add_input_actions`], then read
//! [`ActionState`] or use the [`action_just_pressed`] run condition.
//!
//! For now every connected gamepad drives the same [`ActionState`]; per-player
//! state for local multiplayer will build on this.

use std::{fmt::Debug, hash::Hash, marker::PhantomData};

use bevy::{
    asset::{AssetLoader, LoadContext, io::Reader},
    input::InputSystems,
    platform::collections::{HashMap, HashSet},
    prelude::*,
    reflect::TypePath,
};
use serde::{Deserialize, de::DeserializeOwned};

use crate::loading::LoadingQueue;

/// An enum of game actions that can be bound in a `*.input.toml` file.
///
/// Implemented automatically for any type with the required traits.
pub trait InputAction:
    Copy + Eq + Hash + Debug + DeserializeOwned + TypePath + Send + Sync + 'static
{
}

impl<A> InputAction for A where
    A: Copy + Eq + Hash + Debug + DeserializeOwned + TypePath + Send + Sync + 'static
{
}

/// The inputs bound to a single action.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    /// Keyboard keys.
    #[serde(default)]
    pub keys: Vec<KeyCode>,
    /// Gamepad buttons, checked on every connected gamepad.
    #[serde(default)]
    pub gamepad: Vec<GamepadButton>,
}

/// Action bindings loaded from a `*.input.toml` file.
#[derive(Asset, TypePath, Debug, Clone, Deserialize)]
#[serde(bound = "A: InputAction")]
pub struct InputBindings<A: InputAction> {
    #[serde(flatten)]
    bindings: HashMap<A, Binding>,
}

impl<A: InputAction> InputBindings<A> {
    /// Parses bindings from TOML text.
    ///
    /// # Errors
    ///
    /// Fails on invalid TOML or unknown action, key or button names.
    pub fn from_toml(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }

    /// The binding for `action`, if any.
    #[must_use]
    pub fn get(&self, action: A) -> Option<&Binding> {
        self.bindings.get(&action)
    }
}

/// Loads [`InputBindings`] from `*.input.toml` files.
#[derive(TypePath)]
pub struct InputBindingsLoader<A: InputAction>(PhantomData<fn() -> A>);

impl<A: InputAction> Default for InputBindingsLoader<A> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

/// Errors from [`InputBindingsLoader`].
#[derive(Debug)]
pub enum InputBindingsLoadError {
    /// Reading the file failed.
    Io(std::io::Error),
    /// The file is not valid UTF-8.
    Utf8(std::str::Utf8Error),
    /// The TOML is invalid or names an unknown action, key or button.
    Toml(toml::de::Error),
}

impl std::fmt::Display for InputBindingsLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(err) => write!(f, "could not read input bindings: {err}"),
            Self::Utf8(err) => write!(f, "input bindings are not UTF-8: {err}"),
            Self::Toml(err) => write!(f, "invalid input bindings: {err}"),
        }
    }
}

impl std::error::Error for InputBindingsLoadError {}

impl<A: InputAction> AssetLoader for InputBindingsLoader<A> {
    type Asset = InputBindings<A>;
    type Settings = ();
    type Error = InputBindingsLoadError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader
            .read_to_end(&mut bytes)
            .await
            .map_err(InputBindingsLoadError::Io)?;
        let text = std::str::from_utf8(&bytes).map_err(InputBindingsLoadError::Utf8)?;
        InputBindings::from_toml(text).map_err(InputBindingsLoadError::Toml)
    }

    fn extensions(&self) -> &[&str] {
        &["input.toml"]
    }
}

/// The handle of the active bindings for `A`.
#[derive(Resource, Debug)]
pub struct ActiveBindings<A: InputAction>(pub Handle<InputBindings<A>>);

/// Per-frame state of every action of type `A`.
#[derive(Resource, Debug)]
pub struct ActionState<A: InputAction> {
    pressed: HashSet<A>,
    just_pressed: HashSet<A>,
    just_released: HashSet<A>,
}

impl<A: InputAction> Default for ActionState<A> {
    fn default() -> Self {
        Self {
            pressed: HashSet::default(),
            just_pressed: HashSet::default(),
            just_released: HashSet::default(),
        }
    }
}

impl<A: InputAction> ActionState<A> {
    /// Any bound input is held.
    #[must_use]
    pub fn pressed(&self, action: A) -> bool {
        self.pressed.contains(&action)
    }

    /// Any bound input was pressed this frame.
    #[must_use]
    pub fn just_pressed(&self, action: A) -> bool {
        self.just_pressed.contains(&action)
    }

    /// Any bound input was released this frame.
    #[must_use]
    pub fn just_released(&self, action: A) -> bool {
        self.just_released.contains(&action)
    }

    /// Recomputes the state from raw input.
    pub fn update(
        &mut self,
        bindings: &InputBindings<A>,
        keys: &ButtonInput<KeyCode>,
        gamepads: &[&Gamepad],
    ) {
        self.pressed.clear();
        self.just_pressed.clear();
        self.just_released.clear();
        for (&action, binding) in &bindings.bindings {
            let pads = || gamepads.iter().copied();
            let check = |key: fn(&ButtonInput<KeyCode>, KeyCode) -> bool,
                         pad: fn(&Gamepad, GamepadButton) -> bool| {
                binding.keys.iter().any(|&k| key(keys, k))
                    || binding
                        .gamepad
                        .iter()
                        .any(|&b| pads().any(|gamepad| pad(gamepad, b)))
            };
            if check(ButtonInput::pressed, Gamepad::pressed) {
                self.pressed.insert(action);
            }
            if check(ButtonInput::just_pressed, Gamepad::just_pressed) {
                self.just_pressed.insert(action);
            }
            if check(ButtonInput::just_released, Gamepad::just_released) {
                self.just_released.insert(action);
            }
        }
    }
}

/// Run condition: `action` was just pressed.
pub fn action_just_pressed<A: InputAction>(
    action: A,
) -> impl FnMut(Res<ActionState<A>>) -> bool + Clone {
    move |state: Res<ActionState<A>>| state.just_pressed(action)
}

/// Run condition: `action` is held.
pub fn action_pressed<A: InputAction>(
    action: A,
) -> impl FnMut(Res<ActionState<A>>) -> bool + Clone {
    move |state: Res<ActionState<A>>| state.pressed(action)
}

/// Registers input action enums on an [`App`].
pub trait InputActionAppExt {
    /// Loads bindings for `A` from `path` (relative to the assets folder),
    /// waits for them during [`AppState::Loading`](crate::state::AppState),
    /// and updates [`ActionState<A>`] every frame.
    fn add_input_actions<A: InputAction>(&mut self, path: &'static str) -> &mut Self;
}

impl InputActionAppExt for App {
    fn add_input_actions<A: InputAction>(&mut self, path: &'static str) -> &mut Self {
        self.init_asset::<InputBindings<A>>()
            .init_asset_loader::<InputBindingsLoader<A>>()
            .init_resource::<ActionState<A>>()
            .add_systems(PreUpdate, update_action_state::<A>.after(InputSystems));
        let handle = self
            .world()
            .resource::<AssetServer>()
            .load::<InputBindings<A>>(path);
        self.world_mut()
            .resource_mut::<LoadingQueue>()
            .extend([handle.id().untyped()]);
        self.insert_resource(ActiveBindings(handle))
    }
}

fn update_action_state<A: InputAction>(
    active: Res<ActiveBindings<A>>,
    bindings: Res<Assets<InputBindings<A>>>,
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    mut state: ResMut<ActionState<A>>,
) {
    let Some(bindings) = bindings.get(&active.0) else {
        return;
    };
    let gamepads: Vec<&Gamepad> = gamepads.iter().collect();
    state.update(bindings, &keys, &gamepads);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, TypePath)]
    #[serde(rename_all = "snake_case")]
    enum TestAction {
        Confirm,
        Pause,
    }

    const BINDINGS: &str = r#"
        [confirm]
        keys = ["Enter", "Space"]
        gamepad = ["South"]

        [pause]
        keys = ["Escape"]
    "#;

    #[test]
    fn parses_bindings() {
        let bindings = InputBindings::<TestAction>::from_toml(BINDINGS).unwrap();
        let confirm = bindings.get(TestAction::Confirm).unwrap();
        assert_eq!(confirm.keys, [KeyCode::Enter, KeyCode::Space]);
        assert_eq!(confirm.gamepad, [GamepadButton::South]);
        assert_eq!(bindings.get(TestAction::Pause).unwrap().gamepad, []);
    }

    #[test]
    fn rejects_unknown_names() {
        assert!(InputBindings::<TestAction>::from_toml("[jump]\nkeys = [\"Space\"]").is_err());
        assert!(InputBindings::<TestAction>::from_toml("[pause]\nkeys = [\"Esc\"]").is_err());
        assert!(InputBindings::<TestAction>::from_toml("[pause]\nkey = [\"Escape\"]").is_err());
    }

    #[test]
    fn keyboard_drives_action_state() {
        let bindings = InputBindings::<TestAction>::from_toml(BINDINGS).unwrap();
        let mut keys = ButtonInput::<KeyCode>::default();
        let mut state = ActionState::<TestAction>::default();

        keys.press(KeyCode::Space);
        state.update(&bindings, &keys, &[]);
        assert!(state.just_pressed(TestAction::Confirm));
        assert!(state.pressed(TestAction::Confirm));
        assert!(!state.pressed(TestAction::Pause));

        keys.clear();
        state.update(&bindings, &keys, &[]);
        assert!(!state.just_pressed(TestAction::Confirm));
        assert!(state.pressed(TestAction::Confirm));

        keys.release(KeyCode::Space);
        state.update(&bindings, &keys, &[]);
        assert!(state.just_released(TestAction::Confirm));
        assert!(!state.pressed(TestAction::Confirm));
    }
}
