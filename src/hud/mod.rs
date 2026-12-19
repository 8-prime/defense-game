//! The bottom bar: currency on the left, the buildings to pick from next to it.
//! On the right, the menu of the selected building while it is open.

use bevy::prelude::*;

use crate::{currency::Currency, state::GameState, towers::TowerAssets};

pub mod build_menu;
pub mod building_menu;
mod currency;
pub mod miner_menu;
pub mod theme;
pub mod tower_menu;

pub fn plugin(app: &mut App) {
    app.add_systems(
        OnEnter(GameState::Playing),
        spawn_hud.after(crate::currency::setup_currency),
    );
    build_menu::plugin(app);
    currency::plugin(app);
    building_menu::plugin(app);
    miner_menu::plugin(app);
    tower_menu::plugin(app);
}

fn spawn_hud(mut commands: Commands, currency: Res<Currency>, tower_assets: Res<TowerAssets>) {
    commands
        .spawn((
            Name::new("HUD"),
            Node {
                position_type: PositionType::Absolute,
                bottom: px(16),
                width: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(8),
                ..default()
            },
            // Only centres the bar; presses next to it belong to the world.
            Pickable::IGNORE,
            DespawnOnExit(GameState::Playing),
        ))
        .with_children(|hud| {
            build_menu::spawn_name_label(hud);

            hud.spawn((
                Name::new("Bottom Bar"),
                Node {
                    align_items: AlignItems::Center,
                    column_gap: px(12),
                    padding: UiRect::all(px(8)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(14)),
                    ..default()
                },
                BackgroundColor(theme::PANEL),
                BorderColor::all(theme::PANEL_BORDER),
                BoxShadow::new(Color::BLACK.with_alpha(0.45), px(0), px(6), px(0), px(18)),
            ))
            .with_children(|bar| {
                currency::spawn_currency(bar, &currency);
                // Divider.
                bar.spawn((
                    Node {
                        width: px(1),
                        height: px(56),
                        ..default()
                    },
                    BackgroundColor(theme::PANEL_BORDER),
                ));
                build_menu::spawn_build_menu(bar, &tower_assets);
            });
        });
}
