use std::time::Duration;

use crate::{
    currency::PlayerCurrencies,
    enemies::{EnemyType, slime::SlimeColor},
    levels::phase::{EnemySpawnInfo, Phase, PhaseReward},
};

pub fn get_phases() -> Vec<Phase> {
    return vec![phase_one(), phase_two()];
}

pub fn phase_one() -> Phase {
    return Phase {
        enemies: vec![
            EnemySpawnInfo {
                enemy_type: EnemyType::Slime(SlimeColor::Green),
                path_index: 0,
                spawn_at: Duration::from_millis(500),
            },
            EnemySpawnInfo {
                enemy_type: EnemyType::Slime(SlimeColor::Green),
                path_index: 0,
                spawn_at: Duration::from_millis(1000),
            },
        ],
        reward: PhaseReward {
            rewards: PlayerCurrencies::from(20, 10, 20),
        },
    };
}

pub fn phase_two() -> Phase {
    return Phase {
        enemies: vec![
            EnemySpawnInfo {
                enemy_type: EnemyType::Slime(SlimeColor::Green),
                path_index: 0,
                spawn_at: Duration::from_millis(500),
            },
            EnemySpawnInfo {
                enemy_type: EnemyType::Slime(SlimeColor::Green),
                path_index: 0,
                spawn_at: Duration::from_millis(1000),
            },
        ],
        reward: PhaseReward {
            rewards: PlayerCurrencies::from(20, 10, 20),
        },
    };
}
