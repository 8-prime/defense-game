use bevy::prelude::*;

use crate::{logistics::items::ItemKind, state::GameState};

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(GameState::Playing), setup_currency);
}

pub fn setup_currency(mut commands: Commands) {
    commands.insert_resource(Currency::default());
}

/// The single shared resource that pays for buildings and upgrades.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Currency(pub u64);

impl Default for Currency {
    fn default() -> Self {
        Self(50)
    }
}

impl Currency {
    /// Subtracts `amount` if the balance covers it. Returns whether it did.
    pub fn try_spend(&mut self, amount: u64) -> bool {
        if self.0 < amount {
            return false;
        }

        self.0 -= amount;
        return true;
    }

    pub fn deposit(&mut self, amount: u64) {
        self.0 = self.0.saturating_add(amount);
    }

    pub fn worth(item: ItemKind) -> u64 {
        match item {
            ItemKind::Ore => 1,
            ItemKind::LightBullet => 1,
            // The ore that went into it.
            ItemKind::LightShell => 8,
        }
    }
}
