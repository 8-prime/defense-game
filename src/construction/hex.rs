use bevy::prelude::*;

use crate::{
    grid::{Grid, hex::Hex, hex_layout::HexLayout},
    input::{CursorHex, update_cursor_hex},
    state::InteractionMode,
};

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        draw_placement_hex
            .run_if(in_state(InteractionMode::Placing))
            .after(update_cursor_hex),
    );
}

const DISPLAY_GRID_RADIUS: i32 = 4;
/// Outlines are drawn smaller than their hex, so neighbours don't draw over each other.
const OUTLINE_SCALE: f32 = 0.88;
const OUTLINE_HEIGHT: f32 = 0.02;
const FREE_COLOR: Color = Color::srgb(0.769, 0.988, 0.757);
const OCCUPIED_COLOR: Color = Color::srgb(1.0, 0.478, 0.439);

/// Outlines the hexes around the cursor, fading out with the distance to it.
fn draw_placement_hex(
    cursor_hex: Res<CursorHex>,
    mut gizmos: Gizmos,
    layout: Res<HexLayout>,
    grid: Res<Grid>,
) {
    let Some(center_hex) = cursor_hex.0 else {
        return;
    };

    let highlight_center = layout.hex_to_world(center_hex);
    let neighbor_distance = layout
        .hex_to_world(Hex::new(1, 0))
        .distance(layout.hex_to_world(Hex::ZERO));
    // Reaches zero just past the outermost hexes.
    let fade_distance = (DISPLAY_GRID_RADIUS as f32 + 0.5) * neighbor_distance;

    for hex in center_hex.range(DISPLAY_GRID_RADIUS) {
        if !grid.in_bounds(hex) {
            continue;
        }

        let color = if grid.is_free(hex) {
            FREE_COLOR
        } else {
            OCCUPIED_COLOR
        };

        // Fading per corner instead of per hex makes the highlight round and smooth.
        let hex_center = layout.hex_to_world(hex);
        let corners = layout.corners(hex, 0.0).map(|corner| {
            let position = hex_center.lerp(corner, OUTLINE_SCALE);
            let distance = position.distance(highlight_center) / fade_distance;
            // Squared, so the rim melts into the ground instead of ending in a visible step.
            let alpha = (1.0 - distance).clamp(0.0, 1.0).powi(2);
            (position.with_y(OUTLINE_HEIGHT), color.with_alpha(alpha))
        });

        // The first corner again at the end closes the outline.
        gizmos.linestrip_gradient(corners.into_iter().chain([corners[0]]));
    }
}
