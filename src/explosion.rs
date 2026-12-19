//! What a shell's impact looks like: a fireball and its light.
//!
//! Each `explosion_*.png` holds one explosion as a grid of frames, rendered from the
//! angle of the game's camera (see `modelling/explosion.py`). They play on a quad that
//! always faces the camera.

use bevy::{
    asset::RenderAssetUsages,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{
    camera::{MainCamera, move_camera},
    random::VisualRng,
    shell::{BLAST_RADIUS, ShellImpact},
    state::GameState,
};

/// The same explosion seen from different sides.
const SHEETS: [&str; 3] = ["explosion_1.png", "explosion_2.png", "explosion_3.png"];
/// Frames per row and per column of a sheet.
const GRID: u32 = 6;
const FRAMES: u32 = GRID * GRID;
/// How long the frames play.
const SECS: f32 = 0.8;
/// The last frames still burn, so over this time at the end they fade out.
const FADE_SECS: f32 = 0.25;

/// How far the fireball reaches, as a fraction of a frame's side.
const FIREBALL_RADIUS: f32 = 0.27;
/// Side length of the quad, so that the fireball fills the blast.
const SIZE: f32 = BLAST_RADIUS / FIREBALL_RADIUS;
/// Where the shell hit the ground in a frame, as a fraction of its height from the bottom.
const GROUND_AT: f32 = 0.3;
/// The quad is moved this far towards the camera, or the ground and the buildings
/// around would cut into it. It shrinks to match, so on screen it stays where it was.
const LIFT: f32 = 4.0;

/// Above the impact, so the ground is brightest right under the fireball.
const LIGHT_HEIGHT: f32 = 3.0;
const LIGHT_COLOR: Color = Color::srgb(1.0, 0.62, 0.3);
const LIGHT_RANGE: f32 = 18.0;
/// In lumens: the flash of the detonation, and the glow of the fireball after it.
const FLASH_LIGHT: f32 = 6_000_000.0;
const FIRE_LIGHT: f32 = 1_500_000.0;
/// Seconds until about a third of each is left.
const FLASH_FADE_SECS: f32 = 0.07;
const FIRE_FADE_SECS: f32 = 0.25;

/// Multiplies a frame. Far above 1 at first, so the fire burns out to white and blooms.
/// Back at 1 towards the end, when there is smoke between the flames, which must not glow.
fn brightness(age: f32) -> f32 {
    let flash = 30.0 * (-age / FLASH_FADE_SECS).exp();
    let fire = 6.0 * (1.0 - age / 0.75).max(0.0);
    1.0 + flash + fire
}

/// 1 until the explosion starts to fade, 0 at its end.
fn opacity(age: f32) -> f32 {
    ((SECS - age) / FADE_SECS).clamp(0.0, 1.0)
}

fn light(age: f32) -> f32 {
    FLASH_LIGHT * (-age / FLASH_FADE_SECS).exp() + FIRE_LIGHT * (-age / FIRE_FADE_SECS).exp()
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, load_explosion_assets);
    app.add_systems(
        Update,
        (play_explosions, spawn_explosions)
            .chain()
            .after(move_camera)
            .run_if(in_state(GameState::Playing)),
    );
}

#[derive(Resource)]
struct ExplosionAssets {
    /// One quad per frame, each showing its own cell of a sheet, as bright as it should be then.
    /// Showing a frame means picking a mesh, so explosions can share their materials.
    frames: Vec<Handle<Mesh>>,
    /// One per sheet.
    materials: Vec<Handle<StandardMaterial>>,
}

/// Sits on the entity of the light. The quad with the frames is its child.
#[derive(Component)]
struct Explosion {
    at: Vec3,
    age: f32,
    mirrored: bool,
}

#[derive(Component)]
struct ExplosionQuad;

impl Explosion {
    fn light_position(&self) -> Vec3 {
        self.at + Vec3::Y * LIGHT_HEIGHT
    }

    /// Relative to the light.
    fn quad_transform(&self, camera: &Transform) -> Transform {
        let to_camera = camera.translation - self.at;
        let closer = LIFT / to_camera.length();
        let size = SIZE * (1.0 - closer);
        let width = if self.mirrored { -size } else { size };
        Transform {
            translation: self.at + to_camera * closer - self.light_position(),
            rotation: camera.rotation,
            scale: Vec3::new(width, size, size),
        }
    }
}

fn load_explosion_assets(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(ExplosionAssets {
        frames: (0..FRAMES)
            .map(|index| meshes.add(frame_quad(index)))
            .collect(),
        materials: SHEETS
            .iter()
            .map(|&sheet| {
                materials.add(StandardMaterial {
                    base_color_texture: Some(asset_server.load(sheet)),
                    unlit: true,
                    alpha_mode: AlphaMode::Premultiplied,
                    // Mirrored explosions are seen from behind.
                    cull_mode: None,
                    ..default()
                })
            })
            .collect(),
    });
}

