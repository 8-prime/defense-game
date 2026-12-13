use std::f32::consts::PI;

use bevy::prelude::*;

use crate::grid::hex_dir::HexDir;

pub const HEX_SIZE: f32 = 1.0; // center to corner, in world units
const SQRT_3: f32 = 1.732_050_8;

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Hex {
    pub q: i32,
    pub r: i32,
}

impl Hex {
    pub const ZERO: Hex = Hex { q: 0, r: 0 };
    pub const fn new(q: i32, r: i32) -> Self {
        Self { q, r }
    }

    pub const fn s(&self) -> i32 {
        -self.q - self.r
    }

    fn neighbor(self, dir: HexDir) -> Hex {
        self + dir.offset()
    }

    pub fn neighbors(self) -> impl Iterator<Item = Hex> {
        HexDir::ALL.into_iter().map(move |d| self.neighbor(d))
    }

    /// Number of steps between two hexes.
    pub fn distance(self, other: Hex) -> i32 {
        let d = self - other;
        (d.q.abs() + d.r.abs() + d.s().abs()) / 2
    }

    /// Every hex within `radius` steps of `self`, including `self`.
    pub fn range(self, radius: i32) -> impl Iterator<Item = Hex> {
        (-radius..=radius).flat_map(move |dq| {
            let lo = (-radius).max(-dq - radius);
            let hi = radius.min(-dq + radius);
            (lo..=hi).map(move |dr| self + Hex::new(dq, dr))
        })
    }

    pub fn rotated(self, steps: u8) -> Hex {
        let (q, r, s) = (self.q, self.r, self.s());
        match steps % 6 {
            0 => Hex::new(q, r),
            1 => Hex::new(-s, -q),
            2 => Hex::new(r, s),
            3 => Hex::new(-q, -r),
            4 => Hex::new(s, q),
            _ => Hex::new(-r, -s), // 5
        }
    }

    pub fn round(qf: f32, rf: f32) -> Hex {
        let sf = -qf - rf;
        let (mut q, mut r, s) = (qf.round(), rf.round(), sf.round());
        let (dq, dr, ds) = ((q - qf).abs(), (r - rf).abs(), (s - sf).abs());
        if dq > dr && dq > ds {
            q = -r - s;
        } else if dr > ds {
            r = -q - s;
        }
        Hex::new(q as i32, r as i32)
    }
}

impl std::ops::Add for Hex {
    type Output = Hex;
    fn add(self, o: Hex) -> Hex {
        Hex::new(self.q + o.q, self.r + o.r)
    }
}

impl std::ops::Sub for Hex {
    type Output = Hex;
    fn sub(self, o: Hex) -> Hex {
        Hex::new(self.q - o.q, self.r - o.r)
    }
}
