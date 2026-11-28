//! Temporary test scene for checking the camera, lighting and wall rendering.
//!
//! Plain colored meshes, no textures. This gets replaced by the chunked,
//! batch-rendered floor/wall world.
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

const FLOOR_SIZE: f32 = 24.0;
const CAMERA_SPEED: f32 = 6.0;
const ZOOM_SPEED: f32 = 2.0;

fn spawn_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut camera: ResMut<CameraTarget>,
) {
    camera.snap_to(Vec3::ZERO);

    commands.spawn((
        DespawnOnExit(AppState::InGame),
        Mesh3d(meshes.add(Plane3d::default().mesh().size(FLOOR_SIZE, FLOOR_SIZE))),
        MeshMaterial3d(materials.add(Color::srgb(0.35, 0.3, 0.25))),
    ));

    // A wall segment along the north edge and a few free-standing pillars.
    // Only the top and front faces are drawn; a full cube on the shadow
    // layer makes them cast shadows as if solid.
    let wall_faces = meshes.add(render::wall_faces_mesh(1.0));
    let shadow_block = meshes.add(Cuboid::from_length(1.0));
    let wall_material = materials.add(Color::srgb(0.45, 0.45, 0.5));
    let shadow_material = materials.add(StandardMaterial::default());
    let north_wall = (-6..=6).map(|x| IVec2::new(x, -4));
    let pillars = [IVec2::new(-3, 1), IVec2::new(2, 2), IVec2::new(4, -1)];
    for tile in north_wall.chain(pillars) {
        let base = tile_center(tile);
        commands.spawn((
            DespawnOnExit(AppState::InGame),
            Mesh3d(wall_faces.clone()),
            MeshMaterial3d(wall_material.clone()),
            NotShadowCaster,
            Transform::from_translation(base),
        ));
        commands.spawn((
            DespawnOnExit(AppState::InGame),
            Mesh3d(shadow_block.clone()),
            MeshMaterial3d(shadow_material.clone()),
            render::shadow_layers(),
            Transform::from_translation(base + Vec3::Y * 0.5),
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
