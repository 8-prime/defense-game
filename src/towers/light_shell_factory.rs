use bevy::prelude::*;

use crate::logistics::{
    items::{Inbox, ItemKind, Outbox, Stack},
    production::Recipe,
};

/// Turns ore into light shells.
#[derive(Component)]
#[require(
    Inbox = Inbox::new(200, &[ItemKind::Ore]),
    Outbox = Outbox::new(100),
    Recipe = LIGHT_SHELL_RECIPE,
)]
pub struct LightShellFactory;

/// A shell costs eight times the ore and eight times the time of a light bullet: up to
/// 64 ore in, 8 shells out per second.
const LIGHT_SHELL_RECIPE: Recipe = Recipe::new(
    Some(Stack::new(ItemKind::Ore, 8)),
    Stack::new(ItemKind::LightShell, 1),
    8,
);
