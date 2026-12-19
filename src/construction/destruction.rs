//! Removes buildings the player has built.
//!
//! Destroying stays active after a press, so several buildings can be removed in a
//! row. It ends with Escape, its button in the build menu, or by picking a building.

use bevy::prelude::*;

use crate::{
    grid::{Grid, footprint::Footprint, hex_layout::HexLayout},
    input::{CursorHex, WorldPress, update_cursor_hex},
    state::InteractionMode,
    towers::PlayerBuilt,
};

pub fn plugin(app: &mut App) {
    app.add_observer(destroy_on_press.run_if(in_state(InteractionMode::Destroying)));
    app.add_systems(
        Update,
        draw_target
            .after(update_cursor_hex)
            .run_if(in_state(InteractionMode::Destroying)),
    );
}

/// The grid, ports and conveyor lines clean up after a despawned building themselves.
fn destroy_on_press(
    press: On<WorldPress>,
    mut commands: Commands,
    grid: Res<Grid>,
    removable: Query<(), With<PlayerBuilt>>,
) {
    if let Some(&building) = grid.occupant.get(&press.hex)
        && removable.contains(building)
    {
        commands.entity(building).despawn();
    }
}

/// High enough to be seen on top of conveyors.
const OUTLINE_HEIGHT: f32 = 0.4;
const TARGET_COLOR: Color = Color::srgb(1.0, 0.25, 0.2);
const NO_TARGET_COLOR: Color = Color::srgba(0.62, 0.65, 0.68, 0.4);

/// Outlines every hex of the building the next press would remove, or just the hex
/// under the cursor if there is nothing to remove.
fn draw_target(
    cursor: Res<CursorHex>,
    grid: Res<Grid>,
    layout: Res<HexLayout>,
    removable: Query<&Footprint, With<PlayerBuilt>>,
    mut gizmos: Gizmos,
) {
    let Some(hex) = cursor.0 else {
        return;
    };
    let target = grid
        .occupant
        .get(&hex)
        .and_then(|&building| removable.get(building).ok());
    let (hexes, color) = match target {
        Some(footprint) => (footprint.0.as_slice(), TARGET_COLOR),
        None => (&[hex][..], NO_TARGET_COLOR),
    };

    for &hex in hexes {
        let corners = layout.corners(hex, OUTLINE_HEIGHT);
        gizmos.linestrip(corners.into_iter().chain([corners[0]]), color);
    }
}
