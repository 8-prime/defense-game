//! The menu on the right that shows a miner's stats and sells its upgrades.
//!
//! A press on a miner opens it, a press anywhere else in the world closes it.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui::Pressed,
    ui_widgets::{Activate, Button},
};

use crate::{
    currency::Currency,
    grid::Grid,
    hud::theme,
    input::WorldPress,
    logistics::{items::Outbox, production::Recipe},
    state::{GameState, InteractionMode},
    towers::miner::Miner,
};

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (update_stats, update_upgrade_button).run_if(in_state(GameState::Playing)),
    );
    app.add_systems(OnEnter(InteractionMode::Placing), close_menu);
    app.add_systems(OnEnter(InteractionMode::Destroying), close_menu);
    app.add_observer(open_or_close_menu.run_if(in_state(InteractionMode::Normal)));
    app.add_observer(buy_upgrade);
}

/// The open menu. It only exists while it is shown.
#[derive(Component)]
pub struct MinerMenu {
    miner: Entity,
}

#[derive(Component)]
pub struct UpgradeButton;

/// The texts that change while the menu is open.
#[derive(Component, Clone, Copy)]
enum Stat {
    Level,
    Rate,
    /// What the next upgrade adds to the rate.
    RateGain,
    Stored,
}

#[derive(Component)]
struct UpgradeLabel;

/// The gem and the price, gone once there is nothing left to buy.
#[derive(Component)]
struct PriceTag;

#[derive(Component)]
struct PriceText;

fn open_or_close_menu(
    press: On<WorldPress>,
    grid: Res<Grid>,
    miners: Query<(), With<Miner>>,
    menus: Query<(Entity, &MinerMenu)>,
    mut commands: Commands,
) {
    let miner = grid
        .occupant
        .get(&press.hex)
        .copied()
        .filter(|&entity| miners.contains(entity));

    for (menu, open_for) in &menus {
        if miner == Some(open_for.miner) {
            return;
        }
        commands.entity(menu).despawn();
    }
    if let Some(miner) = miner {
        spawn_menu(&mut commands, miner);
    }
}

fn close_menu(mut commands: Commands, menus: Query<Entity, With<MinerMenu>>) {
    for menu in &menus {
        commands.entity(menu).despawn();
    }
}

fn spawn_menu(commands: &mut Commands, miner: Entity) {
    commands
        .spawn((
            Name::new("Miner Menu"),
            MinerMenu { miner },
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
            .with_children(|panel| {
                spawn_row(panel, "Miner", 20.0, theme::TEXT, &[Stat::Level]);
                // Divider.
                panel.spawn((
                    Node {
                        height: px(1),
                        ..default()
                    },
                    BackgroundColor(theme::PANEL_BORDER),
                ));
                spawn_row(
                    panel,
                    "Ore per second",
                    14.0,
                    theme::TEXT_MUTED,
                    &[Stat::Rate, Stat::RateGain],
                );
                spawn_row(panel, "Stored", 14.0, theme::TEXT_MUTED, &[Stat::Stored]);
                spawn_upgrade_button(panel);
            });
        });
}

/// A label on the left with stats on the right.
fn spawn_row(
    panel: &mut ChildSpawnerCommands,
    label: &str,
    label_size: f32,
    label_color: Color,
    stats: &[Stat],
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
                    // Pushes the stats to the right edge.
                    margin: UiRect::right(auto()),
                    ..default()
                },
            ));
            for &stat in stats {
                row.spawn((
                    stat,
                    Text::default(),
                    TextFont::from_font_size(14.0),
                    TextColor(match stat {
                        Stat::Level => theme::TEXT_MUTED,
                        Stat::RateGain => theme::ACCENT,
                        Stat::Rate | Stat::Stored => theme::TEXT,
                    }),
                ));
            }
        });
}

