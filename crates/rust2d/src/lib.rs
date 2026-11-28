//! `rust2d`: a Bevy framework for "2D" games rendered with 3D geometry.
//!
//! Games built on this crate are viewed through an orthographic camera tilted
//! toward the ground, in the style of Enter the Gungeon or Core Keeper. The
//! world is real 3D geometry (floors are horizontal quads, walls are boxes of
//! which only the top and front faces are visible), which lets us use real
//! lights, shadows and depth sorting while keeping a pixel-art look.
//!
//! Add [`Rust2dPlugin`] to an empty [`App`] to get a configured window, the
//! [`state::AppState`] machine, a data-driven asset manifest, input bindings
//! and the main camera.

pub mod camera;
pub mod chunk;
pub mod input;
pub mod loading;
pub mod manifest;
pub mod prelude;
pub mod render;
pub mod state;
pub mod window;

use std::time::Duration;

use bevy::prelude::*;

use crate::{camera::CameraConfig, window::WindowConfig};

/// Sets up Bevy's default plugins and every framework plugin.
///
/// This adds [`DefaultPlugins`] itself, so it should be the first plugin
/// added to the app.
#[derive(Debug, Clone)]
pub struct Rust2dPlugin {
    /// Primary window settings.
    pub window: WindowConfig,
    /// Main camera settings.
    pub camera: CameraConfig,
    /// Background color behind everything.
    pub clear_color: Color,
    /// Shortest time the loading screen is shown, so it doesn't just flash.
    pub min_loading_time: Duration,
}

impl Default for Rust2dPlugin {
    fn default() -> Self {
        Self {
            window: WindowConfig::default(),
            camera: CameraConfig::default(),
            clear_color: Color::srgb(0.05, 0.05, 0.08),
            min_loading_time: Duration::from_secs(1),
        }
    }
}

impl Plugin for Rust2dPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(
            DefaultPlugins
                .set(self.window.window_plugin())
                // Pixel art must be sampled without filtering.
                .set(ImagePlugin::default_nearest()),
        )
        .insert_resource(ClearColor(self.clear_color))
        .add_plugins((
            state::StatePlugin,
            loading::LoadingPlugin {
                min_duration: self.min_loading_time,
            },
            window::WindowManagementPlugin::new(&self.window),
            camera::CameraPlugin::new(self.camera.clone()),
        ));
    }
}
