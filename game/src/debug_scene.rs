//! Temporary test scene: a streamed, chunked world around a stand-in player.
//!
//! The "player" is a lantern that follows the camera focus and anchors chunk
//! loading. Move with the `move_*` actions, zoom with `zoom_in` /
//! `zoom_out`, toggle the wall under the player with `dig`, and toggle chunk
//! outlines with `debug_chunks`.

use bevy::prelude::*;
use rust2d::{
    chunk::{toggle_chunk_outlines, world_to_tile},
    prelude::*,
    render,
};

use crate::input::Action;

/// Spawns the debug scene in [`AppState::InGame`].
#[derive(Debug, Default)]
pub struct DebugScenePlugin;

impl Plugin for DebugScenePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InGame), spawn_scene)
            .add_systems(
                Update,
                toggle_chunk_outlines.run_if(action_just_pressed(Action::DebugChunks)),
            )
            .add_systems(
                Update,
                (
                    (move_camera, zoom_camera, follow_focus).chain(),
                    dig.run_if(action_just_pressed(Action::Dig)),
                )
                    .in_set(GameplaySystems),
            );
    }
}

/// Stand-in for the player: a lantern at the camera focus.
#[derive(Component)]
struct Lantern;

const CAMERA_SPEED: f32 = 6.0;
const ZOOM_SPEED: f32 = 2.0;
const LANTERN_HEIGHT: f32 = 1.5;

fn spawn_scene(mut commands: Commands, manifest: Manifest, mut camera: ResMut<CameraTarget>) {
    camera.snap_to(Vec3::ZERO);

    if let (Some(floor), Some(wall)) = (manifest.atlas("floor"), manifest.atlas("wall")) {
        commands.insert_resource(ChunkAtlases { floor, wall });
    } else {
        error!("the world needs the `floor` and `wall` atlases from the asset manifest");
    }

    commands.spawn((
        DespawnOnExit(AppState::InGame),
        Lantern,
        ChunkAnchor::default(),
        PointLight {
            color: Color::srgb(1.0, 0.9, 0.75),
            intensity: 120_000.0,
            range: 12.0,
            shadow_maps_enabled: true,
            ..default()
        },
        render::light_layers(),
        Transform::from_xyz(0.0, LANTERN_HEIGHT, 0.0),
    ));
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

fn follow_focus(camera: Res<CameraTarget>, mut lantern: Single<&mut Transform, With<Lantern>>) {
    lantern.translation = camera.focus + Vec3::Y * LANTERN_HEIGHT;
}

/// Toggles the wall on the tile under the player.
fn dig(camera: Res<CameraTarget>, mut world: ResMut<TileWorld>) {
    let tile = world_to_tile(camera.focus);
    let has_wall = world.tile(tile).and_then(|t| t.wall).is_some();
    world.set_wall(tile, if has_wall { None } else { Some(0) });
}
