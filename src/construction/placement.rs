use bevy::{
    input::mouse::AccumulatedMouseScroll, picking::hover::Hovered, prelude::*,
    window::PrimaryWindow,
};

use crate::{
    construction::ui::ConstructionUi,
    currency::Currency,
    grid::{Grid, footprint::Footprint, hex_dir::HexDir, hex_layout::HexLayout},
    state::GameState,
    towers::{self, TowerAssets, tower_type::TowerType},
};

pub fn plugin(app: &mut App) {
    app.insert_resource(PlacementState { active: None });
    app.add_systems(
        Update,
        (rotate_placement, update_placement, handle_placement)
            .run_if(in_state(GameState::Playing))
            .chain(),
    );
}

#[derive(Resource)]
pub struct PlacementState {
    pub active: Option<ActivePlacement>,
}

#[derive(Clone, Copy)]
pub struct ActivePlacement {
    pub tower_type: TowerType,
    pub preview_entity: Entity,
    pub angle: HexDir,
}

#[derive(Component)]
pub struct TowerPreview;

pub fn stop_placement(commands: &mut Commands, placement: &mut PlacementState) {
    if let Some(active) = placement.active.take() {
        commands.entity(active.preview_entity).despawn();
    }
}

pub fn begin_placement(
    commands: &mut Commands,
    placement: &mut PlacementState,
    assets: &TowerAssets,
    tower_type: TowerType,
) {
    if let Some(previous) = placement.active.take() {
        commands.entity(previous.preview_entity).despawn();
    }

    let Some(visuals) = &assets.towers.get(&tower_type) else {
        return;
    };

    let preview_entity = commands
        .spawn((
            TowerPreview,
            WorldAssetRoot(visuals.scene.clone()),
            Transform::default().with_scale(Vec3::splat(tower_type.define().scale)),
            Visibility::default(),
        ))
        .id();

    placement.active = Some(ActivePlacement {
        tower_type,
        preview_entity,
        angle: HexDir::default(),
    })
}

/// Rotates the active placement by one hex side per scrolled frame.
/// Scrolling down rotates clockwise (seen from above), scrolling up counter-clockwise.
pub fn rotate_placement(
    scroll: Res<AccumulatedMouseScroll>,
    mut placement: ResMut<PlacementState>,
) {
    let Some(active) = &mut placement.active else {
        return;
    };

    // HexDir steps counter-clockwise, so a clockwise step is 5 steps (-1 mod 6).
    if scroll.delta.y < 0.0 {
        active.angle = active.angle.rotated(5);
    } else if scroll.delta.y > 0.0 {
        active.angle = active.angle.rotated(1);
    }
}

pub fn update_placement(
    placement: Res<PlacementState>,
    mut transforms: Query<&mut Transform, With<TowerPreview>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    hex_layout: Res<HexLayout>,
) {
    let Some(active) = &placement.active else {
        return;
    };

    let Ok(mut transform) = transforms.get_mut(active.preview_entity) else {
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

    transform.translation = hex_layout.hex_to_world(hex_layout.world_to_hex(position));
    transform.rotation = active.angle.to_rotation();
}

pub fn handle_placement(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    mut placement: ResMut<PlacementState>,
    transforms: Query<&Transform, With<TowerPreview>>,
    tower_assets: Res<TowerAssets>,
    mut currency: ResMut<Currency>,
    construction_ui: Single<&Hovered, With<ConstructionUi>>,
    hex_layout: Res<HexLayout>,
    grid: Res<Grid>,
) {
    if construction_ui.0 {
        return;
    }

    let Some(active) = &placement.active else {
        return;
    };

    let Ok(transform) = transforms.get(active.preview_entity) else {
        return;
    };

    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }

    let tower_type = active.tower_type;
    let angle = active.angle;
    let def = tower_type.define();
    let origin = hex_layout.world_to_hex(transform.translation);

    // Blocked: keep the preview so the player can pick another spot.
    if !grid.fits(&Footprint::placed(def.footprint, origin, angle)) {
        return;
    }

    if !currency.try_spend(def.price) {
        return;
    }

    stop_placement(&mut commands, &mut placement);

    towers::spawn_tower(
        &mut commands,
        tower_type,
        origin,
        angle,
        &hex_layout,
        &tower_assets,
    );
}
