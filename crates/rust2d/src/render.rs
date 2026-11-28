//! Rendering helpers for the tilted orthographic view.
//!
//! The camera always looks from `+Z` (south) and down, so for a wall block
//! only the top (`+Y`) and front (`+Z`) faces can ever be seen. We draw only
//! those faces, but shadows still need to be cast by a solid volume or light
//! leaks through the missing sides. So each wall has two parts:
//!
//! - visible faces on [`WORLD_LAYER`], marked `NotShadowCaster`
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

/// The visible faces of a 1x`height`x1 wall block: top and front only.
///
/// The origin is at the bottom center of the block.
#[must_use]
pub fn wall_faces_mesh(height: f32) -> Mesh {
    const H: f32 = 0.5;
    let positions = vec![
        // Top (+Y)
        [-H, height, H],
        [H, height, H],
        [H, height, -H],
        [-H, height, -H],
        // Front (+Z)
        [-H, 0.0, H],
        [H, 0.0, H],
        [H, height, H],
        [-H, height, H],
    ];
    let normals = vec![
        [0.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    ];
    let uvs = vec![
        [0.0, 1.0],
        [1.0, 1.0],
        [1.0, 0.0],
        [0.0, 0.0],
        [0.0, 1.0],
        [1.0, 1.0],
        [1.0, 0.0],
        [0.0, 0.0],
    ];
    // Counter-clockwise when viewed from outside.
    let indices = vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7];

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    #[test]
    fn wall_faces_point_up_and_south() {
        let mesh = wall_faces_mesh(1.0);
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("wall mesh has no positions");
        };
        let Some(Indices::U32(indices)) = mesh.indices() else {
            panic!("wall mesh has no indices");
        };
        let normals: Vec<Vec3> = indices
            .chunks(3)
            .map(|tri| {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(positions[tri[i] as usize]));
                (b - a).cross(c - a).normalize()
            })
            .collect();
        assert_eq!(
            normals,
            [Vec3::Y, Vec3::Y, Vec3::Z, Vec3::Z],
            "triangles must wind to face up and south"
        );
    }
}
