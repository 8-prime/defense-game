//! Buildings that make items: a [`Recipe`] turns inbox contents into outbox contents.

use std::time::Duration;

use bevy::prelude::*;

use crate::{
    logistics::{
        items::{Inbox, Outbox, Stack},
        transport::LogisticsStep,
    },
    state::PhaseState,
};

pub fn plugin(app: &mut App) {
    // Nothing is made between phases, so waiting before "Play" gains the player nothing.
    app.add_systems(
        FixedUpdate,
        craft
            .in_set(LogisticsStep::Process)
            .run_if(in_state(PhaseState::Active)),
    );
}

/// Makes `output` out of `input` once every `ticks` fixed ticks (64 per second).
///
/// A craft only finishes when the input is in the inbox and the whole output fits
/// in the outbox; until then the building waits, ready, and finishes the moment
/// both are true. A recipe without input (a miner) only waits for outbox room.
#[derive(Component, Debug, Clone)]
pub struct Recipe {
    pub input: Option<Stack>,
    pub output: Stack,
    pub ticks: u64,
    progress: u64,
}

impl Recipe {
    pub const fn new(input: Option<Stack>, output: Stack, ticks: u64) -> Self {
        Self {
            input,
            output,
            ticks,
            progress: 0,
        }
    }

    /// How many items this makes per second when nothing holds it up.
    pub fn per_second(&self, timestep: Duration) -> f32 {
        self.output.count as f32 / (self.ticks as f32 * timestep.as_secs_f32())
    }

    /// Advances by one tick; returns whether a craft is due.
    fn tick(&mut self) -> bool {
        self.progress = (self.progress + 1).min(self.ticks);
        self.progress == self.ticks
    }
}

fn craft(mut crafters: Query<(&mut Recipe, Option<&mut Inbox>, &mut Outbox)>) {
    for (mut recipe, inbox, mut outbox) in &mut crafters {
        if !recipe.tick() || outbox.room() < recipe.output.count {
            continue;
        }
        if let Some(input) = recipe.input {
            let Some(mut inbox) = inbox else {
                continue;
            };
            if inbox.counts().get(input.kind) < input.count {
                continue;
            }
            inbox.take(input.kind, input.count);
        }
        outbox.push(recipe.output);
        recipe.progress = 0;
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::{logistics::items::ItemKind, state::GameState};

    fn run(world: &mut World, ticks: u64) {
        let mut schedule = Schedule::default();
        schedule.add_systems(craft);
        for _ in 0..ticks {
            schedule.run(world);
        }
    }

    fn outbox_count(world: &World, entity: Entity, kind: ItemKind) -> u32 {
        world.get::<Outbox>(entity).unwrap().counts().get(kind)
    }

    #[test]
    fn miner_produces_on_its_own_until_the_outbox_is_full() {
        let mut world = World::new();
        let miner = world
            .spawn((
                Recipe::new(None, Stack::new(ItemKind::Ore, 2), 4),
                Outbox::new(5),
            ))
            .id();

        run(&mut world, 8);
        assert_eq!(outbox_count(&world, miner, ItemKind::Ore), 4);
        // A third batch of 2 doesn't fit in the 1 slot left, so it waits.
        run(&mut world, 20);
        assert_eq!(outbox_count(&world, miner, ItemKind::Ore), 4);
    }

    #[test]
    fn factory_turns_ore_into_bullets_only_while_it_has_ore() {
        let mut world = World::new();
        let mut inbox = Inbox::new(10, &[ItemKind::Ore]);
        inbox.push(Stack::new(ItemKind::Ore, 2));
        let factory = world
            .spawn((
                Recipe::new(
                    Some(Stack::new(ItemKind::Ore, 1)),
                    Stack::new(ItemKind::LightBullet, 10),
                    4,
                ),
                inbox,
                Outbox::new(100),
            ))
            .id();

        run(&mut world, 20);
        assert_eq!(outbox_count(&world, factory, ItemKind::LightBullet), 20);
        let ore_left = world
            .get::<Inbox>(factory)
            .unwrap()
            .counts()
            .get(ItemKind::Ore);
        assert_eq!(ore_left, 0);

        // It sat ready while out of ore, so new ore is crafted on the very next tick.
        world
            .get_mut::<Inbox>(factory)
            .unwrap()
            .push(Stack::new(ItemKind::Ore, 1));
        run(&mut world, 1);
        assert_eq!(outbox_count(&world, factory, ItemKind::LightBullet), 30);
    }

    #[test]
    fn crafting_only_runs_during_an_active_phase() {
        let mut app = App::new();
        app.add_plugins((
            StatesPlugin,
            crate::state::plugin,
            crate::logistics::transport::plugin,
            plugin,
        ));
        let miner = app
            .world_mut()
            .spawn((
                Recipe::new(None, Stack::new(ItemKind::Ore, 1), 1),
                Outbox::new(100),
            ))
            .id();
        let ore_after_10_ticks = |app: &mut App| {
            let world = app.world_mut();
            world.run_schedule(StateTransition);
            for _ in 0..10 {
                world.run_schedule(FixedUpdate);
            }
            outbox_count(world, miner, ItemKind::Ore)
        };

        assert_eq!(ore_after_10_ticks(&mut app), 0, "main menu");

        app.insert_resource(NextState::Pending(GameState::Playing));
        assert_eq!(ore_after_10_ticks(&mut app), 0, "preparing");

        app.insert_resource(NextState::Pending(PhaseState::Active));
        assert_eq!(ore_after_10_ticks(&mut app), 10, "active");

        app.insert_resource(NextState::Pending(PhaseState::Preparing));
        assert_eq!(ore_after_10_ticks(&mut app), 10, "preparing again");
    }
}
