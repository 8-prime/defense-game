use bevy::prelude::*;

/// What a tower has done since it was built.
#[derive(Component, Default)]
pub struct TowerStats {
    /// Bullets or shells fired, whether they hit or not.
    pub shots: u64,
    /// Health taken off enemies. Damage beyond what an enemy had left doesn't count.
    ///
    /// An `f32` would stop adding up correctly after enough bullets.
    pub damage: f64,
}
