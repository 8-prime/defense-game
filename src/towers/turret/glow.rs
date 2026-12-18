//! Lights up a turret's surroundings while it shoots.

use bevy::prelude::*;

const COLOR: Color = Color::srgb(1.0, 0.6, 0.25);
/// Brightness a turret approaches under constant fire, in lumens.
const MAX_INTENSITY: f32 = 420_000.0;
const RANGE: f32 = 9.0;
/// Slightly in front of and above the muzzle, so the barrel itself catches light.
const OFFSET: Vec3 = Vec3::new(0.0, 0.35, -0.3);
/// How much a single shot adds to the glow.
const GLOW_PER_SHOT: f32 = 0.5;
/// Seconds until about a third of the glow is left.
const FADE_SECS: f32 = 0.22;
/// Below this the light is switched off.
const MIN_GLOW: f32 = 0.01;

/// The one light at a turret's muzzle.
///
/// Every shot adds glow and time takes it away again. Slow fire shows as single
/// flashes; fast fire adds up to a steady light rather than a strobe.
#[derive(Component, Default)]
pub struct MuzzleLight {
    glow: f32,
}

impl MuzzleLight {
    pub fn add_shots(&mut self, shots: u32) {
        self.glow += GLOW_PER_SHOT * shots as f32;
    }

    fn fade(&mut self, secs: f32) {
        self.glow *= (-secs / FADE_SECS).exp();
    }

    /// 0 to 1. Levels off, so more shots never make it blinding.
    fn brightness(&self) -> f32 {
        1.0 - (-self.glow).exp()
    }
}

pub fn muzzle_light() -> impl Bundle {
    (
        MuzzleLight::default(),
        PointLight {
            color: COLOR,
            intensity: 0.0,
            range: RANGE,
            ..default()
        },
        Transform::from_translation(OFFSET),
        Visibility::Hidden,
    )
}

pub fn update_muzzle_lights(
    time: Res<Time>,
    mut lights: Query<(&mut MuzzleLight, &mut PointLight, &mut Visibility)>,
) {
    for (mut muzzle, mut light, mut visibility) in &mut lights {
        if muzzle.glow < MIN_GLOW {
            // Hidden lights cost nothing to render.
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }
        visibility.set_if_neq(Visibility::Inherited);
        light.intensity = MAX_INTENSITY * muzzle.brightness();
        muzzle.fade(time.delta_secs());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lowest and highest brightness over the second second of steady fire.
    fn brightness_range(shots_per_sec: u32) -> (f32, f32) {
        const TICKS: u32 = 64;
        let mut light = MuzzleLight::default();
        let (mut min, mut max) = (f32::MAX, 0.0_f32);
        for tick in 0..2 * TICKS {
            if tick % (TICKS / shots_per_sec) == 0 {
                light.add_shots(1);
            }
            if tick >= TICKS {
                min = min.min(light.brightness());
                max = max.max(light.brightness());
            }
            light.fade(1.0 / TICKS as f32);
        }
        (min, max)
    }

    #[test]
    fn fast_fire_is_steady_and_slow_fire_flashes() {
        let (min, max) = brightness_range(32);
        assert!(min > 0.9 && max < 1.0, "fast fire: {min}..{max}");

        let (min, max) = brightness_range(1);
        assert!(min < 0.02 && max > 0.3, "slow fire: {min}..{max}");
    }
}
