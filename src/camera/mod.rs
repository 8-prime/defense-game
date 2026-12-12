use bevy::prelude::*;

use crate::{
    player::{Player, move_player},
    state::GameState,
};

#[derive(Component)]
pub struct MainCamera;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, add_camera);
    app.add_systems(
        Update,
        follow_player
            .after(move_player)
            .run_if(in_state(GameState::Playing)),
    );
}

/// Height of the camera above its focus point, in world units.
const CAMERA_HEIGHT: f32 = 30.0;
/// Angle below the horizon, in degrees. Keep it below 90: looking straight
/// down makes `looking_at` with `Vec3::Y` as up degenerate.
const CAMERA_PITCH_DEG: f32 = 70.0;
/// Rotation around the vertical axis, in degrees.
const CAMERA_YAW_DEG: f32 = 5.0;

/// Offset from the focus point to the camera, built from the camera constants.
pub fn camera_offset() -> Vec3 {
    position_from_height(
        CAMERA_HEIGHT,
        CAMERA_PITCH_DEG.to_radians(),
        CAMERA_YAW_DEG.to_radians(),
    )
}

/// Camera position relative to its focus point for a given height,
/// pitch (angle below the horizon) and yaw. Both angles are in radians.
pub fn position_from_height(height: f32, pitch: f32, yaw: f32) -> Vec3 {
    let distance = height / pitch.tan();
    let x = distance * yaw.sin();
    let z = distance * yaw.cos();

    Vec3::new(x, height, z)
}

pub fn add_camera(mut commands: Commands) {
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Transform::from_translation(camera_offset()).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

pub fn follow_player(
    time: Res<Time>,
    player: Query<&GlobalTransform, With<Player>>,
    mut camera: Query<&mut Transform, (With<Camera3d>, Without<Player>)>,
) {
    let Ok(player) = player.single() else {
        return;
    };

    let Ok(mut camera) = camera.single_mut() else {
        return;
    };

    let target_position = player.translation() + camera_offset();

    // Higher = faster following
    let smoothing = 5.0;

    let t = 1.0 - (-smoothing * time.delta_secs()).exp();

    camera.translation = camera.translation.lerp(target_position, t);
}
