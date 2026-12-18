//! Moving items, once per fixed tick, in this order:
//!
//! 1. **emit**: every building empties its [`Outbox`] onto its flowing outgoing lines.
//! 2. **deliver**: every line hands what has arrived at its end to the [`Inbox`] there.
//! 3. **process**: buildings turn their inbox into their outbox. Here that is only
//!    mergers and splitters passing items through; crafting joins the same step
//!    (see [`LogisticsStep::Process`]).
//!
//! Lines carry [`Packet`]s (a counted stack plus the tick it was sent), not single
//! items, so the cost depends on how many packets move, not how many items.

use std::collections::VecDeque;

use bevy::prelude::*;

use crate::{
    logistics::{
        items::{Inbox, ItemKind, Outbox, Stack},
        lines::{ConveyorLine, IncomingLines, OutgoingLines},
    },
    state::GameState,
    towers::{merger::Merger, splitter::Splitter},
};

pub fn plugin(app: &mut App) {
    app.init_resource::<LogisticsTick>()
        .configure_sets(
            FixedUpdate,
            (LogisticsStep::Move, LogisticsStep::Process)
                .chain()
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(
            FixedUpdate,
            (
                (advance_tick, emit, deliver)
                    .chain()
                    .in_set(LogisticsStep::Move),
                pass_through.in_set(LogisticsStep::Process),
            ),
        );
}

/// The two halves of a logistics tick, in order.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogisticsStep {
    /// Outboxes onto lines, lines into inboxes.
    Move,
    /// Buildings work on what is in their inbox and fill their outbox.
    Process,
}

/// A line stops taking new items once this many are stuck at its end.
///
/// Items already on their way still arrive, so this bounds how much a blocked
/// line holds without ever limiting how fast a free-flowing line moves items.
pub const LINE_BACKLOG: u32 = 500;

/// Counts fixed ticks; packets remember the tick they were sent at.
#[derive(Resource, Default, Debug)]
pub struct LogisticsTick(pub u64);

/// Items that went onto a line together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet {
    /// Tick the packet left its source; it arrives `travel_ticks` later.
    pub sent: u64,
    pub stack: Stack,
}

/// What is currently on a line, oldest first. Lives next to its [`ConveyorLine`].
#[derive(Component, Default, Debug)]
pub struct LineItems {
    packets: VecDeque<Packet>,
}

impl LineItems {
    /// Puts a stack on the start of the line. Joins the last packet if it is the
    /// same kind and was sent this tick too.
    pub fn send(&mut self, now: u64, stack: Stack) {
        if stack.count == 0 {
            return;
        }
        if let Some(back) = self.packets.back_mut()
            && back.sent == now
            && back.stack.kind == stack.kind
        {
            back.stack.count += stack.count;
            return;
        }
        self.packets.push_back(Packet { sent: now, stack });
    }

    /// Items that reached the end but are not delivered yet.
    pub fn backlog(&self, now: u64, travel: u64) -> u32 {
        self.arrived(now, travel).map(|p| p.stack.count).sum()
    }

    /// Hands arrived packets to `inbox`, oldest first, as far as it takes them.
    ///
    /// Stops at the first packet that does not fully fit: what is left of it stays
    /// at the end of the line and everything behind it waits (back-pressure).
    /// Returns how many items went in.
    pub fn deliver_into(&mut self, now: u64, travel: u64, inbox: &mut Inbox) -> u32 {
        let mut delivered = 0;
        while let Some(front) = self.packets.front_mut() {
            if front.sent + travel > now {
                break;
            }
            let accepted = inbox.push(front.stack);
            delivered += accepted;
            front.stack.count -= accepted;
            if front.stack.count > 0 {
                break;
            }
            self.packets.pop_front();
        }
        delivered
    }

    pub fn packets(&self) -> impl Iterator<Item = &Packet> {
        self.packets.iter()
    }

    fn arrived(&self, now: u64, travel: u64) -> impl Iterator<Item = &Packet> {
        self.packets
            .iter()
            .take_while(move |p| p.sent + travel <= now)
    }
}

fn advance_tick(mut tick: ResMut<LogisticsTick>) {
    tick.0 += 1;
}

