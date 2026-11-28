//! Rendering helpers for the tilted orthographic view.
//!
//! The camera always looks from `+Z` (south) and down, so for a wall block
//! only the top (`+Y`) and front (`+Z`) faces can ever be seen. We draw only
//! those faces, but shadows still need to be cast by a solid volume or light
//! leaks through the missing sides. So each wall has two parts:
//!
//! - visible faces on [`WORLD_LAYER`], built with [`TileMeshBuilder`] and
//!   marked `NotShadowCaster`
//! - a full block on [`SHADOW_LAYER`], which the camera does not render but
//!   lights do, so it only contributes shadows
//!
//! Lights must use [`light_layers`] to see both.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::RenderLayers,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

/// Layer of everything the main camera draws.
pub const WORLD_LAYER: usize = 0;
/// Layer of shadow-only geometry: seen by lights, not by the camera.
pub const SHADOW_LAYER: usize = 1;

/// Render layers for lights: world geometry plus shadow-only casters.
#[must_use]
pub fn light_layers() -> RenderLayers {
    RenderLayers::from_layers(&[WORLD_LAYER, SHADOW_LAYER])
}

/// Render layers for shadow-only geometry.
#[must_use]
pub fn shadow_layers() -> RenderLayers {
    RenderLayers::layer(SHADOW_LAYER)
}

/// Builds one batched mesh out of tile faces.
///
/// Tile `(x, z)` covers `x..x + 1` by `z..z + 1` on the ground plane. Each face
/// takes a UV rectangle, normally from [`Atlas::uv_rect`](crate::manifest::Atlas::uv_rect),
/// so a whole area can be drawn from one spritesheet in a single draw call.
/// The image's top edge maps to the north (`-Z`) edge of floor and wall-top
/// faces, and to the top edge of wall fronts.
#[derive(Debug, Default)]
pub struct TileMeshBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl TileMeshBuilder {
    /// An empty builder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the floor face of `tile`.
    pub fn floor(&mut self, tile: IVec2, uv: Rect) -> &mut Self {
        let [x, z] = tile_corner(tile);
        self.quad(
            [
                [x, 0.0, z + 1.0],
                [x + 1.0, 0.0, z + 1.0],
                [x + 1.0, 0.0, z],
                [x, 0.0, z],
            ],
            Vec3::Y,
            uv,
        )
    }

    /// Adds the visible faces of a wall block of `height` on `tile`: its top
    /// and its front (`+Z`). The other faces can never be seen by the camera.
    pub fn wall(&mut self, tile: IVec2, height: f32, top_uv: Rect, front_uv: Rect) -> &mut Self {
        let [x, z] = tile_corner(tile);
        let (h, s) = (height, z + 1.0);
        self.quad(
            [[x, h, s], [x + 1.0, h, s], [x + 1.0, h, z], [x, h, z]],
            Vec3::Y,
            top_uv,
        )
        .quad(
            [[x, 0.0, s], [x + 1.0, 0.0, s], [x + 1.0, h, s], [x, h, s]],
            Vec3::Z,
            front_uv,
        )
    }

    /// Adds all six faces of a 1x`height`x1 block on `tile`. Used for
    /// shadow-only volumes, so the UVs are irrelevant.
    pub fn block(&mut self, tile: IVec2, height: f32) -> &mut Self {
        let [x0, z0] = tile_corner(tile);
        let (x1, z1, h) = (x0 + 1.0, z0 + 1.0, height);
        let uv = Rect::new(0.0, 0.0, 1.0, 1.0);
        self.quad(
            [[x0, h, z1], [x1, h, z1], [x1, h, z0], [x0, h, z0]],
            Vec3::Y,
            uv,
        )
        .quad(
            [[x0, 0.0, z0], [x1, 0.0, z0], [x1, 0.0, z1], [x0, 0.0, z1]],
            Vec3::NEG_Y,
            uv,
        )
        .quad(
            [[x0, 0.0, z1], [x1, 0.0, z1], [x1, h, z1], [x0, h, z1]],
            Vec3::Z,
            uv,
        )
        .quad(
            [[x1, 0.0, z0], [x0, 0.0, z0], [x0, h, z0], [x1, h, z0]],
            Vec3::NEG_Z,
            uv,
        )
        .quad(
            [[x1, 0.0, z1], [x1, 0.0, z0], [x1, h, z0], [x1, h, z1]],
            Vec3::X,
            uv,
        )
        .quad(
            [[x0, 0.0, z0], [x0, 0.0, z1], [x0, h, z1], [x0, h, z0]],
            Vec3::NEG_X,
            uv,
        )
    }

    /// True if nothing has been added.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// Number of quads added so far.
    #[must_use]
    pub fn quad_count(&self) -> usize {
        self.positions.len() / 4
    }