fn spawn_upgrade_button(panel: &mut ChildSpawnerCommands) {
    panel
        .spawn((
            Name::new("Upgrade Button"),
            Button,
            UpgradeButton,
            Hovered::default(),
            Node {
                height: px(40),
                margin: UiRect::top(px(4)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: px(12),
                border_radius: BorderRadius::all(px(9)),
                ..default()
            },
            BackgroundColor(theme::CARD),
        ))
        .with_children(|button| {
            button.spawn((
                UpgradeLabel,
                Text::default(),
                TextFont::from_font_size(16.0),
                TextColor(theme::TEXT),
            ));
            button
                .spawn((
                    PriceTag,
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: px(6),
                        ..default()
                    },
                ))
                .with_children(|price| {
                    price.spawn(theme::currency_gem(8.0));
                    price.spawn((
                        PriceText,
                        Text::default(),
                        TextFont::from_font_size(16.0),
                        TextColor(theme::TEXT),
                    ));
                });
        });
}

fn update_stats(
    time: Res<Time<Fixed>>,
    menu: Single<&MinerMenu>,
    miners: Query<(&Miner, &Recipe, &Outbox)>,
    texts: Query<(&Stat, &mut Text)>,
) {
    let Ok((miner, recipe, outbox)) = miners.get(menu.miner) else {
        return;
    };
    let rate = recipe.per_second(time.timestep());

    for (stat, mut text) in texts {
        text.set_if_neq(Text::new(match stat {
            Stat::Level => format!("Level {}", miner.level()),
            Stat::Rate => format_rate(rate),
            Stat::RateGain => miner.next_upgrade().map_or(String::new(), |upgrade| {
                let upgraded = upgrade.recipe.per_second(time.timestep());
                format!("+{}", format_rate(upgraded - rate))
            }),
            Stat::Stored => format!("{} / {}", outbox.counts().total(), outbox.capacity()),
        }));
    }
}

/// At most one decimal, and none for whole numbers.
fn format_rate(rate: f32) -> String {
    ((rate * 10.0).round() / 10.0).to_string()
}

fn update_upgrade_button(
    currency: Res<Currency>,
    menu: Single<&MinerMenu>,
    miners: Query<&Miner>,
    button: Single<(&Hovered, Has<Pressed>, &mut BackgroundColor), With<UpgradeButton>>,
    label: Single<(&mut Text, &mut TextColor), With<UpgradeLabel>>,
    mut price_tag: Single<&mut Node, With<PriceTag>>,
    price: Single<(&mut Text, &mut TextColor), (With<PriceText>, Without<UpgradeLabel>)>,
) {
    let Ok(miner) = miners.get(menu.miner) else {
        return;
    };
    let upgrade = miner.next_upgrade();
    let affordable = upgrade.is_some_and(|upgrade| upgrade.price <= currency.0);

    let (hovered, pressed, mut background) = button.into_inner();
    background.set_if_neq(BackgroundColor(if !affordable {
        theme::CARD
    } else if pressed {
        theme::CARD_PRESSED
    } else if hovered.0 {
        theme::CARD_HOVERED
    } else {
        theme::CARD
    }));

    let (mut label, mut label_color) = label.into_inner();
    label.set_if_neq(Text::new(if upgrade.is_some() {
        "Upgrade"
    } else {
        "Fully upgraded"
    }));
    label_color.set_if_neq(TextColor(if affordable {
        theme::TEXT
    } else {
        theme::TEXT_MUTED
    }));

    let display = if upgrade.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if price_tag.display != display {
        price_tag.display = display;
    }
    if let Some(upgrade) = upgrade {
        let (mut price, mut price_color) = price.into_inner();
        price.set_if_neq(Text::new(upgrade.price.to_string()));
        price_color.set_if_neq(TextColor(if affordable {
            theme::TEXT
        } else {
            theme::TEXT_UNAFFORDABLE
        }));
    }
}

fn buy_upgrade(
    event: On<Activate>,
    buttons: Query<(), With<UpgradeButton>>,
    menu: Single<&MinerMenu>,
    mut miners: Query<(&mut Miner, &mut Recipe)>,
    mut currency: ResMut<Currency>,
) {
    if !buttons.contains(event.entity) {
        return;
    }
    if let Ok((mut miner, mut recipe)) = miners.get_mut(menu.miner) {
        miner.buy_upgrade(&mut recipe, &mut currency);
    }
}