/// A quad of side length 1 facing +Z, with the origin where the shell hit the ground.
fn frame_quad(index: u32) -> Mesh {
    let cell = 1.0 / GRID as f32;
    let left = (index % GRID) as f32 * cell;
    let top = (index / GRID) as f32 * cell;
    let (right, bottom) = (left + cell, top + cell);
    let (low, high) = (-GROUND_AT, 1.0 - GROUND_AT);
    let age = index as f32 / FRAMES as f32 * SECS;
    let opacity = opacity(age);
    // Premultiplied, like the texture.
    let glow = brightness(age) * opacity;

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![
            [-0.5, high, 0.0],
            [-0.5, low, 0.0],
            [0.5, low, 0.0],
            [0.5, high, 0.0],
        ],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4])
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[left, top], [left, bottom], [right, bottom], [right, top]],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[glow, glow, glow, opacity]; 4])
    .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]))
}

fn spawn_explosions(
    mut commands: Commands,
    mut impacts: MessageReader<ShellImpact>,
    assets: Res<ExplosionAssets>,
    camera: Single<&Transform, With<MainCamera>>,
    mut rng: Local<VisualRng>,
) {
    for impact in impacts.read() {
        let random = rng.next_u32();
        let sheet = (random >> 8) as usize % SHEETS.len();
        let explosion = Explosion {
            at: impact.at,
            age: 0.0,
            mirrored: random >> 31 == 0,
        };
        let quad = (
            ExplosionQuad,
            explosion.quad_transform(&camera),
            Mesh3d(assets.frames[0].clone()),
            MeshMaterial3d(assets.materials[sheet].clone()),
            NotShadowCaster,
            NotShadowReceiver,
        );
        commands
            .spawn((
                Transform::from_translation(explosion.light_position()),
                Visibility::default(),
                explosion,
                PointLight {
                    color: LIGHT_COLOR,
                    intensity: light(0.0),
                    range: LIGHT_RANGE,
                    ..default()
                },
                DespawnOnExit(GameState::Playing),
            ))
            .with_child(quad);
    }
}

fn play_explosions(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<ExplosionAssets>,
    camera: Single<&Transform, (With<MainCamera>, Without<ExplosionQuad>)>,
    mut explosions: Query<(Entity, &mut Explosion, &mut PointLight, &Children)>,
    mut quads: Query<(&mut Transform, &mut Mesh3d), With<ExplosionQuad>>,
) {
    for (entity, mut explosion, mut point_light, children) in &mut explosions {
        explosion.age += time.delta_secs();
        let frame = (explosion.age / SECS * FRAMES as f32) as usize;
        let Some(frame) = assets.frames.get(frame) else {
            commands.entity(entity).despawn();
            continue;
        };
        point_light.intensity = light(explosion.age);

        let mut quads = quads.iter_many_mut(children);
        while let Some(Ok((mut transform, mut mesh))) = quads.fetch_next() {
            *transform = explosion.quad_transform(&camera);
            if mesh.0 != *frame {
                mesh.0 = frame.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fire_is_blown_out_and_gone_at_the_end() {
        assert!(brightness(0.0) > 30.0);
        assert!(brightness(0.3) > 4.0);
        assert!(brightness(SECS) < 1.01);
        assert_eq!(opacity(0.3), 1.0);
        assert_eq!(opacity(SECS), 0.0);
    }

    #[test]
    fn lifting_an_explosion_does_not_move_it_on_screen() {
        let camera = Transform::from_xyz(3.0, 30.0, 11.0).looking_at(Vec3::ZERO, Vec3::Y);
        let explosion = Explosion {
            at: Vec3::new(14.0, 0.0, -6.0),
            age: 0.0,
            mirrored: false,
        };
        let on_screen = |point: Vec3| {
            let seen = camera.to_matrix().inverse().transform_point3(point);
            seen.xy() / -seen.z
        };
        let mut lifted = explosion.quad_transform(&camera);
        lifted.translation += explosion.light_position();
        let flat = Transform {
            translation: explosion.at,
            scale: Vec3::splat(SIZE),
            ..lifted
        };
        for corner in [Vec3::ZERO, Vec3::new(0.5, 0.7, 0.0)] {
            let (a, b) = (
                on_screen(lifted.transform_point(corner)),
                on_screen(flat.transform_point(corner)),
            );
            assert!(a.distance(b) < 1e-4, "{a} instead of {b}");
        }
        assert!(lifted.transform_point(Vec3::Y * -GROUND_AT).y > 0.0);
    }
}
