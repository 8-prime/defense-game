use std::time::Duration;

use crate::{
    enemies::EnemyType,
    levels::phase::{EnemySpawnInfo, Phase},
};

pub fn get_phases() -> Vec<Phase> {
    return vec![phase_one(), phase_two(), phase_three()];
}

pub fn phase_one() -> Phase {
    return Phase {
        enemies: slime_stream(20, Duration::from_millis(500)),
        reward: 10,
    };
}

pub fn phase_two() -> Phase {
    return Phase {
        enemies: slime_stream(50, Duration::from_millis(400)),
        reward: 10,
    };
}

pub fn phase_three() -> Phase {
    return Phase {
        enemies: slime_stream(100, Duration::from_millis(250)),
        reward: 10,
    };
}

/// `count` slimes on the first path, one every `interval`.
///
/// Slimes are about 1 unit wide and move 2 units per second, so below 500 ms they overlap.
fn slime_stream(count: u32, interval: Duration) -> Vec<EnemySpawnInfo> {
    return (1..=count)
        .map(|i| EnemySpawnInfo {
            enemy_type: EnemyType::Slime,
            path_index: 0,
            spawn_at: interval * i,
        })
        .collect();
}
