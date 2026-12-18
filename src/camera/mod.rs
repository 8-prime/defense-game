use bevy::prelude::*;

use crate::{lighting::camera_look, state::GameState};

#[derive(Component)]
pub struct MainCamera;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, add_camera);
    app.add_systems(Update, move_camera.run_if(in_state(GameState::Playing)));
}

/// Height of the camera above its focus point, in world units.
const CAMERA_HEIGHT: f32 = 30.0;
/// Angle below the horizon, in degrees. Keep it below 90: looking straight
/// down makes `looking_at` with `Vec3::Y` as up degenerate.
const CAMERA_PITCH_DEG: f32 = 70.0;
/// Rotation around the vertical axis, in degrees.
const CAMERA_YAW_DEG: f32 = 5.0;
/// Camera movement speed over the ground plane, in world units per second.
const CAMERA_SPEED: f32 = 20.0;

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

pub fn add_camera(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        camera_look(&mut images),
        Transform::from_translation(camera_offset()).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// Moves the camera over the ground plane, relative to its current view.
/// Its orientation and height stay fixed.
pub fn move_camera(
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut camera: Single<&mut Transform, With<MainCamera>>,
) {
    let forward = camera.forward().as_vec3();
    let right = camera.right().as_vec3();
    let forward = Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
    let right = Vec3::new(right.x, 0.0, right.z).normalize_or_zero();

    let mut direction = Vec3::ZERO;
    if keyboard.pressed(KeyCode::KeyW) {
        direction += forward;
    }
    if keyboard.pressed(KeyCode::KeyS) {
        direction -= forward;
    }
    if keyboard.pressed(KeyCode::KeyD) {
        direction += right;
    }
    if keyboard.pressed(KeyCode::KeyA) {
        direction -= right;
    }

    let direction = direction.normalize_or_zero();
    if direction == Vec3::ZERO {
        return;
    }

    camera.translation += direction * CAMERA_SPEED * time.delta_secs();
}
