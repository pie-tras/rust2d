//! Commonly used framework types. `use rust2d::prelude::*;`

pub use crate::{
    Rust2dPlugin,
    camera::{CameraConfig, CameraTarget, MainCamera},
    chunk::{
        ChunkAnchor, ChunkAtlases, ChunkConfig, ChunkCoord, ChunkData, ChunkGenerator, ChunkLight,
        ChunkPlugin, Tile, TileWorld,
    },
    input::{ActionState, InputActionAppExt, action_just_pressed, action_pressed},
    loading::LoadingQueue,
    manifest::{Atlas, Manifest, ManifestAppExt},
    state::{AppState, GamePhase, GameplaySystems, Simulating},
    window::{WindowConfig, WindowSettings},
};
