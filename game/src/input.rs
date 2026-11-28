//! The game's input actions. Bindings live in `assets/config/game.input.toml`.

use bevy::{prelude::*, reflect::TypePath};
use rust2d::prelude::*;
use serde::Deserialize;

/// Every bindable action in the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, TypePath)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Move the menu selection up.
    MenuUp,
    /// Move the menu selection down.
    MenuDown,
    /// Activate the selected menu button.
    Confirm,
    /// Pause or resume.
    Pause,
    /// Move north.
    MoveUp,
    /// Move south.
    MoveDown,
    /// Move west.
    MoveLeft,
    /// Move east.
    MoveRight,
    /// Zoom the camera in.
    ZoomIn,
    /// Zoom the camera out.
    ZoomOut,
    /// Debug: toggle the wall under the player.
    Dig,
    /// Debug: toggle chunk outlines.
    DebugChunks,
}

/// Path of the bindings file, relative to the assets folder.
pub const BINDINGS_PATH: &str = "config/game.input.toml";

/// Registers [`Action`].
#[derive(Debug, Default)]
pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_input_actions::<Action>(BINDINGS_PATH);
    }
}

#[cfg(test)]
mod tests {
    use rust2d::input::InputBindings;

    use super::*;

    #[test]
    fn shipped_bindings_parse_and_bind_every_action() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/config/game.input.toml"
        );
        let text = std::fs::read_to_string(path).unwrap();
        let bindings = InputBindings::<Action>::from_toml(&text).unwrap();
        for action in [
            Action::MenuUp,
            Action::MenuDown,
            Action::Confirm,
            Action::Pause,
            Action::MoveUp,
            Action::MoveDown,
            Action::MoveLeft,
            Action::MoveRight,
            Action::ZoomIn,
            Action::ZoomOut,
            Action::Dig,
            Action::DebugChunks,
        ] {
            assert!(bindings.get(action).is_some(), "{action:?} is not bound");
        }
    }
}
