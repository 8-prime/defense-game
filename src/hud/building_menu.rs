//! The menu on the right for the building the player selected.
//!
//! A press on a building that has something to show opens it, a press anywhere else in
//! the world closes it. This is only the frame and the pieces to fill it with; what is
//! inside comes from [`miner_menu`] and [`tower_menu`].

use bevy::prelude::*;

use crate::{
    grid::Grid,
    hud::{miner_menu, theme, tower_menu},
    input::WorldPress,
    state::{GameState, InteractionMode},
    towers::{miner::Miner, stats::TowerStats, tower_type::TowerType},
};

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(InteractionMode::Placing), close_menu);
    app.add_systems(OnEnter(InteractionMode::Destroying), close_menu);
    app.add_observer(open_or_close_menu.run_if(in_state(InteractionMode::Normal)));
}

/// The open menu. It only exists while it is shown, and there is never more than one.
#[derive(Component)]
pub struct BuildingMenu {
    pub building: Entity,
}

fn open_or_close_menu(
    press: On<WorldPress>,
    grid: Res<Grid>,
    miners: Query<(), With<Miner>>,
    towers: Query<&TowerType, With<TowerStats>>,
    menus: Query<(Entity, &BuildingMenu)>,
    mut commands: Commands,
) {
    let pressed = grid.occupant.get(&press.hex).copied();

    for (menu, open_for) in &menus {
        if pressed == Some(open_for.building) {
            return;
        }
        commands.entity(menu).despawn();
    }

    let Some(building) = pressed else {
        return;
    };
    if miners.contains(building) {
        spawn_menu(&mut commands, building, miner_menu::spawn_content);
    } else if let Ok(&tower_type) = towers.get(building) {
        spawn_menu(&mut commands, building, |panel| {
            tower_menu::spawn_content(panel, tower_type);
        });
    }
}

fn close_menu(mut commands: Commands, menus: Query<Entity, With<BuildingMenu>>) {
    for menu in &menus {
        commands.entity(menu).despawn();
    }
}

fn spawn_menu(
    commands: &mut Commands,
    building: Entity,
    content: impl FnOnce(&mut ChildSpawnerCommands),
) {
    commands
        .spawn((
            Name::new("Building Menu"),
            BuildingMenu { building },
            Node {
                position_type: PositionType::Absolute,
                right: px(16),
                height: percent(100),
                align_items: AlignItems::Center,
                ..default()
            },
            // Only centres the panel; presses above and below it belong to the world.
            Pickable::IGNORE,
            DespawnOnExit(GameState::Playing),
        ))
        .with_children(|menu| {
            menu.spawn((
                Node {
                    width: px(260),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(10),
                    padding: UiRect::all(px(16)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(14)),
                    ..default()
                },
                BackgroundColor(theme::PANEL),
                BorderColor::all(theme::PANEL_BORDER),
                BoxShadow::new(Color::BLACK.with_alpha(0.45), px(0), px(6), px(0), px(18)),
            ))
            .with_children(content);
        });
}

/// The building's name with a line below it. Takes values like [`spawn_row`].
pub fn spawn_title<V: Component + Copy>(
    panel: &mut ChildSpawnerCommands,
    name: &str,
    values: &[(V, Color)],
) {
    spawn_label_and_values(panel, name, 20.0, theme::TEXT, values);
    // Divider.
    panel.spawn((
        Node {
            height: px(1),
            ..default()
        },
        BackgroundColor(theme::PANEL_BORDER),
    ));
}

/// A label on the left with values on the right.
///
/// Every value is an empty text with its marker `V` on it, for a system to fill in.
pub fn spawn_row<V: Component + Copy>(
    panel: &mut ChildSpawnerCommands,
    label: &str,
    values: &[(V, Color)],
) {
    spawn_label_and_values(panel, label, 14.0, theme::TEXT_MUTED, values);
}

fn spawn_label_and_values<V: Component + Copy>(
    panel: &mut ChildSpawnerCommands,
    label: &str,
    label_size: f32,
    label_color: Color,
    values: &[(V, Color)],
) {
    panel
        .spawn(Node {
            align_items: AlignItems::Center,
            column_gap: px(6),
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                TextFont::from_font_size(label_size),
                TextColor(label_color),
                Node {
                    // Pushes the values to the right edge.
                    margin: UiRect::right(auto()),
                    ..default()
                },
            ));
            for &(value, color) in values {
                row.spawn((
                    value,
                    Text::default(),
                    TextFont::from_font_size(14.0),
                    TextColor(color),
                ));
            }
        });
}
