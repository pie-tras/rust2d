//! Data-driven asset manifest.
//!
//! Instead of hand-writing a resource full of handles, a game lists its assets
//! in a `*.assets.toml` file:
//!
//! ```toml
//! [images]
//! boat = "texture/boat.png"
//!
//! [atlases.floor]
//! image = "texture/floor.png"
//! tile_size = [8, 8]          # columns and rows come from the image size
//! ```
//!
//! Register it with [`ManifestAppExt::load_asset_manifest`]. Every listed file
//! is loaded as part of the manifest, and the app stays in
//! [`AppState::Loading`](crate::state::AppState) until all of them are ready.
//! A missing file, or an image that does not divide into whole tiles, fails
//! the manifest load with an error naming the entry.
//!
//! Look assets up by name with the [`Manifest`] system param.

use std::collections::BTreeMap;

use bevy::{
    asset::{AssetLoader, LoadContext, LoadDirectError, io::Reader},
    ecs::system::SystemParam,
    platform::collections::HashMap,
    prelude::*,
    reflect::TypePath,
};
use serde::Deserialize;

use crate::loading::LoadingQueue;

/// The manifest file as written on disk.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestFile {
    /// Plain images: name -> path relative to the assets folder.
    #[serde(default)]
    pub images: BTreeMap<String, String>,
    /// Spritesheets split into a grid of equally sized tiles.
    #[serde(default)]
    pub atlases: BTreeMap<String, AtlasEntry>,
}

impl ManifestFile {
    /// Parses a manifest from TOML text.
    ///
    /// # Errors
    ///
    /// Fails on invalid TOML or unknown fields.
    pub fn from_toml(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }
}

/// One `[atlases.<name>]` entry.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AtlasEntry {
    /// Path of the spritesheet, relative to the assets folder.
    pub image: String,
    /// Size of one tile in pixels.
    pub tile_size: [u32; 2],
}

/// A loaded spritesheet.
#[derive(Debug, Clone)]
pub struct Atlas {
    /// The whole spritesheet.
    pub image: Handle<Image>,
    /// Tile rectangles, row by row from the top left.
    pub layout: Handle<TextureAtlasLayout>,
    /// Size of one tile in pixels.
    pub tile_size: UVec2,
    /// Number of tile columns and rows.
    pub grid: UVec2,
}

impl Atlas {
    /// Index of the tile at `column`, `row` (from the top left).
    #[must_use]
    pub const fn index(&self, column: u32, row: u32) -> usize {
        (row * self.grid.x + column) as usize
    }

    /// Normalized UV rectangle of the tile at row-major `index`.
    #[must_use]
    pub fn uv_rect_index(&self, index: u32) -> Rect {
        let columns = self.grid.x.max(1);
        self.uv_rect(index % columns, index / columns)
    }

    /// Normalized UV rectangle of the tile at `column`, `row` (from the top
    /// left), for building meshes that sample this atlas.
    #[must_use]
    pub fn uv_rect(&self, column: u32, row: u32) -> Rect {
        let cell = Vec2::ONE / self.grid.as_vec2();
        let min = UVec2::new(column, row).as_vec2() * cell;
        Rect::from_corners(min, min + cell)
    }
}

/// A loaded manifest: every listed asset by name.
#[derive(Asset, TypePath, Debug, Default)]
pub struct AssetManifest {
    images: HashMap<String, Handle<Image>>,
    atlases: HashMap<String, Atlas>,
}

impl AssetManifest {
    /// The image named `name`.
    #[must_use]
    pub fn image(&self, name: &str) -> Option<&Handle<Image>> {
        self.images.get(name)
    }

    /// The atlas named `name`.
    #[must_use]
    pub fn atlas(&self, name: &str) -> Option<&Atlas> {
        self.atlases.get(name)
    }
}

