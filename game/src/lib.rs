//! The example top-down game built on [`rust2d`].

pub mod assets;
pub mod debug_scene;
pub mod input;
pub mod menu;
pub mod world;

use bevy::prelude::*;

/// All game-specific plugins. Add after [`rust2d::Rust2dPlugin`].
#[derive(Debug, Default)]
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            input::InputPlugin,
            assets::AssetsPlugin,
            menu::MenuPlugin,
            world::WorldPlugin,
            debug_scene::DebugScenePlugin,
        ));
    }
}
