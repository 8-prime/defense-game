use bevy::prelude::*;

use crate::{
    grid::{Grid, hex_layout::HexLayout},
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
const FREE_COLOR: Color = Color::srgb(0.769, 0.988, 0.757);
const OCCUPIED_COLOR: Color = Color::srgb(1.0, 0.478, 0.439);

fn draw_placement_hex(
    cursor_hex: Res<CursorHex>,
    mut gizmos: Gizmos,
    layout: Res<HexLayout>,
    grid: Res<Grid>,
) {
    let Some(center_hex) = cursor_hex.0 else {
        return;
    };

    for hex in center_hex.range(DISPLAY_GRID_RADIUS) {
        if !grid.in_bounds(hex) {
            continue;
        }

        let falloff =
            (hex.distance(center_hex) as f32 / DISPLAY_GRID_RADIUS as f32).clamp(0.0, 1.0);

        let base_color = if grid.is_free(hex) {
            FREE_COLOR
        } else {
            OCCUPIED_COLOR
        };

        let corners = layout.corners(hex, 0.02);
        gizmos.linestrip(corners, base_color.with_alpha(falloff));
    }
}
