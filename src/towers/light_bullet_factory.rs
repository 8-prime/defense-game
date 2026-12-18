use bevy::prelude::*;

use crate::logistics::{
    items::{Inbox, ItemKind, Outbox, Stack},
    production::Recipe,
};

/// Turns ore into light bullets.
#[derive(Component)]
#[require(
    Inbox = Inbox::new(200, &[ItemKind::Ore]),
    Outbox = Outbox::new(500),
    Recipe = LIGHT_BULLET_RECIPE,
)]
pub struct LightBulletFactory;

/// 1 ore into 1 light bullet every tick: up to 64 ore in, 64 bullets out per second.
///
/// Crafting every tick (rather than bigger batches less often) means bullets arrive
/// at turrets every tick, which the turrets' per-tick stagger turns into a smooth stream.
const LIGHT_BULLET_RECIPE: Recipe = Recipe::new(
    Some(Stack::new(ItemKind::Ore, 1)),
    Stack::new(ItemKind::LightBullet, 1),
    1,
);
