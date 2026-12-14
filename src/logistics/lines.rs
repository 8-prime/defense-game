//! Conveyor lines: maximal chains of conveyor pieces between two non-conveyor ends,
//! plus zero-length lines where a building output touches a building input directly.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use crate::{
    logistics::{
        port_index::{PortIndex, PortRef},
        transport::LineItems,
    },
    state::GameState,
    towers::ports::{PortKind, Ports},
};

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        rebuild_lines
            .run_if(in_state(GameState::Playing))
            .run_if(resource_changed::<PortIndex>),
    );
}

/// What a line ends in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnd {
    /// A building port (never a belt: walks continue through belts).
    Port(PortRef),
    /// Nothing is attached to the last piece's open end.
    Loose,
}

impl LineEnd {
    fn kind(&self) -> Option<PortKind> {
        match self {
            LineEnd::Port(port) => Some(port.kind),
            LineEnd::Loose => None,
        }
    }
}

/// How long an item takes to cross one conveyor piece, in fixed ticks (64 per second).
pub const TICKS_PER_PIECE: u64 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineState {
    /// One end is an output: items flow from `start` to `end`.
    Flowing,
    /// No output at either end (or a closed loop of belts): nothing to carry.
    Idle,
    /// Outputs at both ends push against each other.
    Conflict,
}

/// One conveyor line. Lives on its own entity.
///
/// When [`LineState::Flowing`], `start` is the output feeding the line and `pieces`
/// are ordered from `start` to `end`. Otherwise the order carries no meaning.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[require(LineItems)]
pub struct ConveyorLine {
    pub pieces: Vec<Entity>,
    pub start: LineEnd,
    pub end: LineEnd,
    pub state: LineState,
}

impl ConveyorLine {
    /// Ticks from being sent at `start` to arriving at `end`. Zero for a direct line.
    pub fn travel_ticks(&self) -> u64 {
        self.pieces.len() as u64 * TICKS_PER_PIECE
    }

    /// Picks the state from the two ends and orders the line so items flow `start` → `end`.
    fn oriented(mut pieces: Vec<Entity>, start: LineEnd, end: LineEnd) -> Self {
        let (start, end, state) = match (start.kind(), end.kind()) {
            (Some(PortKind::Out), Some(PortKind::Out)) => (start, end, LineState::Conflict),
            (Some(PortKind::Out), _) => (start, end, LineState::Flowing),
            (_, Some(PortKind::Out)) => {
                pieces.reverse();
                (end, start, LineState::Flowing)
            }
            _ => (start, end, LineState::Idle),
        };
        Self {
            pieces,
            start,
            end,
            state,
        }
    }
}

/// On each conveyor piece: the line it currently belongs to.
#[derive(Component, Debug)]
#[relationship(relationship_target = LinePieces)]
pub struct InLine(pub Entity);

/// On each line: its pieces (unordered; see [`ConveyorLine::pieces`] for the flow order).
/// Kept in sync by Bevy from [`InLine`].
#[derive(Component, Debug)]
#[relationship_target(relationship = InLine)]
pub struct LinePieces(Vec<Entity>);

/// On a flowing line: the building whose output feeds it.
#[derive(Component, Debug)]
#[relationship(relationship_target = OutgoingLines)]
pub struct LineFrom(pub Entity);

/// On a building: the flowing lines its outputs feed. Kept in sync from [`LineFrom`].
#[derive(Component, Debug)]
#[relationship_target(relationship = LineFrom)]
pub struct OutgoingLines(Vec<Entity>);

impl OutgoingLines {
    pub fn lines(&self) -> &[Entity] {
        &self.0
    }
}

/// On a flowing line: the building whose input it delivers into.
#[derive(Component, Debug)]
#[relationship(relationship_target = IncomingLines)]
pub struct LineTo(pub Entity);

/// On a building: the flowing lines delivering into its inputs. Kept in sync from [`LineTo`].
#[derive(Component, Debug)]
#[relationship_target(relationship = LineTo)]
pub struct IncomingLines(Vec<Entity>);

impl IncomingLines {
    pub fn lines(&self) -> &[Entity] {
        &self.0
    }
}

/// Rebuilds every line whenever a port was placed or removed.
///
/// A full rebuild only happens on placement/removal and is linear in the number of
/// ports, so it stays cheap; it can be narrowed to the touched lines later if needed.
pub(super) fn rebuild_lines(
    mut commands: Commands,
    index: Res<PortIndex>,
    ports: Query<(Entity, &Ports)>,
    old_lines: Query<Entity, With<ConveyorLine>>,
) {
    for line in &old_lines {
        commands.entity(line).despawn();
    }

    let all: HashMap<Entity, &Ports> = ports.iter().collect();
    let lines = build_lines(&index, &all);
    debug!("rebuilt {} conveyor lines", lines.len());

    for line in lines {
        let pieces = line.pieces.clone();
        let (start, end, state) = (line.start, line.end, line.state);
        let mut spawned = commands.spawn((line, DespawnOnExit(GameState::Playing)));
        // Only flowing lines move items, so only they are hooked up to buildings.
        if state == LineState::Flowing {
            if let LineEnd::Port(source) = start {
                spawned.insert(LineFrom(source.entity));
            }
            if let LineEnd::Port(target) = end {
                spawned.insert(LineTo(target.entity));
            }
        }
        let id = spawned.id();
        for piece in pieces {
            commands.entity(piece).insert(InLine(id));
        }
    }
}

