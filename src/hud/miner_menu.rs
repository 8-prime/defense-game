//! What the building menu shows for a miner: its stats, and its upgrades for sale.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui::Pressed,
    ui_widgets::{Activate, Button},
};

use crate::{
    currency::Currency,
    hud::{
        building_menu::{BuildingMenu, spawn_row, spawn_title},
        theme,
    },
    logistics::{items::Outbox, production::Recipe},
    state::GameState,
    towers::miner::Miner,
};

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (update_stats, update_upgrade_button).run_if(in_state(GameState::Playing)),
    );
    app.add_observer(buy_upgrade);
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

pub fn spawn_content(panel: &mut ChildSpawnerCommands) {
    spawn_title(panel, "Miner", &[(Stat::Level, theme::TEXT_MUTED)]);
    spawn_row(
        panel,
        "Ore per second",
        &[(Stat::Rate, theme::TEXT), (Stat::RateGain, theme::ACCENT)],
    );
    spawn_row(panel, "Stored", &[(Stat::Stored, theme::TEXT)]);
    spawn_upgrade_button(panel);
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
    menu: Single<&BuildingMenu>,
    miners: Query<(&Miner, &Recipe, &Outbox)>,
    texts: Query<(&Stat, &mut Text)>,
) {
    let Ok((miner, recipe, outbox)) = miners.get(menu.building) else {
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
    menu: Single<&BuildingMenu>,
    miners: Query<&Miner>,
    button: Single<(&Hovered, Has<Pressed>, &mut BackgroundColor), With<UpgradeButton>>,
    label: Single<(&mut Text, &mut TextColor), With<UpgradeLabel>>,
    mut price_tag: Single<&mut Node, With<PriceTag>>,
    price: Single<(&mut Text, &mut TextColor), (With<PriceText>, Without<UpgradeLabel>)>,
) {
    let Ok(miner) = miners.get(menu.building) else {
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
    menu: Single<&BuildingMenu>,
    mut miners: Query<(&mut Miner, &mut Recipe)>,
    mut currency: ResMut<Currency>,
) {
    if !buttons.contains(event.entity) {
        return;
    }
    if let Ok((mut miner, mut recipe)) = miners.get_mut(menu.building) {
        miner.buy_upgrade(&mut recipe, &mut currency);
    }
}