/// Empties each outbox, split evenly across those outgoing lines that are not backed up.
fn emit(
    tick: Res<LogisticsTick>,
    mut sources: Query<(&mut Outbox, &OutgoingLines)>,
    mut lines: Query<(&ConveyorLine, &mut LineItems)>,
) {
    let now = tick.0;
    for (mut outbox, outgoing) in &mut sources {
        let open: Vec<Entity> = outgoing
            .lines()
            .iter()
            .copied()
            .filter(|&line| {
                lines.get(line).is_ok_and(|(line, items)| {
                    items.backlog(now, line.travel_ticks()) < LINE_BACKLOG
                })
            })
            .collect();
        if open.is_empty() {
            continue;
        }

        let shares = outbox.split_evenly(open.len());
        for (line, stacks) in open.into_iter().zip(shares) {
            let Ok((_, mut items)) = lines.get_mut(line) else {
                continue;
            };
            for stack in stacks {
                items.send(now, stack);
            }
        }
    }
}

/// Lets every incoming line deliver into its building's inbox.
///
/// A different line goes first each tick, so when several lines compete for a
/// nearly full inbox (a merger) none of them is starved.
fn deliver(
    tick: Res<LogisticsTick>,
    mut targets: Query<(&mut Inbox, &IncomingLines)>,
    mut lines: Query<(&ConveyorLine, &mut LineItems)>,
) {
    let now = tick.0;
    for (mut inbox, incoming) in &mut targets {
        let incoming = incoming.lines();
        let first = now as usize % incoming.len().max(1);
        for i in 0..incoming.len() {
            let line = incoming[(first + i) % incoming.len()];
            if let Ok((line, mut items)) = lines.get_mut(line) {
                items.deliver_into(now, line.travel_ticks(), &mut inbox);
            }
        }
    }
}

