//! The fire at a turret's muzzle while it shoots.
//!
//! `muzzle_flash.png` holds a grid of different flashes, rendered from above in
//! `modelling/muzzle_flash.blend`. They are separate flashes rather than frames of
//! an animation, so every shot simply shows a random one for a moment.

use bevy::{
    asset::RenderAssetUsages,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

/// Flashes per row and per column of the texture.
const GRID: u32 = 5;
const COUNT: u32 = GRID * GRID;
/// Length of one cell of the texture along the barrel, in world units. Includes the
/// empty space around the fire, which itself fills about half of it.
const LENGTH: f32 = 2.6;
/// Cells are twice as long as they are wide.
const WIDTH: f32 = LENGTH / 2.0;
/// How far into the cell the muzzle sits, as a fraction of its length.
const MUZZLE_AT: f32 = 0.4 / 4.2;
/// How long a flash stays visible.
const FLASH_SECS: f32 = 0.04;
/// Multiplies the texture. Above 1 so the fire blooms.
const BRIGHTNESS: f32 = 3.0;

#[derive(Resource)]
pub struct MuzzleFlashAssets {
    /// One quad per flash, each showing its own cell of the texture. Picking a flash
    /// means picking a mesh, so all turrets can share a single material.
    quads: Vec<Handle<Mesh>>,
    material: Handle<StandardMaterial>,
}

/// The one flash of a turret, shown again for every shot.
#[derive(Component)]
pub struct MuzzleFlash {
    fired: bool,
    secs_left: f32,
    /// Changes with every flash, see [`MuzzleFlash::next_random`].
    seed: u32,
}

impl MuzzleFlash {
    pub fn fire(&mut self) {
        self.fired = true;
    }

    /// Random enough for looks (xorshift). The seed must not be 0.
    fn next_random(&mut self) -> u32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed
    }
}

pub fn load_muzzle_flash(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(MuzzleFlashAssets {
        quads: (0..COUNT).map(|index| meshes.add(quad(index))).collect(),
        material: materials.add(StandardMaterial {
            base_color: LinearRgba::rgb(BRIGHTNESS, BRIGHTNESS, BRIGHTNESS).into(),
            base_color_texture: Some(asset_server.load("muzzle_flash.png")),
            unlit: true,
            // Added on top of whatever is behind it, so the black background is invisible.
            alpha_mode: AlphaMode::Add,
            // Mirrored flashes are seen from behind.
            cull_mode: None,
            ..default()
        }),
    });
}

/// A quad lying flat, facing up, that points its flash along -Z from the origin.
fn quad(index: u32) -> Mesh {
    let cell = 1.0 / GRID as f32;
    let left = (index % GRID) as f32 * cell;
    let top = (index / GRID) as f32 * cell;
    let (right, bottom) = (left + cell, top + cell);

    let back = LENGTH * MUZZLE_AT;
    let front = back - LENGTH;
    let side = WIDTH / 2.0;

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![
            [-side, 0.0, back],
            [side, 0.0, back],
            [side, 0.0, front],
            [-side, 0.0, front],
        ],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 4])
    // In the texture the flashes point right.
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![[left, top], [left, bottom], [right, bottom], [right, top]],
    )
    .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]))
}

/// The flash for a muzzle, to be spawned as its child. Give every turret another
/// `seed`, or they all show the same flashes.
pub fn muzzle_flash(assets: &MuzzleFlashAssets, seed: u32) -> impl Bundle {
    (
        MuzzleFlash {
            fired: false,
            secs_left: 0.0,
            seed: seed.max(1),
        },
        Mesh3d(assets.quads[0].clone()),
        MeshMaterial3d(assets.material.clone()),
        NotShadowCaster,
        NotShadowReceiver,
        Visibility::Hidden,
    )
}

pub fn update_muzzle_flashes(
    time: Res<Time>,
    assets: Res<MuzzleFlashAssets>,
    mut flashes: Query<(
        &mut MuzzleFlash,
        &mut Mesh3d,
        &mut Transform,
        &mut Visibility,
    )>,
) {
    for (mut flash, mut mesh, mut transform, mut visibility) in &mut flashes {
        if flash.fired {
            flash.fired = false;
            flash.secs_left = FLASH_SECS;

            let random = flash.next_random();
            mesh.0 = assets.quads[(random % COUNT) as usize].clone();
            // Other bits of the same number: a size from 0.8 to 1.2, and mirrored or not.
            let size = 0.8 + 0.4 * ((random >> 8) & 0xff) as f32 / 255.0;
            let side = if random >> 31 == 0 { size } else { -size };
            transform.scale = Vec3::new(side, size, size);
            visibility.set_if_neq(Visibility::Inherited);
        } else if flash.secs_left > 0.0 {
            flash.secs_left -= time.delta_secs();
        } else {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_flash_gets_picked() {
        let mut flash = MuzzleFlash {
            fired: false,
            secs_left: 0.0,
            seed: 1,
        };
        let mut seen = [false; COUNT as usize];
        for _ in 0..1000 {
            seen[(flash.next_random() % COUNT) as usize] = true;
        }
        assert!(seen.iter().all(|&seen| seen));
    }
}
