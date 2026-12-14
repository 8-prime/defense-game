use bevy::prelude::*;

use crate::logistics::{
    items::{Inbox, ItemKind, Outbox, Stack},
    production::Recipe,
};

/// Takes any item in and turns it into resources.
#[derive(Component)]
#[require(Inbox = Inbox::new(1000, ItemKind::ALL))]
pub struct Scrapper;

#[derive(Component)]
pub struct Conveyor;

/// Passes items straight through. The buffers are large so a junction never
/// becomes the bottleneck of a busy line.
#[derive(Component)]
#[require(Inbox = Inbox::new(500, ItemKind::ALL), Outbox = Outbox::new(500))]
pub struct Splitter;

/// Passes items straight through. The buffers are large so a junction never
/// becomes the bottleneck of a busy line.
#[derive(Component)]
#[require(Inbox = Inbox::new(500, ItemKind::ALL), Outbox = Outbox::new(500))]
pub struct Merger;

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
    Stack::new(ItemKind::LightBullet, 100),
    1,
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawning_a_marker_brings_its_item_buffers() {
        let mut world = World::new();
        let factory = world.spawn(LightBulletFactory).id();
        let scrapper = world.spawn(Scrapper).id();
        let conveyor = world.spawn(Conveyor).id();

        let inbox = world.get::<Inbox>(factory).unwrap();
        assert!(inbox.room_for(ItemKind::Ore) > 0);
        assert_eq!(inbox.room_for(ItemKind::LightBullet), 0);
        assert!(world.get::<Outbox>(factory).is_some());

        assert!(world.get::<Inbox>(scrapper).is_some());
        assert!(world.get::<Outbox>(scrapper).is_none());

        // Conveyor pieces hold nothing; their line carries the items.
        assert!(world.get::<Inbox>(conveyor).is_none());
        assert!(world.get::<Outbox>(conveyor).is_none());
    }
}
