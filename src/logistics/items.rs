//! Items and the per-building buffers they wait in.
//!
//! Items move in counted [`Stack`]s, never one by one: 500 bullets cost the same
//! to buffer or hand over as 1. Buffers only track how many of each kind they
//! hold, since order inside a building doesn't matter.

use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemKind {
    /// Raw resource, what a miner produces.
    Ore,
    /// Ammo made by the light bullet factory, used by turrets.
    LightBullet,
}

impl ItemKind {
    pub const ALL: &'static [ItemKind] = &[ItemKind::Ore, ItemKind::LightBullet];
    pub const COUNT: usize = Self::ALL.len();

    fn index(self) -> usize {
        self as usize
    }
}

/// Some number of items of one kind, moved together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub kind: ItemKind,
    pub count: u32,
}

impl Stack {
    pub fn new(kind: ItemKind, count: u32) -> Self {
        Self { kind, count }
    }
}

/// How many items of each kind are held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemCounts([u32; ItemKind::COUNT]);

impl ItemCounts {
    pub fn get(&self, kind: ItemKind) -> u32 {
        self.0[kind.index()]
    }

    pub fn total(&self) -> u32 {
        self.0.iter().sum()
    }

    fn add(&mut self, stack: Stack) {
        self.0[stack.kind.index()] += stack.count;
    }

    /// Removes up to `max` of `kind`; returns how many were removed.
    fn take(&mut self, kind: ItemKind, max: u32) -> u32 {
        let slot = &mut self.0[kind.index()];
        let taken = (*slot).min(max);
        *slot -= taken;
        taken
    }

    /// The non-empty stacks, in [`ItemKind::ALL`] order.
    pub fn stacks(&self) -> impl Iterator<Item = Stack> + '_ {
        ItemKind::ALL
            .iter()
            .map(|&kind| Stack::new(kind, self.get(kind)))
            .filter(|stack| stack.count > 0)
    }
}

/// Items that arrived at a building and wait to be used.
///
/// Deliveries only take what fits (see [`Inbox::push`]); the rest waits at the
/// end of its line (back-pressure).
#[derive(Component, Debug, Clone)]
pub struct Inbox {
    counts: ItemCounts,
    /// Total across all kinds.
    capacity: u32,
    accepts: &'static [ItemKind],
}

impl Inbox {
    pub fn new(capacity: u32, accepts: &'static [ItemKind]) -> Self {
        Self {
            counts: ItemCounts::default(),
            capacity,
            accepts,
        }
    }

    /// How many more of `kind` would fit right now.
    pub fn room_for(&self, kind: ItemKind) -> u32 {
        if self.accepts.contains(&kind) {
            self.capacity.saturating_sub(self.counts.total())
        } else {
            0
        }
    }

    /// Adds as much of the stack as fits; returns how many went in.
    pub fn push(&mut self, stack: Stack) -> u32 {
        let accepted = stack.count.min(self.room_for(stack.kind));
        self.counts.add(Stack::new(stack.kind, accepted));
        accepted
    }

    /// Removes up to `max` of `kind`; returns how many were removed.
    pub fn take(&mut self, kind: ItemKind, max: u32) -> u32 {
        self.counts.take(kind, max)
    }

    pub fn counts(&self) -> &ItemCounts {
        &self.counts
    }
}

/// Items a building made (or passes through) that wait to leave through an output port.
///
/// Production pushes in; the emit system takes them out onto lines.
#[derive(Component, Debug, Clone)]
pub struct Outbox {
    counts: ItemCounts,
    /// Total across all kinds.
    capacity: u32,
    /// Output port to try first next time, so buildings with several outputs alternate.
    pub next_port: usize,
}

impl Outbox {
    pub fn new(capacity: u32) -> Self {
        Self {
            counts: ItemCounts::default(),
            capacity,
            next_port: 0,
        }
    }

    /// How many more items fit right now. Production stops at 0.
    pub fn room(&self) -> u32 {
        self.capacity.saturating_sub(self.counts.total())
    }

    /// Adds as much of the stack as fits; returns how many went in.
    pub fn push(&mut self, stack: Stack) -> u32 {
        let accepted = stack.count.min(self.room());
        self.counts.add(Stack::new(stack.kind, accepted));
        accepted
    }

    /// Removes up to `max` of `kind`; returns how many were removed.
    pub fn take(&mut self, kind: ItemKind, max: u32) -> u32 {
        self.counts.take(kind, max)
    }

    pub fn counts(&self) -> &ItemCounts {
        &self.counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inbox_takes_only_accepted_kinds_and_what_fits() {
        let mut inbox = Inbox::new(100, &[ItemKind::LightBullet]);
        assert_eq!(inbox.push(Stack::new(ItemKind::Ore, 10)), 0);
        assert_eq!(inbox.push(Stack::new(ItemKind::LightBullet, 70)), 70);
        // Only 30 of the next 50 fit; the other 20 stay where they were.
        assert_eq!(inbox.push(Stack::new(ItemKind::LightBullet, 50)), 30);
        assert_eq!(inbox.room_for(ItemKind::LightBullet), 0);

        assert_eq!(inbox.take(ItemKind::LightBullet, 40), 40);
        assert_eq!(inbox.counts().get(ItemKind::LightBullet), 60);
        assert_eq!(inbox.room_for(ItemKind::LightBullet), 40);
    }

    #[test]
    fn outbox_capacity_is_shared_across_kinds() {
        let mut outbox = Outbox::new(10);
        assert_eq!(outbox.push(Stack::new(ItemKind::Ore, 6)), 6);
        assert_eq!(outbox.push(Stack::new(ItemKind::LightBullet, 6)), 4);
        assert_eq!(outbox.room(), 0);

        let stacks: Vec<_> = outbox.counts().stacks().collect();
        assert_eq!(
            stacks,
            [
                Stack::new(ItemKind::Ore, 6),
                Stack::new(ItemKind::LightBullet, 4)
            ]
        );
        // Taking more than is there just takes what there is.
        assert_eq!(outbox.take(ItemKind::Ore, 100), 6);
        assert_eq!(outbox.room(), 6);
    }
}