/// Errors from loading a manifest.
#[derive(Debug)]
pub enum ManifestError {
    /// Reading the manifest file failed.
    Io(std::io::Error),
    /// The manifest is not valid UTF-8.
    Utf8(std::str::Utf8Error),
    /// The TOML is invalid or has unknown fields.
    Toml(toml::de::Error),
    /// A listed image could not be loaded.
    Image {
        /// Manifest entry name.
        name: String,
        /// The underlying error.
        source: Box<LoadDirectError>,
    },
    /// An atlas image does not split into whole, non-empty tiles.
    BadGrid {
        /// Manifest entry name.
        name: String,
        /// Image size in pixels.
        image_size: UVec2,
        /// Requested tile size in pixels.
        tile_size: UVec2,
    },
}

impl std::fmt::Display for ManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(err) => write!(f, "could not read asset manifest: {err}"),
            Self::Utf8(err) => write!(f, "asset manifest is not UTF-8: {err}"),
            Self::Toml(err) => write!(f, "invalid asset manifest: {err}"),
            Self::Image { name, source } => write!(f, "asset `{name}`: {source}"),
            Self::BadGrid {
                name,
                image_size,
                tile_size,
            } => write!(
                f,
                "atlas `{name}`: image size {image_size} is not a whole number of {tile_size} tiles"
            ),
        }
    }
}

impl std::error::Error for ManifestError {}

/// Columns and rows of `tile_size` tiles in an image of `image_size`.
///
/// # Errors
///
/// Fails if a tile dimension is zero, larger than the image, or does not
/// divide the image evenly.
pub fn atlas_grid(name: &str, image_size: UVec2, tile_size: UVec2) -> Result<UVec2, ManifestError> {
    let fits = tile_size.cmpgt(UVec2::ZERO).all()
        && tile_size.cmple(image_size).all()
        && (image_size % tile_size.max(UVec2::ONE)) == UVec2::ZERO;
    if fits {
        Ok(image_size / tile_size)
    } else {
        Err(ManifestError::BadGrid {
            name: name.to_owned(),
            image_size,
            tile_size,
        })
    }
}

/// Loads [`AssetManifest`]s from `*.assets.toml` files.
#[derive(Debug, Default, TypePath)]
pub struct AssetManifestLoader;

async fn load_image(
    load_context: &mut LoadContext<'_>,
    name: &str,
    path: &str,
) -> Result<bevy::asset::LoadedAsset<Image>, ManifestError> {
    load_context
        .load_builder()
        .load_value::<Image>(path.to_owned())
        .await
        .map_err(|source| ManifestError::Image {
            name: name.to_owned(),
            source: Box::new(source),
        })
}

impl AssetLoader for AssetManifestLoader {
    type Asset = AssetManifest;
    type Settings = ();
    type Error = ManifestError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader
            .read_to_end(&mut bytes)
            .await
            .map_err(ManifestError::Io)?;
        let text = std::str::from_utf8(&bytes).map_err(ManifestError::Utf8)?;
        let file = ManifestFile::from_toml(text).map_err(ManifestError::Toml)?;

        let mut manifest = AssetManifest::default();
        for (name, path) in &file.images {
            let image = load_image(load_context, name, path).await?;
            let handle = load_context.add_loaded_labeled_asset(format!("image/{name}"), image);
            manifest.images.insert(name.clone(), handle);
        }
        for (name, entry) in &file.atlases {
            let image = load_image(load_context, name, &entry.image).await?;
            let tile_size = UVec2::from(entry.tile_size);
            let grid = atlas_grid(name, image.get().size(), tile_size)?;
            let layout = TextureAtlasLayout::from_grid(tile_size, grid.x, grid.y, None, None);
            let image = load_context.add_loaded_labeled_asset(format!("atlas/{name}/image"), image);
            let layout = load_context.add_labeled_asset(format!("atlas/{name}/layout"), layout);
            manifest.atlases.insert(
                name.clone(),
                Atlas {
                    image,
                    layout,
                    tile_size,
                    grid,
                },
            );
        }
        Ok(manifest)
    }

    fn extensions(&self) -> &[&str] {
        &["assets.toml"]
    }
}

/// Handle of the manifest registered with
/// [`ManifestAppExt::load_asset_manifest`].
#[derive(Resource, Debug)]
pub struct ActiveManifest(pub Handle<AssetManifest>);

