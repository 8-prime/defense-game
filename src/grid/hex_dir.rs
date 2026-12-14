use std::f32::consts::PI;

use crate::grid::hex::Hex;
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct HexDir(pub u8);

impl HexDir {
    pub const ALL: [HexDir; 6] = [
        HexDir(0),
        HexDir(1),
        HexDir(2),
        HexDir(3),
        HexDir(4),
        HexDir(5),
    ];

    const OFFSETS: [Hex; 6] = [
        Hex::new(1, 0),
        Hex::new(1, -1),
        Hex::new(0, -1),
        Hex::new(-1, 0),
        Hex::new(-1, 1),
        Hex::new(0, 1),
    ];

    pub fn offset(self) -> Hex {
        Self::OFFSETS[self.0 as usize % 6]
    }

    pub fn opposite(self) -> HexDir {
        self.rotated(3)
    }

    pub fn rotated(self, steps: u8) -> HexDir {
        HexDir((self.0 + steps) % 6)
    }

    pub fn to_rotation(self) -> Quat {
        Quat::from_rotation_y(self.0 as f32 * PI / 3.0)
    }
}