/// A conveyor piece is an entity whose ports are exactly two belt ends.
fn is_piece(ports: &Ports) -> bool {
    ports.0.len() == 2 && ports.0.iter().all(|p| p.kind == PortKind::Belt)
}

enum Walk {
    End(LineEnd),
    /// Came back around to the piece the walk started from.
    Looped,
}

/// Follows belts out of `start` through its port `exit`, pushing every piece passed
/// (not including `start`) onto `pieces`, until something that is not a belt.
fn walk(
    index: &PortIndex,
    all: &HashMap<Entity, &Ports>,
    start: Entity,
    exit: usize,
    pieces: &mut Vec<Entity>,
) -> Walk {
    let (mut current, mut exit) = (start, exit);
    // Facing belt ends pair up one-to-one, so a walk can only cycle back to `start`.
    // The bound is just a guard against that assumption ever breaking.
    for _ in 0..=all.len() {
        let port = &all[&current].0[exit];
        let Some(partner) = index.partner(port) else {
            return Walk::End(LineEnd::Loose);
        };
        if partner.kind != PortKind::Belt {
            return Walk::End(LineEnd::Port(partner));
        }
        if partner.entity == start {
            return Walk::Looped;
        }
        if !all.get(&partner.entity).is_some_and(|p| is_piece(p)) {
            return Walk::End(LineEnd::Loose);
        }
        pieces.push(partner.entity);
        current = partner.entity;
        // Leave the next piece through its other end.
        exit = 1 - partner.index;
    }
    Walk::Looped
}

