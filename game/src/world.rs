//! World generation for the test world.
//!
//! Chunks are generated from a hash of their tile coordinates, so a chunk
//! that is unloaded unmodified comes back exactly the same.

use bevy::prelude::*;
use rust2d::{
    chunk::{ChunkConfig, chunk_tile},
    prelude::*,
    render::tile_variant,
};

/// World seed.
const SEED: u32 = 1;
/// Grass variants are floor atlas tiles `0..GRASS_VARIANTS` of row 0.
const GRASS_VARIANTS: u32 = 3;
/// Percent of tiles that get a wall.
const WALL_PERCENT: u32 = 18;
/// One in this many chunks gets a torch.
const TORCH_ONE_IN: u32 = 2;
/// Tiles around the origin kept clear so the player starts in the open.
const SPAWN_CLEAR_RADIUS: i32 = 1;

/// Generates chunk `coord`.
#[must_use]
pub fn generate_chunk(coord: ChunkCoord, size: u32) -> ChunkData {
    let mut data = ChunkData::new(size);
    for z in 0..size {
        for x in 0..size {
            let local = UVec2::new(x, z);
            let tile = chunk_tile(coord, local, size);
            let in_spawn = tile.abs().max_element() <= SPAWN_CLEAR_RADIUS;
            let wall = !in_spawn && tile_variant(tile, SEED.wrapping_add(1), 100) < WALL_PERCENT;
            if let Some(target) = data.tile_mut(local) {
                *target = Tile {
                    floor: u16::try_from(tile_variant(tile, SEED, GRASS_VARIANTS)).unwrap_or(0),
                    wall: wall.then_some(0),
                };
            }
        }
    }

    if tile_variant(coord.0, SEED.wrapping_add(2), TORCH_ONE_IN) == 0 {
        // A torch over the chunk's center tile, which is kept clear.
        let center = UVec2::splat(size / 2);
        if let Some(target) = data.tile_mut(center) {
            target.wall = None;
        }
        let half = center.as_vec2() + 0.5;
        data.lights.push(ChunkLight {
            position: Vec3::new(half.x, 1.5, half.y),
            color: Color::srgb(1.0, 0.55, 0.25),
            intensity: 60_000.0,
            range: 8.0,
        });
    }
    data
}

/// Streams the generated world.
#[derive(Debug, Default)]
pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ChunkGenerator::new(generate_chunk))
            .add_plugins(ChunkPlugin {
                config: ChunkConfig::default(),
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_is_deterministic() {
        for coord in [IVec2::ZERO, IVec2::new(-3, 7), IVec2::new(12, -1)] {
            assert_eq!(
                generate_chunk(ChunkCoord(coord), 8),
                generate_chunk(ChunkCoord(coord), 8)
            );
        }
    }

    #[test]
    fn spawn_is_clear_and_walls_are_sparse() {
        let mut walls = 0;
        for cz in -1..=0 {
            for cx in -1..=0 {
                let coord = ChunkCoord(IVec2::new(cx, cz));
                let data = generate_chunk(coord, 8);
                for (local, tile) in data.tiles() {
                    let world = chunk_tile(coord, local, 8);
                    if tile.wall.is_some() {
                        walls += 1;
                        assert!(
                            world.abs().max_element() > SPAWN_CLEAR_RADIUS,
                            "wall at spawn {world}"
                        );
                    }
                    assert!(u32::from(tile.floor) < GRASS_VARIANTS);
                }
            }
        }
        // 256 tiles at ~18%.
        assert!((20..80).contains(&walls), "{walls} walls in 4 chunks");
    }
}
