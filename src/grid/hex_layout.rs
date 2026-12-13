use std::f32::consts::PI;

use bevy::prelude::*;

use crate::grid::{hex::Hex, hex_dir::HexDir};

const SQRT_3: f32 = 1.732_050_8;

#[derive(Resource, Clone, Copy)]
pub struct HexLayout {
    pub size: f32,
}

impl HexLayout {
    pub fn hex_to_world(&self, hex: Hex) -> Vec3 {
        let x = self.size * (SQRT_3 * hex.q as f32 + SQRT_3 / 2.0 * hex.r as f32);
        let z = self.size * (1.5 * hex.r as f32);
        Vec3::new(x, 0.0, z)
    }

    pub fn world_to_hex(&self, pos: Vec3) -> Hex {
        let q = (SQRT_3 / 3.0 * pos.x - pos.z / 3.0) / self.size;
        let r = (2.0 / 3.0 * pos.z) / self.size;
        Hex::round(q, r)
    }

    /// The six corners of a hex, in order, at height `y`.
    pub fn corners(&self, hex: Hex, y: f32) -> [Vec3; 6] {
        let c = self.hex_to_world(hex);
        std::array::from_fn(|i| {
            let a = (60.0 * i as f32 - 30.0).to_radians();
            Vec3::new(c.x + self.size * a.cos(), y, c.z + self.size * a.sin())
        })
    }

    /// Midpoint of one edge: where a belt enters or leaves a hex.
    pub fn edge_midpoint(&self, hex: Hex, dir: HexDir) -> Vec3 {
        let a = -(dir.0 as f32) * PI / 3.0;
        let inner = self.size * SQRT_3 / 2.0;
        self.hex_to_world(hex) + Vec3::new(inner * a.cos(), 0.0, inner * a.sin())
    }
}
