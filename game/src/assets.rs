//! Assets loaded before the main menu.

use bevy::{asset::UntypedAssetId, prelude::*};
use rust2d::prelude::*;

/// Textures from `assets/texture`.
#[derive(Resource, Debug)]
pub struct TextureAssets {
    /// Floor tile atlas (8x8 px tiles).
    pub floor: Handle<Image>,
    /// Wall tile atlas (8x8 px tiles).
    pub wall: Handle<Image>,
    /// Wall shadow / ambient-occlusion tiles.
    pub shadow_tiles: Handle<Image>,
    /// Item atlas.
    pub items: Handle<Image>,
    /// Player animation strip.
    pub player: Handle<Image>,
    /// Zombie animation strip.
    pub zombie: Handle<Image>,
    /// Sheep animation strip.
    pub sheep: Handle<Image>,
    /// Boat sprite.
    pub boat: Handle<Image>,
}

impl FromWorld for TextureAssets {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        Self {
            floor: server.load("texture/floor.png"),
            wall: server.load("texture/wall.png"),
            shadow_tiles: server.load("texture/shadow_tiles.png"),
            items: server.load("texture/items.png"),
            player: server.load("texture/player.png"),
            zombie: server.load("texture/zombie.png"),
            sheep: server.load("texture/sheep.png"),
            boat: server.load("texture/boat.png"),
        }
    }
}

impl AssetCollection for TextureAssets {
    fn asset_ids(&self) -> Vec<UntypedAssetId> {
        [
            &self.floor,
            &self.wall,
            &self.shadow_tiles,
            &self.items,
            &self.player,
            &self.zombie,
            &self.sheep,
            &self.boat,
        ]
        .into_iter()
        .map(|handle| handle.id().untyped())
        .collect()
    }
}

/// Registers the game's asset collections.
#[derive(Debug, Default)]
pub struct AssetsPlugin;

impl Plugin for AssetsPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset_collection::<TextureAssets>();
    }
}
