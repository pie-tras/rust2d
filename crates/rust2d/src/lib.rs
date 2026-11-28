//! `rust2d`: a Bevy framework for "2D" games rendered with 3D geometry.
//!
//! Games built on this crate are viewed through an orthographic camera tilted
//! toward the ground, in the style of Enter the Gungeon or Core Keeper. The
//! world is real 3D geometry (floors are horizontal quads, walls are boxes of
//! which only the top and front faces are visible), which lets us use real
//! lights, shadows and depth sorting while keeping a pixel-art look.
//!
//! Add [`Rust2dPlugin`] to an empty [`App`] to get a configured window, the
//! [`state::AppState`] machine, asset loading and the main camera.

pub mod camera;
pub mod loading;
pub mod prelude;
pub mod state;
pub mod window;

use bevy::prelude::*;

use crate::{camera::CameraConfig, window::WindowConfig};

/// Sets up Bevy's default plugins and every framework plugin.
///
/// This adds [`DefaultPlugins`] itself, so it should be the first plugin
/// added to the app.
#[derive(Debug, Clone, Default)]
pub struct Rust2dPlugin {
    /// Primary window settings.
    pub window: WindowConfig,
    /// Main camera settings.
    pub camera: CameraConfig,
}

impl Plugin for Rust2dPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(
            DefaultPlugins
                .set(self.window.window_plugin())
                // Pixel art must be sampled without filtering.
                .set(ImagePlugin::default_nearest()),
        )
        .add_plugins((
            state::StatePlugin,
            loading::LoadingPlugin,
            window::WindowManagementPlugin::new(&self.window),
            camera::CameraPlugin::new(self.camera.clone()),
        ));
    }
}
