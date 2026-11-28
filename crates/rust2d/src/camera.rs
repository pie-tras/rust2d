//! The main game camera.
//!
//! The camera is orthographic and tilted down toward the ground by
//! [`CameraConfig::pitch`]. World axes:
//!
//! - `X`: east (screen right)
//! - `Y`: up (walls extrude along `+Y`)
//! - `Z`: south (toward the bottom of the screen)
//!
//! The tile grid lies on the `XZ` plane. Because the camera looks from `+Z`
//! only the top (`+Y`) and front (`+Z`) faces of walls are ever visible.

use bevy::{camera::ScalingMode, prelude::*};

/// Camera settings.
#[derive(Debug, Clone)]
pub struct CameraConfig {
    /// How many world units fit vertically on screen.
    pub view_height: f32,
    /// Angle between the view direction and the ground, in radians.
    /// `FRAC_PI_2` looks straight down; smaller values show more of the
    /// front faces of walls.
    pub pitch: f32,
    /// Distance from the focus point. Only affects depth range, not size,
    /// since the projection is orthographic.
    pub distance: f32,
    /// Background color.
    pub clear_color: Color,
}

impl Default for CameraConfig {
    fn default() -> Self {
        Self {
            view_height: 16.0,
            pitch: std::f32::consts::FRAC_PI_4,
            distance: 100.0,
            clear_color: Color::srgb(0.05, 0.05, 0.08),
        }
    }
}

impl CameraConfig {
    /// Offset from the focus point to the camera.
    #[must_use]
    pub fn offset(&self) -> Vec3 {
        Vec3::new(0.0, self.pitch.sin(), self.pitch.cos()) * self.distance
    }
}

/// Marks the main game camera.
#[derive(Component, Debug, Default)]
pub struct MainCamera;

/// The world point the camera centers on. Games update this, e.g. to follow
/// the player or the midpoint of all local players.
#[derive(Resource, Debug, Default, Clone, Copy, Deref, DerefMut)]
pub struct CameraFocus(pub Vec3);

/// Spawns and positions the [`MainCamera`].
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

/// The active camera config, kept as a resource so it can be tweaked at runtime.
#[derive(Resource, Debug, Clone, Deref, DerefMut)]
pub struct ActiveCameraConfig(pub CameraConfig);

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(self.config.clear_color))
            .insert_resource(ActiveCameraConfig(self.config.clone()))
            .init_resource::<CameraFocus>()
            .add_systems(Startup, spawn_camera)
            .add_systems(PostUpdate, follow_focus.before(TransformSystems::Propagate));
    }
}

fn spawn_camera(mut commands: Commands, config: Res<ActiveCameraConfig>) {
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Projection::from(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: config.view_height,
            },
            ..OrthographicProjection::default_3d()
        }),
        // Multisampling blurs pixel-art edges.
        Msaa::Off,
        Transform::from_translation(config.offset()).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn follow_focus(
    focus: Res<CameraFocus>,
    config: Res<ActiveCameraConfig>,
    mut camera: Single<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    if !focus.is_changed() && !config.is_changed() {
        return;
    }
    let (transform, projection) = &mut *camera;
    **transform =
        Transform::from_translation(**focus + config.offset()).looking_at(**focus, Vec3::Y);
    if let Projection::Orthographic(ortho) = &mut **projection {
        ortho.scaling_mode = ScalingMode::FixedVertical {
            viewport_height: config.view_height,
        };
        ortho.far = config.distance * 2.0;
    }
}