/// Mergers and splitters don't make anything: whatever came in goes back out.
fn pass_through(
    mut junctions: Query<(&mut Inbox, &mut Outbox), Or<(With<Merger>, With<Splitter>)>>,
) {
    for (mut inbox, mut outbox) in &mut junctions {
        for &kind in ItemKind::ALL {
            let moved = inbox.take(kind, outbox.room());
            outbox.push(Stack::new(kind, moved));
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::{
        grid::{hex::Hex, hex_dir::HexDir},
        logistics::{lines::rebuild_lines, port_index},
        towers::ports::{PortDef, Ports},
    };

    const CONVEYOR: &[PortDef] = &[PortDef::belt(Hex::ZERO, 3), PortDef::belt(Hex::ZERO, 0)];
    const OUTPUT: &[PortDef] = &[PortDef::output(Hex::ZERO, 0)];
    const INPUT: &[PortDef] = &[PortDef::input(Hex::ZERO, 3)];

    /// A world with the port index and the transport systems, but no rendering or states.
    struct Sim {
        app: App,
        schedule: Schedule,
    }

    impl Sim {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins(port_index::plugin);
            app.init_resource::<LogisticsTick>();
            let mut schedule = Schedule::default();
            schedule.add_systems((advance_tick, emit, deliver, pass_through).chain());
            Self { app, schedule }
        }

        fn place(&mut self, defs: &[PortDef], q: i32, r: i32, extra: impl Bundle) -> Entity {
            let ports = Ports::from_defs(defs, Hex::new(q, r), HexDir(0));
            self.app.world_mut().spawn((ports, extra)).id()
        }

        fn connect(&mut self) {
            self.app.world_mut().run_system_once(rebuild_lines).unwrap();
        }

        fn ticks(&mut self, n: u64) {
            for _ in 0..n {
                self.schedule.run(self.app.world_mut());
            }
        }

        fn outbox(&mut self, entity: Entity) -> Mut<'_, Outbox> {
            self.app.world_mut().get_mut::<Outbox>(entity).unwrap()
        }

        fn inbox_count(&self, entity: Entity, kind: ItemKind) -> u32 {
            self.app
                .world()
                .get::<Inbox>(entity)
                .unwrap()
                .counts()
                .get(kind)
        }
    }

    #[test]
    fn items_arrive_after_crossing_every_piece() {
        let mut sim = Sim::new();
        let miner = sim.place(OUTPUT, -1, 0, Outbox::new(500));
        sim.place(CONVEYOR, 0, 0, ());
        sim.place(CONVEYOR, 1, 0, ());
        let turret = sim.place(INPUT, 2, 0, Inbox::new(500, ItemKind::ALL));
        sim.connect();

        sim.outbox(miner).push(Stack::new(ItemKind::Ore, 300));
        // Sent on tick 1, two pieces of travel: still on the belt just before arrival...
        sim.ticks(2 * TICKS);
        assert_eq!(sim.inbox_count(turret, ItemKind::Ore), 0);
        // ...and all 300 arrive together, in one tick.
        sim.ticks(1);
        assert_eq!(sim.inbox_count(turret, ItemKind::Ore), 300);
    }

    #[test]
    fn a_full_inbox_leaves_the_rest_waiting_on_the_line() {
        let mut sim = Sim::new();
        let miner = sim.place(OUTPUT, -1, 0, Outbox::new(500));
        sim.place(CONVEYOR, 0, 0, ());
        let turret = sim.place(INPUT, 1, 0, Inbox::new(100, ItemKind::ALL));
        sim.connect();

        sim.outbox(miner).push(Stack::new(ItemKind::Ore, 250));
        sim.ticks(TICKS + 1);
        assert_eq!(sim.inbox_count(turret, ItemKind::Ore), 100);

        // The turret uses 60; the next tick tops it back up from the waiting 150.
        sim.app
            .world_mut()
            .get_mut::<Inbox>(turret)
            .unwrap()
            .take(ItemKind::Ore, 60);
        sim.ticks(1);
        assert_eq!(sim.inbox_count(turret, ItemKind::Ore), 100);
    }

    #[test]
    fn touching_buildings_hand_over_in_the_same_tick() {
        let mut sim = Sim::new();
        let factory = sim.place(OUTPUT, 0, 0, Outbox::new(500));
        let turret = sim.place(INPUT, 1, 0, Inbox::new(500, ItemKind::ALL));
        sim.connect();

        sim.outbox(factory)
            .push(Stack::new(ItemKind::LightBullet, 40));
        sim.ticks(1);
        assert_eq!(sim.inbox_count(turret, ItemKind::LightBullet), 40);
    }

    #[test]
    fn a_blocked_line_stops_taking_items_from_its_source() {
        let mut sim = Sim::new();
        let miner = sim.place(OUTPUT, -1, 0, Outbox::new(2000));
        // Loose end: nothing ever takes items off this line.
        sim.place(CONVEYOR, 0, 0, ());
        sim.connect();

        sim.outbox(miner).push(Stack::new(ItemKind::Ore, 400));
        sim.ticks(TICKS + 1);
        // Now 400 wait at the end, under the limit, so another 400 are still sent...
        sim.outbox(miner).push(Stack::new(ItemKind::Ore, 400));
        sim.ticks(TICKS + 1);
        // ...but with 800 waiting the line is backed up and the outbox keeps the rest.
        sim.outbox(miner).push(Stack::new(ItemKind::Ore, 400));
        sim.ticks(1);
        assert_eq!(sim.outbox(miner).counts().get(ItemKind::Ore), 400);
    }

    #[test]
    fn splitter_passes_items_on_to_all_its_outputs() {
        let mut sim = Sim::new();
        let miner = sim.place(OUTPUT, -1, 0, Outbox::new(500));
        // Splitter at (0,0): input on edge 3 (from the miner), outputs on edges 0 and 1.
        sim.place(
            &[
                PortDef::input(Hex::ZERO, 3),
                PortDef::output(Hex::ZERO, 0),
                PortDef::output(Hex::ZERO, 1),
            ],
            0,
            0,
            Splitter,
        );
        let east = sim.place(INPUT, 1, 0, Inbox::new(500, ItemKind::ALL));
        // Hex (1,-1) is the edge-1 neighbour; its input faces back on edge 4.
        let north_east = sim.place(
            &[PortDef::input(Hex::ZERO, 4)],
            1,
            -1,
            Inbox::new(500, ItemKind::ALL),
        );
        sim.connect();

        sim.outbox(miner).push(Stack::new(ItemKind::Ore, 100));
        // Tick 1: miner → splitter inbox → splitter outbox. Tick 2: out to both sides.
        sim.ticks(2);
        assert_eq!(sim.inbox_count(east, ItemKind::Ore), 50);
        assert_eq!(sim.inbox_count(north_east, ItemKind::Ore), 50);
    }

    const TICKS: u64 = crate::logistics::lines::TICKS_PER_PIECE;
}