/// Computes every line from the current ports. Pure, so it can be tested without a world.
pub fn build_lines(index: &PortIndex, all: &HashMap<Entity, &Ports>) -> Vec<ConveyorLine> {
    let mut lines = Vec::new();
    let mut visited = HashSet::new();

    // Belt lines: start anywhere on an unvisited piece and walk out of both ends.
    for (&entity, ports) in all {
        if !is_piece(ports) || visited.contains(&entity) {
            continue;
        }

        let mut ahead = Vec::new();
        let line = match walk(index, all, entity, 1, &mut ahead) {
            Walk::Looped => {
                let mut pieces = vec![entity];
                pieces.extend(ahead);
                ConveyorLine::oriented(pieces, LineEnd::Loose, LineEnd::Loose)
            }
            Walk::End(end) => {
                let mut behind = Vec::new();
                let start = match walk(index, all, entity, 0, &mut behind) {
                    Walk::End(start) => start,
                    // Cannot happen when the other direction ended; treat it as open.
                    Walk::Looped => LineEnd::Loose,
                };
                behind.reverse();
                behind.push(entity);
                behind.extend(ahead);
                ConveyorLine::oriented(behind, start, end)
            }
        };

        visited.extend(line.pieces.iter().copied());
        lines.push(line);
    }

    // Direct lines: a building output touching a building input, no belts in between.
    for (&entity, ports) in all {
        if is_piece(ports) {
            continue;
        }
        for (index_in_ports, port) in ports.0.iter().enumerate() {
            if port.kind != PortKind::Out {
                continue;
            }
            let Some(partner) = index.partner(port) else {
                continue;
            };
            if partner.kind == PortKind::In {
                let source = PortRef {
                    entity,
                    index: index_in_ports,
                    kind: PortKind::Out,
                };
                lines.push(ConveyorLine::oriented(
                    Vec::new(),
                    LineEnd::Port(source),
                    LineEnd::Port(partner),
                ));
            }
        }
    }

    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        grid::{hex::Hex, hex_dir::HexDir},
        towers::ports::PortDef,
    };

    const CONVEYOR: &[PortDef] = &[PortDef::belt(Hex::ZERO, 3), PortDef::belt(Hex::ZERO, 0)];
    const OUTPUT: &[PortDef] = &[PortDef::output(Hex::ZERO, 0)];
    const INPUT: &[PortDef] = &[PortDef::input(Hex::ZERO, 3)];

    /// A tiny layout: entities with placed ports, indexed like the game does.
    #[derive(Default)]
    struct Layout {
        index: PortIndex,
        ports: HashMap<Entity, Ports>,
    }

    impl Layout {
        fn place(&mut self, defs: &[PortDef], q: i32, r: i32, angle: u8) -> Entity {
            let entity = Entity::from_raw_u32(self.ports.len() as u32 + 1).unwrap();
            let ports = Ports::from_defs(defs, Hex::new(q, r), HexDir(angle));
            self.index.insert(entity, &ports);
            self.ports.insert(entity, ports);
            entity
        }

        fn lines(&self) -> Vec<ConveyorLine> {
            let all = self.ports.iter().map(|(e, p)| (*e, p)).collect();
            build_lines(&self.index, &all)
        }
    }

    fn port_entity(end: LineEnd) -> Option<Entity> {
        match end {
            LineEnd::Port(port) => Some(port.entity),
            LineEnd::Loose => None,
        }
    }

    #[test]
    fn output_belts_input_is_one_flowing_line_in_order() {
        let mut layout = Layout::default();
        let miner = layout.place(OUTPUT, -1, 0, 0);
        let a = layout.place(CONVEYOR, 0, 0, 0);
        let b = layout.place(CONVEYOR, 1, 0, 0);
        let c = layout.place(CONVEYOR, 2, 0, 0);
        let turret = layout.place(INPUT, 3, 0, 0);

        let lines = layout.lines();
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        assert_eq!(line.state, LineState::Flowing);
        assert_eq!(line.pieces, vec![a, b, c]);
        assert_eq!(port_entity(line.start), Some(miner));
        assert_eq!(port_entity(line.end), Some(turret));
    }

    #[test]
    fn line_is_reversed_when_the_output_is_at_the_far_end() {
        let mut layout = Layout::default();
        let turret = layout.place(INPUT, -1, 0, 3); // input now faces +X
        let a = layout.place(CONVEYOR, 0, 0, 0);
        let b = layout.place(CONVEYOR, 1, 0, 0);
        let miner = layout.place(OUTPUT, 2, 0, 3); // output now faces -X

        let line = &layout.lines()[0];
        assert_eq!(line.state, LineState::Flowing);
        assert_eq!(line.pieces, vec![b, a]);
        assert_eq!(port_entity(line.start), Some(miner));
        assert_eq!(port_entity(line.end), Some(turret));
    }

    #[test]
    fn loose_end_still_flows_but_two_outputs_conflict() {
        let mut layout = Layout::default();
        layout.place(OUTPUT, -1, 0, 0);
        layout.place(CONVEYOR, 0, 0, 0);
        let line = &layout.lines()[0];
        assert_eq!(line.state, LineState::Flowing);
        assert_eq!(line.end, LineEnd::Loose);

        layout.place(OUTPUT, 1, 0, 3);
        assert_eq!(layout.lines()[0].state, LineState::Conflict);
    }

    #[test]
    fn belts_without_an_output_are_idle() {
        let mut layout = Layout::default();
        layout.place(CONVEYOR, 0, 0, 0);
        layout.place(CONVEYOR, 1, 0, 0);
        layout.place(INPUT, 2, 0, 0);

        let lines = layout.lines();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].state, LineState::Idle);
        assert_eq!(lines[0].pieces.len(), 2);
    }

    #[test]
    fn a_gap_splits_belts_into_two_lines() {
        let mut layout = Layout::default();
        layout.place(OUTPUT, -1, 0, 0);
        layout.place(CONVEYOR, 0, 0, 0);
        // (1, 0) left empty.
        layout.place(CONVEYOR, 2, 0, 0);
        layout.place(INPUT, 3, 0, 0);

        let mut states: Vec<_> = layout.lines().iter().map(|l| l.state).collect();
        states.sort_by_key(|s| *s as u8);
        assert_eq!(states, vec![LineState::Flowing, LineState::Idle]);
    }

    #[test]
    fn touching_output_and_input_form_a_zero_length_line() {
        let mut layout = Layout::default();
        let factory = layout.place(OUTPUT, 0, 0, 0);
        let turret = layout.place(INPUT, 1, 0, 0);

        let lines = layout.lines();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].pieces.is_empty());
        assert_eq!(lines[0].state, LineState::Flowing);
        assert_eq!(port_entity(lines[0].start), Some(factory));
        assert_eq!(port_entity(lines[0].end), Some(turret));
    }

    #[test]
    fn rebuilding_in_one_frame_keeps_the_new_line_on_pieces() {
        // Despawning a line makes Bevy queue `remove::<InLine>` on its pieces. That must
        // run before the new `InLine` is inserted, or pieces would end up without a line.
        let mut world = World::new();
        let piece = world.spawn_empty().id();
        let old = world.spawn_empty().id();
        world.entity_mut(piece).insert(InLine(old));

        let new = world.spawn_empty().id();
        let mut commands = world.commands();
        commands.entity(old).despawn();
        commands.entity(piece).insert(InLine(new));
        world.flush();

        assert_eq!(world.get::<InLine>(piece).map(|l| l.0), Some(new));
        assert_eq!(
            world.get::<LinePieces>(new).map(|p| p.0.clone()),
            Some(vec![piece])
        );
    }
}