/// Looks up manifest assets by name.
///
/// Lookups return `None` while the manifest is loading, if it failed to load,
/// or if the name is not in the manifest.
#[derive(SystemParam)]
pub struct Manifest<'w> {
    active: Res<'w, ActiveManifest>,
    manifests: Res<'w, Assets<AssetManifest>>,
}

impl Manifest<'_> {
    /// The loaded manifest, if ready.
    #[must_use]
    pub fn get(&self) -> Option<&AssetManifest> {
        self.manifests.get(&self.active.0)
    }

    /// The image named `name`.
    #[must_use]
    pub fn image(&self, name: &str) -> Option<Handle<Image>> {
        self.get()?.image(name).cloned()
    }

    /// The atlas named `name`.
    #[must_use]
    pub fn atlas(&self, name: &str) -> Option<Atlas> {
        self.get()?.atlas(name).cloned()
    }
}

/// Registers the asset manifest on an [`App`].
pub trait ManifestAppExt {
    /// Loads the manifest at `path` (relative to the assets folder) and waits
    /// for it, and everything it lists, during
    /// [`AppState::Loading`](crate::state::AppState).
    fn load_asset_manifest(&mut self, path: &'static str) -> &mut Self;
}

impl ManifestAppExt for App {
    fn load_asset_manifest(&mut self, path: &'static str) -> &mut Self {
        self.init_asset::<AssetManifest>()
            .init_asset_loader::<AssetManifestLoader>();
        let handle = self
            .world()
            .resource::<AssetServer>()
            .load::<AssetManifest>(path);
        self.world_mut()
            .resource_mut::<LoadingQueue>()
            .extend([handle.id().untyped()]);
        self.insert_resource(ActiveManifest(handle))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_manifest() {
        let file = ManifestFile::from_toml(
            r#"
            [images]
            boat = "texture/boat.png"

            [atlases.floor]
            image = "texture/floor.png"
            tile_size = [8, 8]
            "#,
        )
        .unwrap();
        assert_eq!(file.images["boat"], "texture/boat.png");
        assert_eq!(file.atlases["floor"].image, "texture/floor.png");
        assert_eq!(file.atlases["floor"].tile_size, [8, 8]);
    }

    #[test]
    fn rejects_unknown_fields() {
        assert!(ManifestFile::from_toml("[sounds]\nhit = \"hit.ogg\"").is_err());
        assert!(
            ManifestFile::from_toml("[atlases.floor]\nimage = \"f.png\"\ntile = [8, 8]").is_err()
        );
    }

    #[test]
    fn grid_from_image_size() {
        let grid = atlas_grid("floor", UVec2::new(64, 32), UVec2::splat(8)).unwrap();
        assert_eq!(grid, UVec2::new(8, 4));
    }

    #[test]
    fn rejects_bad_grids() {
        for tile in [
            UVec2::ZERO,
            UVec2::new(8, 0),
            UVec2::splat(7),
            UVec2::splat(128),
        ] {
            assert!(
                atlas_grid("floor", UVec2::splat(64), tile).is_err(),
                "tile size {tile} should not fit a 64x64 image"
            );
        }
    }

    #[test]
    fn atlas_index_is_row_major() {
        let atlas = Atlas {
            image: Handle::default(),
            layout: Handle::default(),
            tile_size: UVec2::splat(8),
            grid: UVec2::new(8, 4),
        };
        assert_eq!(atlas.index(0, 0), 0);
        assert_eq!(atlas.index(3, 0), 3);
        assert_eq!(atlas.index(1, 2), 17);
    }

    #[test]
    fn atlas_uv_rect() {
        let atlas = Atlas {
            image: Handle::default(),
            layout: Handle::default(),
            tile_size: UVec2::splat(8),
            grid: UVec2::new(8, 4),
        };
        assert_eq!(atlas.uv_rect(0, 0), Rect::new(0.0, 0.0, 0.125, 0.25));
        assert_eq!(atlas.uv_rect(7, 3), Rect::new(0.875, 0.75, 1.0, 1.0));
        assert_eq!(atlas.uv_rect_index(17), atlas.uv_rect(1, 2));
    }
}
