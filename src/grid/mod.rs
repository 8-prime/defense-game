use bevy::prelude::*;
use std::collections::HashMap;

use crate::grid::hex::Hex;

mod hex;
mod hex_dir;
mod hex_layout;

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
}
