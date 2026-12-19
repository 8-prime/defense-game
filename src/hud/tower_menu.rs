//! What the building menu shows for a tower that shoots.

use bevy::prelude::*;

use crate::{
    hud::{
        building_menu::{BuildingMenu, spawn_row, spawn_title},
        theme,
    },
    state::GameState,
    towers::{stats::TowerStats, tower_type::TowerType},
};

pub fn plugin(app: &mut App) {
    app.add_systems(Update, update_stats.run_if(in_state(GameState::Playing)));
}

/// The texts that change while the menu is open.
#[derive(Component, Clone, Copy)]
enum Stat {
    Damage,
    Shots,
}

/// Anything else a tower can show or be set to gets its own section here.
pub fn spawn_content(panel: &mut ChildSpawnerCommands, tower_type: TowerType) {
    spawn_title::<Stat>(panel, tower_type.define().name, &[]);
    spawn_stats(panel);
}

fn spawn_stats(panel: &mut ChildSpawnerCommands) {
    spawn_row(panel, "Damage dealt", &[(Stat::Damage, theme::TEXT)]);
    spawn_row(panel, "Shots fired", &[(Stat::Shots, theme::TEXT)]);
}

fn update_stats(
    menu: Single<&BuildingMenu>,
    towers: Query<&TowerStats>,
    texts: Query<(&Stat, &mut Text)>,
) {
    let Ok(stats) = towers.get(menu.building) else {
        return;
    };

    for (stat, mut text) in texts {
        text.set_if_neq(Text::new(match stat {
            Stat::Damage => group_digits(stats.damage.round() as u64),
            Stat::Shots => group_digits(stats.shots),
        }));
    }
}

/// `1234567` becomes `1,234,567`. These numbers get long.
fn group_digits(number: u64) -> String {
    let digits = number.to_string();
    let mut grouped = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_are_grouped_by_thousands() {
        assert_eq!(
            [0, 999, 1000, 123_456, 1_234_567].map(group_digits),
            ["0", "999", "1,000", "123,456", "1,234,567"]
        );
    }
}
