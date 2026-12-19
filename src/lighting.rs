//! The look of the world's light: a dark place, lit by the machine working in it.
//!
//! While the player builds, work lights keep everything readable. When a phase
//! starts they fade to faint moonlight, and what remains is the glow of the miner,
//! the muzzles and the tracers. All brightness values are tuned for the camera's
//! default exposure.

use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    light::{CascadeShadowConfig, CascadeShadowConfigBuilder},
    post_process::bloom::Bloom,
    prelude::*,
};

use crate::{
    camera::{CAMERA_HEIGHT, MainCamera, move_camera},
    state::{GameState, PhaseState},
};

/// Seconds the work lights take to fade all the way in or out.
const FADE_SECS: f32 = 2.5;

/// Light that comes from nowhere in particular: the sun (or moon) and the sky.
struct Mood {
    sun_lux: f32,
    sun_color: Color,
    sky: f32,
}

/// Between phases, with the work lights on.
const WORK_LIGHTS: Mood = Mood {
    sun_lux: 11_000.0,
    sun_color: Color::srgb(1.0, 0.95, 0.88),
    sky: 550.0,
};

/// During a phase: just enough to make out shapes.
const NIGHT: Mood = Mood {
    sun_lux: 55.0,
    sun_color: Color::srgb(0.55, 0.7, 1.0),
    sky: 14.0,
};

const MINER_LIGHT_COLOR: Color = Color::srgb(1.0, 0.66, 0.34);
/// High above the miner: the further away the light, the gentler it falls off over the ground.
const MINER_LIGHT_HEIGHT: f32 = 11.0;
/// From straight down to the edge of the cone. Wide enough that the light has run
/// out of range before it reaches the edge.
const MINER_LIGHT_ANGLE_DEG: f32 = 72.0;

/// How far from the camera the sun still casts shadows, as a multiple of the camera's
/// height; covers the visible ground. The one shadow map is stretched over that
/// distance, so reaching further than needed would blur the shadows.
const SHADOW_DISTANCE_PER_HEIGHT: f32 = 55.0 / 30.0;

/// The light of the sun or moon.
#[derive(Component)]
struct Sun;

/// How far the work lights are on: 0 is night, 1 is fully lit.
#[derive(Resource)]
struct WorkLightLevel(f32);

pub fn plugin(app: &mut App) {
    app.insert_resource(WorkLightLevel(1.0));
    // The unlit space around the map.
    app.insert_resource(ClearColor(Color::srgb(0.008, 0.01, 0.014)));
    // The sky's environment map takes over from the flat default ambient light.
    app.insert_resource(GlobalAmbientLight::NONE);
    app.add_systems(OnEnter(GameState::Playing), spawn_sun);
    app.add_systems(
        Update,
        (
            (fade_work_lights, apply_mood).chain(),
            fit_shadows_to_zoom.after(move_camera),
        )
            .run_if(in_state(GameState::Playing)),
    );
}

/// What the main camera needs to show the scene as intended.
pub fn camera_look(images: &mut Assets<Image>) -> impl Bundle {
    (
        // Lets emissive materials glow. Also switches the camera to HDR.
        Bloom {
            intensity: 0.2,
            ..Bloom::NATURAL
        },
        // Very bright colours burn out towards white instead of clipping.
        Tonemapping::TonyMcMapface,
        // Gives metals something to reflect.
        EnvironmentMapLight::hemispherical_gradient(
            images,
            Color::srgb(0.62, 0.72, 0.9),
            Color::srgb(0.4, 0.42, 0.48),
            Color::srgb(0.16, 0.14, 0.12),
        ),
    )
}

/// The glow over the miner, to be spawned as its child.
///
/// A very wide spot light looking down rather than a point light: with shadows, a
/// point light renders the scene in six directions, a spot light only in one.
pub fn miner_light() -> impl Bundle {
    (
        SpotLight {
            color: MINER_LIGHT_COLOR,
            intensity: 1_700_000.0,
            range: 20.0,
            inner_angle: 0.0,
            outer_angle: MINER_LIGHT_ANGLE_DEG.to_radians(),
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(0.0, MINER_LIGHT_HEIGHT, 0.0).looking_to(Vec3::NEG_Y, Vec3::X),
    )
}

fn spawn_sun(mut commands: Commands, mut level: ResMut<WorkLightLevel>) {
    level.0 = 1.0;
    commands.spawn((
        Sun,
        DirectionalLight {
            illuminance: WORK_LIGHTS.sun_lux,
            color: WORK_LIGHTS.sun_color,
            shadow_maps_enabled: true,
            ..default()
        },
        shadow_cascade(CAMERA_HEIGHT),
        Transform::from_xyz(50.0, 100.0, 50.0).looking_at(Vec3::ZERO, Vec3::Y),
        DespawnOnExit(GameState::Playing),
    ));
}

/// Seen from above, everything is about equally far away, so one shadow map sharp
/// enough for that distance does the job of the default four.
fn shadow_cascade(camera_height: f32) -> CascadeShadowConfig {
    CascadeShadowConfigBuilder {
        num_cascades: 1,
        maximum_distance: camera_height * SHADOW_DISTANCE_PER_HEIGHT,
        ..default()
    }
    .build()
}

fn fit_shadows_to_zoom(
    camera: Single<&Transform, With<MainCamera>>,
    mut shadows: Single<&mut CascadeShadowConfig, With<Sun>>,
    mut fitted_height: Local<f32>,
) {
    let height = camera.translation.y;
    if *fitted_height != height || shadows.is_added() {
        *fitted_height = height;
        **shadows = shadow_cascade(height);
    }
}

fn fade_work_lights(
    time: Res<Time>,
    phase: Res<State<PhaseState>>,
    mut level: ResMut<WorkLightLevel>,
) {
    let target = match phase.get() {
        PhaseState::Preparing => 1.0,
        PhaseState::Active => 0.0,
    };
    if level.0 != target {
        level.0 = level.0.move_towards(target, time.delta_secs() / FADE_SECS);
    }
}

fn apply_mood(
    level: Res<WorkLightLevel>,
    mut sun: Single<&mut DirectionalLight, With<Sun>>,
    mut sky: Single<&mut EnvironmentMapLight, With<MainCamera>>,
) {
    if !level.is_changed() {
        return;
    }
    let t = level.0;
    sun.illuminance = NIGHT.sun_lux.lerp(WORK_LIGHTS.sun_lux, t);
    sun.color = NIGHT.sun_color.mix(&WORK_LIGHTS.sun_color, t);
    sky.intensity = NIGHT.sky.lerp(WORK_LIGHTS.sky, t);
}
