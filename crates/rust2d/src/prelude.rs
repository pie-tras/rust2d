//! Commonly used framework types. `use rust2d::prelude::*;`

pub use crate::{
    Rust2dPlugin,
    camera::{CameraConfig, CameraFocus, MainCamera},
    loading::{AssetCollection, AssetCollectionAppExt, LoadingQueue},
    state::{AppState, GamePhase, GameplaySystems, Simulating},
    window::{WindowConfig, WindowSettings},
};
