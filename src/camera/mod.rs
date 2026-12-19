use std::ops::RangeInclusive;

use bevy::{
    input::mouse::{AccumulatedMouseScroll, MouseScrollPixelsPerLine},
    prelude::*,
};

use crate::{
    lighting::camera_look,
    state::{GameState, InteractionMode},
};

#[derive(Component)]
pub struct MainCamera;

/// The height the camera is zooming to. Always within [`ZOOM_HEIGHTS`].
#[derive(Component)]
struct ZoomTarget(f32);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, add_camera);
    app.add_systems(
        Update,
        (
            // While placing, the wheel rotates the building instead.
            scroll_zoom.run_if(not(in_state(InteractionMode::Placing))),
            zoom_camera,
            move_camera,
        )
            .chain()
            .run_if(in_state(GameState::Playing)),
    );
}

/// Height of the camera above its focus point before any zooming, in world units.
pub const CAMERA_HEIGHT: f32 = 30.0;
/// How far the camera can be zoomed in and out, as heights in world units.
const ZOOM_HEIGHTS: RangeInclusive<f32> = 12.0..=60.0;
/// One line of scrolling changes the height by this factor, so that a step looks
/// the same at any height.
const ZOOM_STEP: f32 = 1.15;
/// How quickly the camera catches up with the wheel. Higher is snappier.
const ZOOM_DECAY_RATE: f32 = 14.0;
/// Angle below the horizon, in degrees. Keep it below 90: looking straight
/// down makes `looking_at` with `Vec3::Y` as up degenerate.
const CAMERA_PITCH_DEG: f32 = 70.0;
/// Rotation around the vertical axis, in degrees.
const CAMERA_YAW_DEG: f32 = 5.0;
/// Camera movement speed over the ground plane, in world units per second at
/// [`CAMERA_HEIGHT`]. Scales with the height, so it looks the same at any zoom.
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
        ZoomTarget(CAMERA_HEIGHT),
        Camera3d::default(),
        camera_look(&mut images),
        Transform::from_translation(camera_offset()).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// Scrolling up zooms in, scrolling down zooms out.
fn scroll_zoom(
    scroll: Res<AccumulatedMouseScroll>,
    pixels_per_line: Res<MouseScrollPixelsPerLine>,
    mut target: Single<&mut ZoomTarget>,
) {
    // Touchpads scroll in pixels.
    let lines = scroll.to_lines(&pixels_per_line).delta.y;
    if lines != 0.0 {
        target.0 =
            (target.0 * ZOOM_STEP.powf(-lines)).clamp(*ZOOM_HEIGHTS.start(), *ZOOM_HEIGHTS.end());
    }
}

/// Moves the camera along its line of sight towards the target height, so what is
/// in the middle of the screen stays there.
fn zoom_camera(time: Res<Time>, camera: Single<(&mut Transform, &ZoomTarget)>) {
    let (mut transform, target) = camera.into_inner();
    let current = transform.translation.y;
    if current == target.0 {
        return;
    }

    let mut height = current;
    height.smooth_nudge(&target.0, ZOOM_DECAY_RATE, time.delta_secs());
    // The nudges only ever get smaller, so end them at some point.
    if (height - target.0).abs() < 0.01 {
        height = target.0;
    }

    let forward = transform.forward().as_vec3();
    transform.translation += forward * ((height - current) / forward.y);
    // Exact, or rounding could keep it from ever arriving.
    transform.translation.y = height;
}

/// Moves the camera over the ground plane, relative to its current view.
/// Its orientation and height stay as they are.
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

    let speed = CAMERA_SPEED * camera.translation.y / CAMERA_HEIGHT;
    camera.translation += direction * speed * time.delta_secs();
}
