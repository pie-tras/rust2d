//! The game's assets, listed in `assets/config/game.assets.toml`.

use bevy::prelude::*;
use rust2d::prelude::*;

/// Path of the asset manifest, relative to the assets folder.
pub const MANIFEST_PATH: &str = "config/game.assets.toml";

/// Loads the asset manifest.
#[derive(Debug, Default)]
pub struct AssetsPlugin;

impl Plugin for AssetsPlugin {
    fn build(&self, app: &mut App) {
        app.load_asset_manifest(MANIFEST_PATH)
            .add_systems(OnExit(AppState::Loading), log_manifest);
    }
}

fn log_manifest(manifest: Manifest) {
    if manifest.get().is_some() {
        info!("asset manifest loaded from {MANIFEST_PATH}");
    } else {
        error!("asset manifest {MANIFEST_PATH} failed to load; see errors above");
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use rust2d::manifest::{ManifestFile, atlas_grid};

    use super::*;

    fn assets_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../assets")
    }

    /// Width and height from a PNG's IHDR chunk.
    fn png_size(bytes: &[u8]) -> UVec2 {
        assert_eq!(bytes.get(..8), Some(&b"\x89PNG\r\n\x1a\n"[..]), "not a PNG");
        let be = |at: usize| {
            u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        UVec2::new(be(16), be(20))
    }

    #[test]
    fn shipped_manifest_is_valid() {
        let dir = assets_dir();
        let text = std::fs::read_to_string(dir.join(MANIFEST_PATH)).unwrap();
        let file = ManifestFile::from_toml(&text).unwrap();

        for (name, path) in &file.images {
            assert!(dir.join(path).is_file(), "image `{name}`: {path} not found");
        }
        for (name, entry) in &file.atlases {
            let bytes = std::fs::read(dir.join(&entry.image))
                .unwrap_or_else(|err| panic!("atlas `{name}`: {}: {err}", entry.image));
            let size = png_size(&bytes);
            assert!(
                atlas_grid(name, size, UVec2::from(entry.tile_size)).is_ok(),
                "atlas `{name}`: {size} does not split into {:?} tiles",
                entry.tile_size
            );
        }
    }
}
