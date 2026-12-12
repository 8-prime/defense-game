use bevy::{prelude::*, window::PrimaryWindow};

use crate::{
    construction::placement::PlacementState,
    grid::{
        Grid,
        hex::{Hex, HexLayout},
    },
    state::GameState,
};

pub fn plugin(app: &mut App) {
    app.insert_resource(CursorHex(None));
    app.add_systems(
        Update,
        (update_cursor_hex, draw_placement_hex)
            .run_if(in_state(GameState::Playing))
            .chain(),
    );
}

const DISPLAY_GRID_RADIUS: i32 = 4;
const FREE_COLOR: Color = Color::srgb(0.769, 0.988, 0.757);
const OCCUPIED_COLOR: Color = Color::srgb(1.0, 0.478, 0.439);

#[derive(Resource)]
pub struct CursorHex(pub Option<Hex>);

fn update_cursor_hex(
    placement: Res<PlacementState>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut cursor_hex: ResMut<CursorHex>,
    hex_layout: Res<HexLayout>,
) {
    let Some(_) = &placement.active else {
        cursor_hex.0 = None;
        return;
    };

    let Some(cursor) = window.cursor_position() else {
        return;
    };

    let (camera, camera_transform) = *camera;

    let Ok(ray) = camera.viewport_to_world(camera_transform, cursor) else {
        return;
    };

    let Some(position) = ray.plane_intersection_point(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y))
    else {
        return;
    };

    cursor_hex.0 = Some(hex_layout.world_to_hex(position));
}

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
