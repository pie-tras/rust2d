//! Game entry point.

use bevy::prelude::*;
use game::GamePlugin;
use rust2d::prelude::*;

fn main() -> AppExit {
    App::new()
        .add_plugins(Rust2dPlugin {
            window: WindowConfig {
                title: "rust2d".to_owned(),
                ..default()
            },
            camera: CameraConfig::default(),
        })
        .add_plugins(GamePlugin)
        .run()
}
