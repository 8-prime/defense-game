use std::time::Duration;

use crate::{
    enemies::EnemyType,
    levels::phase::{EnemySpawnInfo, Phase},
};

pub fn get_phases() -> Vec<Phase> {
    return vec![phase_one(), phase_two()];
}

pub fn phase_one() -> Phase {
    return Phase {
        enemies: vec![
            EnemySpawnInfo {
                enemy_type: EnemyType::Slime,
                path_index: 0,
                spawn_at: Duration::from_millis(500),
            },
            EnemySpawnInfo {
                enemy_type: EnemyType::Slime,
                path_index: 0,
                spawn_at: Duration::from_millis(1000),
            },
        ],
        reward: 10,
    };
}

pub fn phase_two() -> Phase {
    return Phase {
        enemies: vec![
            EnemySpawnInfo {
                enemy_type: EnemyType::Slime,
                path_index: 0,
                spawn_at: Duration::from_millis(500),
            },
            EnemySpawnInfo {
                enemy_type: EnemyType::Slime,
                path_index: 0,
                spawn_at: Duration::from_millis(1000),
            },
        ],
        reward: 10,
    };
}
