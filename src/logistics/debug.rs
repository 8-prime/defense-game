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
const BELT_COLOR: Color = Color::srgb(0.7, 0.7, 0.7);

/// Draws an arrow across every port edge (pointing in the item flow direction).
///
/// Unconnected: blue for inputs, orange for outputs, grey bar for conveyor ends.
/// Green when the facing port forms a valid connection, red when it does not
/// (two inputs or two outputs facing each other).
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

            let color = match index.partner(port) {
                Some(partner) if port.kind.connects_to(partner.kind) => LINKED_COLOR,
                Some(_) => CLASH_COLOR,
                None => match port.kind {
                    PortKind::In => IN_COLOR,
                    PortKind::Out => OUT_COLOR,
                    PortKind::Belt => BELT_COLOR,
                },
            };

            match port.kind {
                PortKind::Out => {
                    gizmos.arrow(edge - out_dir, edge + out_dir, color);
                }
                PortKind::In => {
                    gizmos.arrow(edge + out_dir, edge - out_dir, color);
                }
                // Belts have no direction yet: a short bar along the edge instead of an arrow.
                PortKind::Belt => {
                    let along = Vec3::new(-out_dir.z, 0.0, out_dir.x) * 0.6;
                    gizmos.line(edge - along, edge + along, color);
                }
            }
        }
    }
}
