//! The main game camera.
//!
//! The camera is orthographic and tilted down toward the ground by
//! [`CameraConfig::pitch`]. Its rotation never changes: it only translates to
//! follow [`CameraTarget::focus`] and scales to [`CameraTarget::zoom`], both
//! smoothed with exponential decay so motion is framerate independent.
//!
//! World axes:
//!
//! - `X`: east (screen right)
//! - `Y`: up (walls extrude along `+Y`)
//! - `Z`: south (toward the bottom of the screen)
//!
//! The tile grid lies on the `XZ` plane. Because the camera looks from `+Z`
//! only the top (`+Y`) and front (`+Z`) faces of walls are ever visible.

use bevy::{camera::ScalingMode, prelude::*};

/// Camera settings. Also a resource, so it can be tweaked at runtime.
#[derive(Resource, Debug, Clone)]
pub struct CameraConfig {
    /// World units visible vertically at zoom `1.0`.
    pub view_height: f32,
    /// Angle between the view direction and the ground, in radians.
    /// `FRAC_PI_2` looks straight down; smaller values show more of the
    /// front faces of walls.
    pub pitch: f32,
    /// Distance from the focus point. Only affects depth range, not size,
    /// since the projection is orthographic.
    pub distance: f32,
    /// How quickly the camera catches up to its focus. Higher is snappier;
    /// roughly the inverse of the time to cover ~63% of the distance.
    pub follow_decay: f32,
    /// How quickly the zoom catches up to its target.
    pub zoom_decay: f32,
    /// Allowed zoom range. `2.0` shows half as much of the world as `1.0`.
    pub zoom_range: (f32, f32),
}

impl Default for CameraConfig {
    fn default() -> Self {
        Self {
            view_height: 16.0,
            pitch: std::f32::consts::FRAC_PI_4,
            distance: 100.0,
            follow_decay: 8.0,
            zoom_decay: 10.0,
            zoom_range: (0.5, 4.0),
        }
    }
}

impl CameraConfig {
    /// Offset from the focus point to the camera.
    #[must_use]
    pub fn offset(&self) -> Vec3 {
        Vec3::new(0.0, self.pitch.sin(), self.pitch.cos()) * self.distance
    }

    /// The camera's fixed rotation.
    #[must_use]
    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_x(-self.pitch)
    }
}

/// Marks the main game camera.
#[derive(Component, Debug, Default)]
pub struct MainCamera;

/// Where the camera should be. Games update this, e.g. to follow the player
/// or the midpoint of all local players. The camera eases toward it.
#[derive(Resource, Debug, Clone, Copy)]
pub struct CameraTarget {
    /// The world point to center on.
    pub focus: Vec3,
    /// Magnification, clamped to [`CameraConfig::zoom_range`].
    pub zoom: f32,
    snap: bool,
}

impl Default for CameraTarget {
    fn default() -> Self {
        Self {
            focus: Vec3::ZERO,
            zoom: 1.0,
            snap: true,
        }
    }
}

impl CameraTarget {
    /// Multiplies the target zoom by `factor`.
    pub fn zoom_by(&mut self, factor: f32) {
        self.zoom *= factor;
    }

    /// Jumps straight to `focus` without easing, e.g. when a level starts.
    pub fn snap_to(&mut self, focus: Vec3) {
        self.focus = focus;
        self.snap = true;
    }
}

/// The camera's current, smoothed position and zoom.
#[derive(Component, Debug, Clone, Copy)]
struct CameraRig {
    focus: Vec3,
    zoom: f32,
}

/// Spawns the [`MainCamera`] and moves it toward the [`CameraTarget`].
#[derive(Debug)]
pub struct CameraPlugin {
    config: CameraConfig,
}

impl CameraPlugin {
    /// Creates the plugin.
    #[must_use]
    pub const fn new(config: CameraConfig) -> Self {
        Self { config }
    }
}

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.config.clone())
            .init_resource::<CameraTarget>()
            .add_systems(Startup, spawn_camera)
            .add_systems(
                PostUpdate,
                follow_target.before(TransformSystems::Propagate),
            );
    }
}

fn spawn_camera(mut commands: Commands, config: Res<CameraConfig>) {
    commands.spawn((
        MainCamera,
        CameraRig {
            focus: Vec3::ZERO,
            zoom: 1.0,
        },
        Camera3d::default(),
        Projection::from(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: config.view_height,
            },
            far: config.distance * 2.0,
            ..OrthographicProjection::default_3d()
        }),
        // Multisampling blurs pixel-art edges.
        Msaa::Off,
        Transform::from_translation(config.offset()).with_rotation(config.rotation()),
    ));
}

fn follow_target(
    time: Res<Time>,
    config: Res<CameraConfig>,
    mut target: ResMut<CameraTarget>,
    camera: Single<(&mut CameraRig, &mut Transform, &mut Projection), With<MainCamera>>,
) {
    let (mut rig, mut transform, mut projection) = camera.into_inner();
    let (min_zoom, max_zoom) = config.zoom_range;
    if !(min_zoom..=max_zoom).contains(&target.zoom) {
        target.zoom = target.zoom.clamp(min_zoom, max_zoom);
    }

    if target.snap {
        target.snap = false;
        rig.focus = target.focus;
        rig.zoom = target.zoom;
    } else {
        let dt = time.delta_secs();
        rig.focus
            .smooth_nudge(&target.focus, config.follow_decay, dt);
        rig.zoom.smooth_nudge(&target.zoom, config.zoom_decay, dt);
    }

    transform.translation = rig.focus + config.offset();
    transform.rotation = config.rotation();
    if let Projection::Orthographic(ortho) = &mut *projection {
        ortho.scaling_mode = ScalingMode::FixedVertical {
            viewport_height: config.view_height / rig.zoom,
        };
        ortho.far = config.distance * 2.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_looks_at_focus() {
        let config = CameraConfig::default();
        let forward = config.rotation() * Vec3::NEG_Z;
        assert!(
            forward.angle_between(-config.offset()) < 1e-5,
            "camera must face the focus point"
        );
    }
}