    /// Adds a quad. Corners go counter-clockwise seen from the front,
    /// starting bottom-left of the texture.
    fn quad(&mut self, corners: [[f32; 3]; 4], normal: Vec3, uv: Rect) -> &mut Self {
        let base = u32::try_from(self.positions.len()).unwrap_or(u32::MAX);
        self.positions.extend(corners);
        self.normals.extend([normal.to_array(); 4]);
        self.uvs.extend([
            [uv.min.x, uv.max.y],
            [uv.max.x, uv.max.y],
            [uv.max.x, uv.min.y],
            [uv.min.x, uv.min.y],
        ]);
        self.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        self
    }

    /// Finishes the mesh.
    #[must_use]
    pub fn build(&self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs.clone())
        .with_inserted_indices(Indices::U32(self.indices.clone()))
    }
}

/// Picks one of `count` variants for `tile`, scattered but stable: the same
/// tile and `seed` always give the same result, so re-meshing a chunk never
/// reshuffles its tiles. Returns `0` when `count` is `0`.
#[must_use]
pub fn tile_variant(tile: IVec2, seed: u32, count: u32) -> u32 {
    if count == 0 {
        return 0;
    }
    // Hash the coordinates (a "lowbias32" style integer mix).
    let mut h = tile.x.cast_unsigned().wrapping_mul(0x8da6_b343)
        ^ tile.y.cast_unsigned().wrapping_mul(0xd816_3841)
        ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    h % count
}

fn tile_corner(tile: IVec2) -> [f32; 2] {
    #[expect(
        clippy::cast_precision_loss,
        reason = "tile coordinates are far below 2^24"
    )]
    [tile.x as f32, tile.y as f32]
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    fn triangle_normals(mesh: &Mesh) -> Vec<Vec3> {
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("mesh has no positions");
        };
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("mesh has no indices");
        };
        indices
            .chunks(3)
            .map(|tri| {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(positions[tri[i] as usize]));
                (b - a).cross(c - a).normalize()
            })
            .collect()
    }

    #[test]
    fn faces_wind_toward_the_camera() {
        let uv = Rect::new(0.0, 0.0, 1.0, 1.0);
        let mut builder = TileMeshBuilder::new();
        builder
            .floor(IVec2::new(-2, 3), uv)
            .wall(IVec2::ZERO, 1.0, uv, uv);
        assert_eq!(builder.quad_count(), 3);
        assert_eq!(
            triangle_normals(&builder.build()),
            [Vec3::Y, Vec3::Y, Vec3::Y, Vec3::Y, Vec3::Z, Vec3::Z],
            "floor and wall tops must face up, wall fronts south"
        );
    }

    #[test]
    fn block_faces_point_outward() {
        let mut builder = TileMeshBuilder::new();
        builder.block(IVec2::new(3, -2), 1.0);
        let normals = triangle_normals(&builder.build());
        let faces: Vec<Vec3> = normals.chunks(2).map(|pair| pair[0]).collect();
        assert_eq!(
            faces,
            [
                Vec3::Y,
                Vec3::NEG_Y,
                Vec3::Z,
                Vec3::NEG_Z,
                Vec3::X,
                Vec3::NEG_X
            ]
        );
        assert!(normals.chunks(2).all(|pair| pair[0] == pair[1]));
    }

    #[test]
    fn tile_variants_are_stable_and_spread() {
        let mut counts = [0_u32; 3];
        for z in -16..16 {
            for x in -16..16 {
                let tile = IVec2::new(x, z);
                let variant = tile_variant(tile, 7, 3);
                assert_eq!(variant, tile_variant(tile, 7, 3), "variant must be stable");
                counts[variant as usize] += 1;
            }
        }
        // 1024 tiles over 3 variants: each should get a fair share.
        for (variant, count) in counts.iter().enumerate() {
            assert!(
                (250..430).contains(count),
                "variant {variant} picked {count} times out of 1024"
            );
        }
        assert_eq!(tile_variant(IVec2::ONE, 0, 0), 0);
    }

    #[test]
    fn image_top_maps_north() {
        let uv = Rect::new(0.25, 0.5, 0.375, 0.625);
        let mut builder = TileMeshBuilder::new();
        builder.floor(IVec2::new(4, 7), uv);
        let mesh = builder.build();
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("mesh has no positions");
        };
        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("mesh has no uvs");
        };
        for (position, uv_coord) in positions.iter().zip(uvs) {
            let north = (position[2] - 7.0).abs() < f32::EPSILON;
            let expected_v = if north { uv.min.y } else { uv.max.y };
            assert!(
                (uv_coord[1] - expected_v).abs() < f32::EPSILON,
                "vertex {position:?} has v {} instead of {expected_v}",
                uv_coord[1]
            );
        }
    }
}
