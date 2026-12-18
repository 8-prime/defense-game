use bevy::{light::NotShadowCaster, prelude::*};
use std::{collections::HashMap, f32::consts::FRAC_PI_2};

use crate::{
    grid::{
        footprint::Footprint,
        hex::{HEX_SIZE, Hex},
        hex_layout::HexLayout,
    },
    state::GameState,
};

pub mod footprint;
pub mod hex;
pub mod hex_dir;
pub mod hex_layout;
mod route;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terrain {
    Buildable,
    Corridor,
}

#[derive(Resource, Default)]
pub struct Grid {
    pub radius: i32,
    pub terrain: HashMap<Hex, Terrain>,
    pub occupant: HashMap<Hex, Entity>,
}

impl Grid {
    pub fn in_bounds(&self, hex: Hex) -> bool {
        hex.distance(Hex::ZERO) <= self.radius
    }

    pub fn is_free(&self, hex: Hex) -> bool {
        self.in_bounds(hex)
            && self.terrain.get(&hex) == Some(&Terrain::Buildable)
            && !self.occupant.contains_key(&hex)
    }

    /// Whether every hex of `footprint` is free to build on.
    pub fn fits(&self, footprint: &Footprint) -> bool {
        footprint.0.iter().all(|&hex| self.is_free(hex))
    }
}

pub fn plugin(app: &mut App) {
    const RADIUS: i32 = 30;
    let mut grid = Grid {
        radius: RADIUS,
        ..default()
    };
    //Placeholder. Later on this info comes from a level
    for hex in Hex::ZERO.range(RADIUS) {
        grid.terrain.insert(hex, Terrain::Buildable);
    }
    footprint::plugin(app);
    app.insert_resource(HexLayout { size: HEX_SIZE })
        .insert_resource(grid)
        .add_systems(OnEnter(GameState::Playing), spawn_ground_tiles);
}

#[derive(Component)]
pub struct GroundTile;

fn spawn_ground_tiles(
    mut commands: Commands,
    layout: Res<HexLayout>,
    grid: Res<Grid>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // One mesh and two materials, shared by every tile.
    let mesh = meshes.add(RegularPolygon::new(layout.size * 0.96, 6));
    let ground = materials.add(Color::srgb(0.32, 0.34, 0.30));
    let corridor = materials.add(Color::srgb(0.45, 0.36, 0.25));
    // RegularPolygon lies in the XY plane; lay it flat on XZ.
    let flat = Quat::from_rotation_x(-FRAC_PI_2);

    for (&hex, &terrain) in &grid.terrain {
        let material = match terrain {
            Terrain::Buildable => ground.clone(),
            Terrain::Corridor => corridor.clone(),
        };
        commands.spawn((
            GroundTile,
            hex,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material),
            // Flat on the ground, so its shadow could never be seen.
            NotShadowCaster,
            Transform::from_translation(layout.hex_to_world(hex)).with_rotation(flat),
            DespawnOnExit(GameState::Playing),
        ));
    }
}
