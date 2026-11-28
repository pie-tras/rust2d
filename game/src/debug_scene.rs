//! Temporary test scene for checking the camera angle and lighting.
//!
//! Plain colored meshes, no textures. This gets replaced by the chunked
//! floor/wall world.

use bevy::prelude::*;
use rust2d::prelude::*;

/// Spawns the debug scene in [`AppState::InGame`].
#[derive(Debug, Default)]
pub struct DebugScenePlugin;

impl Plugin for DebugScenePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), spawn_scene)
            .add_systems(Update, orbit_light.in_set(GameplaySystems));
    }
}

#[derive(Component)]
struct OrbitingLight;

const FLOOR_SIZE: f32 = 24.0;

fn spawn_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut focus: ResMut<CameraFocus>,
) {
    **focus = Vec3::ZERO;

    commands.spawn((
        DespawnOnExit(AppState::InGame),
        Mesh3d(meshes.add(Plane3d::default().mesh().size(FLOOR_SIZE, FLOOR_SIZE))),
        MeshMaterial3d(materials.add(Color::srgb(0.35, 0.3, 0.25))),
    ));

    // A wall segment along the north edge and a few free-standing pillars.
    let wall = meshes.add(Cuboid::from_length(1.0));
    let wall_material = materials.add(Color::srgb(0.45, 0.45, 0.5));
    let north_wall = (-6..=6).map(|x| IVec2::new(x, -4));
    let pillars = [IVec2::new(-3, 1), IVec2::new(2, 2), IVec2::new(4, -1)];
    for tile in north_wall.chain(pillars) {
        commands.spawn((
            DespawnOnExit(AppState::InGame),
            Mesh3d(wall.clone()),
            MeshMaterial3d(wall_material.clone()),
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
