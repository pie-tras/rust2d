//! Primary window configuration and runtime window management.
//!
//! [`WindowConfig`] describes the window at startup. At runtime the
//! [`WindowSettings`] resource is the source of truth for user-facing options
//! (fullscreen, vsync); change it from a settings menu or keybind and the
//! primary window is updated to match.
//!
//! Default keybinds: `F11` or `Alt+Enter` toggles fullscreen.

use bevy::{
    prelude::*,
    window::{PresentMode, PrimaryWindow, WindowFocused, WindowMode, WindowResolution},
};

use crate::state::GamePhase;

/// Startup configuration for the primary window.
#[derive(Debug, Clone)]
pub struct WindowConfig {
    /// Window title.
    pub title: String,
    /// Initial logical size of the window.
    pub size: UVec2,
    /// Smallest logical size the window can be resized to.
    pub min_size: UVec2,
    /// Initial runtime settings.
    pub settings: WindowSettings,
    /// Pause the game when the window loses focus.
    pub pause_on_focus_loss: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "rust2d".to_owned(),
            size: UVec2::new(1280, 720),
            min_size: UVec2::new(640, 360),
            settings: WindowSettings::default(),
            pause_on_focus_loss: true,
        }
    }
}

impl WindowConfig {
    pub(crate) fn window_plugin(&self) -> WindowPlugin {
        let mut window = Window {
            title: self.title.clone(),
            name: Some(self.title.clone()),
            resolution: WindowResolution::new(self.size.x, self.size.y),
            resize_constraints: WindowResizeConstraints {
                #[expect(clippy::cast_precision_loss, reason = "window sizes fit in f32")]
                min_width: self.min_size.x as f32,
                #[expect(clippy::cast_precision_loss, reason = "window sizes fit in f32")]
                min_height: self.min_size.y as f32,
                ..default()
            },
            ..default()
        };
        self.settings.apply_to(&mut window);
        WindowPlugin {
            primary_window: Some(window),
            ..default()
        }
    }
}

/// User-facing window options. Mutate this resource to change the window.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct WindowSettings {
    /// Borderless fullscreen on the current monitor.
    pub fullscreen: bool,
    /// Sync presentation to the display refresh rate.
    pub vsync: bool,
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self {
            fullscreen: false,
            vsync: true,
        }
    }
}

impl WindowSettings {
    /// Writes these settings onto a [`Window`].
    pub fn apply_to(&self, window: &mut Window) {
        window.mode = if self.fullscreen {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        } else {
            WindowMode::Windowed
        };
        window.present_mode = if self.vsync {
            PresentMode::AutoVsync
        } else {
            PresentMode::AutoNoVsync
        };
    }
}

/// Keeps the primary window in sync with [`WindowSettings`] and handles
/// window keybinds.
#[derive(Debug)]
pub struct WindowManagementPlugin {
    settings: WindowSettings,
    pause_on_focus_loss: bool,
}

impl WindowManagementPlugin {
    /// Creates the plugin from the startup config.
    #[must_use]
    pub fn new(config: &WindowConfig) -> Self {
        Self {
            settings: config.settings.clone(),
            pause_on_focus_loss: config.pause_on_focus_loss,
        }
    }
}

impl Plugin for WindowManagementPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.settings.clone()).add_systems(
            Update,
            (
                toggle_fullscreen,
                apply_window_settings.run_if(resource_changed::<WindowSettings>),
            )
                .chain(),
        );
        if self.pause_on_focus_loss {
            app.add_systems(Update, pause_on_focus_loss);
        }
    }
}

fn toggle_fullscreen(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<WindowSettings>) {
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if keys.just_pressed(KeyCode::F11) || (alt && keys.just_pressed(KeyCode::Enter)) {
        settings.fullscreen = !settings.fullscreen;
    }
}

fn apply_window_settings(
    settings: Res<WindowSettings>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
) {
    settings.apply_to(&mut window);
}

fn pause_on_focus_loss(
    mut focus: MessageReader<WindowFocused>,
    phase: Option<Res<State<GamePhase>>>,
    mut next_phase: ResMut<NextState<GamePhase>>,
) {
    let lost_focus = focus.read().any(|event| !event.focused);
    if lost_focus && phase.is_some_and(|phase| **phase == GamePhase::Running) {
        next_phase.set(GamePhase::Paused);
    }
}
