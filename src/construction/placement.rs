use bevy::{input::mouse::AccumulatedMouseScroll, prelude::*};

use crate::{
    currency::Currency,
    grid::{Grid, footprint::Footprint, hex::Hex, hex_dir::HexDir, hex_layout::HexLayout},
    input::{CursorHex, WorldPress, update_cursor_hex},
    state::InteractionMode,
    towers::{self, TowerAssets, tower_type::TowerType},
};

pub fn plugin(app: &mut App) {
    app.insert_resource(PlacementState { active: None });
    app.add_systems(
        Update,
        (rotate_placement, update_placement)
            .chain()
            .after(update_cursor_hex)
            .run_if(in_state(InteractionMode::Placing)),
    );
    app.add_systems(OnExit(InteractionMode::Placing), clear_placement);
    app.add_observer(place_on_press.run_if(in_state(InteractionMode::Placing)));
}

/// Only holds a placement during [`InteractionMode::Placing`].
#[derive(Resource)]
pub struct PlacementState {
    pub active: Option<ActivePlacement>,
}

impl PlacementState {
    /// Drops a started conveyor route but keeps the conveyor picked.
    /// Returns whether there was one.
    pub fn cancel_route(&mut self) -> bool {
        match &mut self.active {
            Some(active) if !active.route.is_empty() => {
                active.route.clear();
                true
            }
            _ => false,
        }
    }
}

pub struct ActivePlacement {
    pub tower_type: TowerType,
    pub preview_entity: Entity,
    pub angle: HexDir,
    /// Only used by conveyors: the pressed start, then every pinned corner.
    /// Empty until the route is started. See `construction::routing`.
    pub route: Vec<Hex>,
}

#[derive(Component)]
pub struct TowerPreview;

/// Removes the preview however placing ended: built, cancelled or the level was left.
fn clear_placement(mut commands: Commands, mut placement: ResMut<PlacementState>) {
    if let Some(active) = placement.active.take() {
        commands.entity(active.preview_entity).despawn();
    }
}

/// Starts placing `tower_type`, replacing the tower that was being placed, if any.
pub fn begin_placement(
    commands: &mut Commands,
    placement: &mut PlacementState,
    mode: &mut NextState<InteractionMode>,
    assets: &TowerAssets,
    tower_type: TowerType,
) {
    let Some(visuals) = assets.towers.get(&tower_type) else {
        return;
    };

    if let Some(previous) = placement.active.take() {
        commands.entity(previous.preview_entity).despawn();
    }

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
        route: Vec::new(),
    });
    // Not `set`: when already placing, that would run `clear_placement` on the new preview.
    mode.set_if_different(InteractionMode::Placing);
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
    cursor_hex: Res<CursorHex>,
    mut previews: Query<(&mut Transform, &mut Visibility), With<TowerPreview>>,
    hex_layout: Res<HexLayout>,
) {
    let Some(active) = &placement.active else {
        return;
    };

    let Ok((mut transform, mut visibility)) = previews.get_mut(active.preview_entity) else {
        return;
    };

    // A started route draws its own preview.
    visibility.set_if_neq(if active.route.is_empty() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });

    transform.rotation = active.angle.to_rotation();
    if let Some(hex) = cursor_hex.0 {
        transform.translation = hex_layout.hex_to_world(hex);
    }
}

fn place_on_press(
    press: On<WorldPress>,
    mut commands: Commands,
    placement: Res<PlacementState>,
    mut mode: ResMut<NextState<InteractionMode>>,
    tower_assets: Res<TowerAssets>,
    mut currency: ResMut<Currency>,
    hex_layout: Res<HexLayout>,
    grid: Res<Grid>,
) {
    let Some(active) = &placement.active else {
        return;
    };

    // Conveyors are laid as routes. See `construction::routing`.
    if active.tower_type == TowerType::Conveyor {
        return;
    }

    let def = active.tower_type.define();

    // Blocked: keep the preview so the player can pick another spot.
    if !grid.fits(&Footprint::placed(def.footprint, press.hex, active.angle)) {
        return;
    }

    if !currency.try_spend(def.price) {
        return;
    }

    towers::spawn_tower(
        &mut commands,
        active.tower_type,
        press.hex,
        active.angle,
        &hex_layout,
        &tower_assets,
    );
    mode.set(InteractionMode::Normal);
}
