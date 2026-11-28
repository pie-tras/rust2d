//! Temporary test scene for checking the camera, lighting and wall rendering.
//!
//! Floor and walls are batched meshes textured from the `floor` and `wall`
//! atlases: each floor tile picks a grass variant, walls use wall (0, 0). This gets replaced by the chunked tile world.
//!
//! Move the camera focus with the `move_*` actions and zoom with
//! `zoom_in` / `zoom_out` to check camera smoothing.

use bevy::{light::NotShadowCaster, prelude::*};
use rust2d::{prelude::*, render};

use crate::input::Action;

/// Spawns the debug scene in [`AppState::InGame`].
#[derive(Debug, Default)]
pub struct DebugScenePlugin;

impl Plugin for DebugScenePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), spawn_scene)
            .add_systems(
                Update,
                (orbit_light, move_camera, zoom_camera).in_set(GameplaySystems),
            );
    }
}

#[derive(Component)]
struct OrbitingLight;

/// Floor covers tiles `-FLOOR_HALF..FLOOR_HALF` on both axes.
const FLOOR_HALF: i32 = 12;
/// Grass variants are floor atlas tiles (0, 0) through (2, 0).
const GRASS_VARIANTS: u32 = 3;
const GRASS_SEED: u32 = 1;
const CAMERA_SPEED: f32 = 6.0;
const ZOOM_SPEED: f32 = 2.0;

/// Material for one atlas: lit, fully rough, sampling the atlas image.
fn atlas_material(atlas: &Atlas) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(atlas.image.clone()),
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        ..default()
    }
}

fn spawn_scene(
    mut commands: Commands,
    manifest: Manifest,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut camera: ResMut<CameraTarget>,
) {
    camera.snap_to(Vec3::ZERO);

    let (Some(floor_atlas), Some(wall_atlas)) = (manifest.atlas("floor"), manifest.atlas("wall"))
    else {
        error!("debug scene needs the `floor` and `wall` atlases from the asset manifest");
        return;
    };
    // Test: floors pick one of the grass variants in row 0, columns
    // 0..GRASS_VARIANTS; every wall face uses wall tile (0, 0).
    let wall_uv = wall_atlas.uv_rect(0, 0);

    // One batched mesh for the whole floor.
    let mut floor = render::TileMeshBuilder::new();
    for z in -FLOOR_HALF..FLOOR_HALF {
        for x in -FLOOR_HALF..FLOOR_HALF {
            let tile = IVec2::new(x, z);
            let variant = render::tile_variant(tile, GRASS_SEED, GRASS_VARIANTS);
            floor.floor(tile, floor_atlas.uv_rect(variant, 0));
        }
    }
    commands.spawn((
        DespawnOnExit(AppState::InGame),
        Mesh3d(meshes.add(floor.build())),
        MeshMaterial3d(materials.add(atlas_material(&floor_atlas))),
    ));

    // A wall segment along the north edge and a few free-standing pillars,
    // batched into one mesh of top and front faces only. A full cube per
    // wall on the shadow layer makes them cast shadows as if solid.
    let north_wall = (-6..=6).map(|x| IVec2::new(x, -4));
    let pillars = [IVec2::new(-3, 1), IVec2::new(2, 2), IVec2::new(4, -1)];
    let wall_tiles: Vec<IVec2> = north_wall.chain(pillars).collect();

    let mut walls = render::TileMeshBuilder::new();
    for &tile in &wall_tiles {
        walls.wall(tile, 1.0, wall_uv, wall_uv);
    }
    commands.spawn((
        DespawnOnExit(AppState::InGame),
        Mesh3d(meshes.add(walls.build())),
        MeshMaterial3d(materials.add(atlas_material(&wall_atlas))),
        NotShadowCaster,
    ));

    let shadow_block = meshes.add(Cuboid::from_length(1.0));
    let shadow_material = materials.add(StandardMaterial::default());
    for tile in wall_tiles {
        commands.spawn((
            DespawnOnExit(AppState::InGame),
            Mesh3d(shadow_block.clone()),
            MeshMaterial3d(shadow_material.clone()),
            render::shadow_layers(),
            Transform::from_translation(tile_center(tile) + Vec3::Y * 0.5),
        ));
    }

    commands.spawn((
        DespawnOnExit(AppState::InGame),
        OrbitingLight,
        PointLight {
            color: Color::srgb(1.0, 0.85, 0.6),
            intensity: 200_000.0,
            range: 20.0,
            shadow_maps_enabled: true,
            ..default()
        },
        render::light_layers(),
        Transform::from_xyz(0.0, 2.0, 0.0),
    ));
}

fn tile_center(tile: IVec2) -> Vec3 {
    #[expect(clippy::cast_precision_loss, reason = "tile coordinates are small")]
    Vec3::new(tile.x as f32 + 0.5, 0.0, tile.y as f32 + 0.5)
}

fn orbit_light(time: Res<Time>, mut lights: Query<&mut Transform, With<OrbitingLight>>) {
    let angle = time.elapsed_secs() * 0.5;
    for mut transform in &mut lights {
        transform.translation = Vec3::new(angle.cos() * 4.0, 2.0, angle.sin() * 4.0);
    }
}

fn move_camera(
    time: Res<Time>,
    actions: Res<ActionState<Action>>,
    mut camera: ResMut<CameraTarget>,
) {
    let axis = |positive, negative| {
        f32::from(u8::from(actions.pressed(positive)))
            - f32::from(u8::from(actions.pressed(negative)))
    };
    let direction = Vec3::new(
        axis(Action::MoveRight, Action::MoveLeft),
        0.0,
        axis(Action::MoveDown, Action::MoveUp),
    );
    if direction != Vec3::ZERO {
        camera.focus += direction.normalize() * CAMERA_SPEED * time.delta_secs();
    }
}

fn zoom_camera(
    time: Res<Time>,
    actions: Res<ActionState<Action>>,
    mut camera: ResMut<CameraTarget>,
) {
    let factor = ZOOM_SPEED.powf(time.delta_secs());
    if actions.pressed(Action::ZoomIn) {
        camera.zoom_by(factor);
    }
    if actions.pressed(Action::ZoomOut) {
        camera.zoom_by(factor.recip());
    }
}
