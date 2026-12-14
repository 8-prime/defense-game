use bevy::prelude::*;

use crate::{
    debug::DebugOptions,
    grid::hex_layout::HexLayout,
    logistics::port_index::PortIndex,
    towers::ports::{PortKind, Ports},
};

pub fn plugin(app: &mut App) {
    app.add_systems(Update, draw_ports);
}

const HEIGHT: f32 = 0.45;
const IN_COLOR: Color = Color::srgb(0.1, 0.45, 1.0);
const OUT_COLOR: Color = Color::srgb(1.0, 0.42, 0.05);
const LINKED_COLOR: Color = Color::srgb(0.2, 1.0, 0.3);
const CLASH_COLOR: Color = Color::srgb(1.0, 0.1, 0.1);

/// Draws an arrow across every port edge (pointing in the item flow direction).
///
/// Unconnected: blue for inputs, orange for outputs. Green when an output faces an input,
/// red when two ports of the same kind face each other.
fn draw_ports(
    opts: Res<DebugOptions>,
    ports: Query<&Ports>,
    index: Res<PortIndex>,
    layout: Res<HexLayout>,
    mut gizmos: Gizmos,
) {
    if !opts.active {
        return;
    }

    for ports in &ports {
        for port in &ports.0 {
            let inner = layout.hex_to_world(port.hex).with_y(HEIGHT);
            let outer = layout.hex_to_world(port.facing()).with_y(HEIGHT);
            let edge = (inner + outer) / 2.0;
            let out_dir = (outer - inner).normalize() * 0.3;

            let color = match (port.kind, index.partner(port).map(|p| p.kind)) {
                (PortKind::Out, Some(PortKind::In)) | (PortKind::In, Some(PortKind::Out)) => {
                    LINKED_COLOR
                }
                (_, Some(_)) => CLASH_COLOR,
                (PortKind::In, None) => IN_COLOR,
                (PortKind::Out, None) => OUT_COLOR,
            };

            let (from, to) = match port.kind {
                PortKind::Out => (edge - out_dir, edge + out_dir),
                PortKind::In => (edge + out_dir, edge - out_dir),
            };
            gizmos.arrow(from, to, color);
        }
    }
}
