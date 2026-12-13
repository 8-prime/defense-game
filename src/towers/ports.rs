use bevy::prelude::*;

use crate::grid::{hex::Hex, hex_dir::HexDir};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortKind {
    In,
    Out,
}

#[derive(Clone, Copy, Debug)]
pub struct PortDef {
    pub hex: Hex,
    pub edge: HexDir,
    pub kind: PortKind,
}

impl PortDef {
    pub const fn input(hex: Hex, edge: u8) -> Self {
        Self {
            hex,
            edge: HexDir(edge),
            kind: PortKind::In,
        }
    }

    pub const fn output(hex: Hex, edge: u8) -> Self {
        Self {
            hex,
            edge: HexDir(edge),
            kind: PortKind::Out,
        }
    }

    pub fn placed(&self, origin: Hex, angle: HexDir) -> Port {
        Port {
            hex: origin + self.hex.rotated(angle.0),
            edge: self.edge.rotated(angle.0),
            kind: self.kind,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Port {
    pub hex: Hex,
    pub edge: HexDir,
    pub kind: PortKind,
}

impl Port {
    pub fn facing(&self) -> Hex {
        self.hex + self.edge.offset()
    }
}

#[derive(Component, Clone, Debug, Default)]
pub struct Ports(pub Vec<Port>);

impl Ports {
    pub fn from_defs(defs: &[PortDef], origin: Hex, angle: HexDir) -> Self {
        Self(defs.iter().map(|def| def.placed(origin, angle)).collect())
    }
}
