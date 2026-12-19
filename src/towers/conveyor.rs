use bevy::prelude::*;

use crate::{
    grid::{hex::Hex, hex_dir::HexDir},
    towers::ports::PortDef,
};

#[derive(Component)]
pub struct Conveyor;

/// The three conveyor meshes and the two local edges each one connects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConveyorPiece {
    Straight,
    Turn60,
    Turn120,
}

impl ConveyorPiece {
    pub const ALL: [Self; 3] = [Self::Straight, Self::Turn60, Self::Turn120];

    pub const fn scene_path(self) -> &'static str {
        match self {
            Self::Straight => "conveyor_straight.glb",
            Self::Turn60 => "conveyor_turn60.glb",
            Self::Turn120 => "conveyor_turn120.glb",
        }
    }

    pub const fn ports(self) -> &'static [PortDef] {
        match self {
            Self::Straight => const { &[PortDef::belt(Hex::ZERO, 3), PortDef::belt(Hex::ZERO, 0)] },
            // These pairs match the endpoints modelled in the GLB meshes.
            Self::Turn60 => const { &[PortDef::belt(Hex::ZERO, 3), PortDef::belt(Hex::ZERO, 2)] },
            Self::Turn120 => const { &[PortDef::belt(Hex::ZERO, 3), PortDef::belt(Hex::ZERO, 1)] },
        }
    }

    /// Finds the mesh and placement rotation whose two ends face `a` and `b`.
    pub fn for_directions(a: HexDir, b: HexDir) -> Option<(Self, HexDir)> {
        if a == b {
            return None;
        }

        for piece in Self::ALL {
            for rotation in 0..6 {
                let angle = HexDir(rotation);
                let ends = piece.ports();
                let first = ends[0].edge.rotated(rotation);
                let second = ends[1].edge.rotated(rotation);
                if (first == a && second == b) || (first == b && second == a) {
                    return Some((piece, angle));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pair_of_different_hex_directions_has_a_piece() {
        for a in HexDir::ALL {
            for b in HexDir::ALL {
                let piece = ConveyorPiece::for_directions(a, b);
                assert_eq!(piece.is_some(), a != b, "no piece for {a:?} and {b:?}");

                if let Some((piece, angle)) = piece {
                    let ends = piece
                        .ports()
                        .iter()
                        .map(|port| port.edge.rotated(angle.0))
                        .collect::<Vec<_>>();
                    assert!(ends.contains(&a) && ends.contains(&b));
                }
            }
        }
    }
}
