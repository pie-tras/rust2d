//! Menu input shared by keyboard and every connected gamepad, so any local
//! player can drive menus. Usable directly as run conditions.

use bevy::prelude::*;

fn any_gamepad_just_pressed(gamepads: &Query<&Gamepad>, button: GamepadButton) -> bool {
    gamepads.iter().any(|gamepad| gamepad.just_pressed(button))
}

/// Confirm / start: `Enter`, `Space`, or gamepad `South` (A / Cross).
#[must_use]
pub fn confirm_pressed(keys: Res<ButtonInput<KeyCode>>, gamepads: Query<&Gamepad>) -> bool {
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    // Alt+Enter is reserved for fullscreen.
    (!alt && keys.just_pressed(KeyCode::Enter))
        || keys.just_pressed(KeyCode::Space)
        || any_gamepad_just_pressed(&gamepads, GamepadButton::South)
}

/// Back / pause: `Escape`, or gamepad `Start`.
#[must_use]
pub fn pause_pressed(keys: Res<ButtonInput<KeyCode>>, gamepads: Query<&Gamepad>) -> bool {
    keys.just_pressed(KeyCode::Escape) || any_gamepad_just_pressed(&gamepads, GamepadButton::Start)
}

/// Quit to menu / exit: `Q`, or gamepad `Select`.
#[must_use]
pub fn quit_pressed(keys: Res<ButtonInput<KeyCode>>, gamepads: Query<&Gamepad>) -> bool {
    keys.just_pressed(KeyCode::KeyQ) || any_gamepad_just_pressed(&gamepads, GamepadButton::Select)
}
