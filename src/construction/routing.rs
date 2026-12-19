//! Lays conveyors as routes instead of one piece at a time.
//!
//! With the conveyor picked, the first press starts a route. It then follows the
//! cursor until the next press builds it. Presses with Shift held pin corners, so
//! the player decides where the route runs.
//!
//! Both ends of a route can be a free hex or a building. Buildings are entered
//! through the port with the shortest route, and a route starting or ending on a
//! free hex turns towards a port that already faces that hex.

use bevy::{ecs::system::SystemParam, prelude::*};

use crate::{
    construction::placement::{ActivePlacement, PlacementState},
    currency::Currency,
    grid::{Grid, hex::Hex, hex_dir::HexDir, hex_layout::HexLayout},
    input::{CursorHex, WorldPress, update_cursor_hex},
    logistics::{
        lines::{ConveyorLine, InLine, LineEnd, LineState},
        port_index::{PortIndex, PortRef},
    },
    state::InteractionMode,
    towers::{
        self, TowerAssets,
        conveyor::ConveyorPiece,
        ports::{PortKind, Ports},
        tower_type::TowerType,
    },
};

pub fn plugin(app: &mut App) {
    app.add_observer(lay_on_press.run_if(in_state(InteractionMode::Placing)));
    app.add_systems(
        Update,
        draw_route_preview
            .after(update_cursor_hex)
            .run_if(in_state(InteractionMode::Placing)),
    );
}

#[derive(Clone, Copy, Debug)]
struct ConveyorPlacement {
    hex: Hex,
    piece: ConveyorPiece,
    angle: HexDir,
}

fn cost(pieces: &[ConveyorPlacement]) -> u64 {
    pieces.len() as u64 * TowerType::Conveyor.define().price
}

/// What an open end of a route attaches to.
#[derive(Clone, Copy, Debug)]
struct Connection {
    entity: Entity,
    kind: PortKind,
    /// From the route's outermost hex towards the port.
    dir: HexDir,
}

/// Where a route can start or end: its outermost conveyor and, when the player
/// pointed at a building, the port that conveyor has to face.
#[derive(Clone, Copy, Debug)]
struct Anchor {
    hex: Hex,
    connection: Option<Connection>,
}

/// Plans routes over the current grid.
#[derive(SystemParam)]
struct Router<'w, 's> {
    grid: Res<'w, Grid>,
    index: Res<'w, PortIndex>,
    ports: Query<'w, 's, &'static Ports>,
    pieces: Query<'w, 's, &'static InLine>,
    lines: Query<'w, 's, &'static ConveyorLine>,
}

impl Router<'_, '_> {
    /// Every way to start or end a route at `hex`. Empty when that is impossible.
    fn anchors(&self, hex: Hex) -> Vec<Anchor> {
        if self.grid.is_free(hex) {
            return vec![Anchor {
                hex,
                connection: None,
            }];
        }
        let Some(&entity) = self.grid.occupant.get(&hex) else {
            return Vec::new();
        };
        let Ok(ports) = self.ports.get(entity) else {
            return Vec::new();
        };
        ports
            .0
            .iter()
            .filter(|port| self.grid.is_free(port.facing()))
            .map(|port| Anchor {
                hex: port.facing(),
                connection: Some(Connection {
                    entity,
                    kind: self.role(entity, port.kind),
                    dir: port.edge.opposite(),
                }),
            })
            .collect()
    }

    /// Belts have no direction, but one that is already fed acts as an output, and
    /// one that already leads into a building acts as an input.
    fn role(&self, entity: Entity, kind: PortKind) -> PortKind {
        if kind != PortKind::Belt {
            return kind;
        }
        let Ok(line) = self
            .pieces
            .get(entity)
            .and_then(|piece| self.lines.get(piece.0))
        else {
            return kind;
        };
        let leads_into_building = [line.start, line.end]
            .iter()
            .any(|end| matches!(end, LineEnd::Port(port) if port.kind == PortKind::In));
        match line.state {
            LineState::Flowing | LineState::Conflict => PortKind::Out,
            LineState::Idle if leads_into_building => PortKind::In,
            LineState::Idle => kind,
        }
    }

    /// Whether the buildings on both hexes already pass items to each other directly.
    fn already_connected(&self, a: Hex, b: Hex) -> bool {
        let (Some(a), Some(b)) = (self.grid.occupant.get(&a), self.grid.occupant.get(&b)) else {
            return false;
        };
        self.ports.get(*a).is_ok_and(|ports| {
            ports.0.iter().any(|port| {
                self.index.partner(port).is_some_and(|partner: PortRef| {
                    partner.entity == *b && port.kind.connects_to(partner.kind)
                })
            })
        })
    }

    /// The conveyors of a route from `route[0]` through the other, pinned hexes of
    /// `route` to `goal`. `angle` only matters for a single conveyor on its own.
    fn plan(&self, route: &[Hex], goal: Hex, angle: HexDir) -> Option<Vec<ConveyorPlacement>> {
        let (&start, corners) = route.split_first()?;

        if start == goal && corners.is_empty() {
            return self.grid.is_free(start).then(|| {
                vec![ConveyorPlacement {
                    hex: start,
                    piece: ConveyorPiece::Straight,
                    angle,
                }]
            });
        }

        let start_building = self.grid.occupant.get(&start);
        if start_building.is_some() && start_building == self.grid.occupant.get(&goal)
            || self.already_connected(start, goal)
        {
            return None;
        }

        // Closest pairs first. No path is shorter than the distance, so the search can
        // stop as soon as the remaining pairs can't beat the best path.
        let goals = self.anchors(goal);
        let mut pairs = self
            .anchors(start)
            .into_iter()
            .flat_map(|from| goals.iter().map(move |&to| (from, to)))
            .filter(|(from, to)| match (from.connection, to.connection) {
                (Some(a), Some(b)) => a.kind.connects_to(b.kind),
                _ => true,
            })
            .map(|(from, to)| (shortest_length(from.hex, corners, to.hex), from, to))
            .collect::<Vec<_>>();
        pairs.sort_by_key(|(length, ..)| *length);

        let mut best: Option<(Vec<Hex>, Anchor, Anchor)> = None;
        for (length, from, to) in pairs {
            if best.as_ref().is_some_and(|(path, ..)| path.len() <= length) {
                break;
            }
            if let Some(path) = self.path(from.hex, corners, to.hex)
                && best
                    .as_ref()
                    .is_none_or(|(shortest, ..)| path.len() < shortest.len())
            {
                best = Some((path, from, to));
            }
        }
        let (path, from, to) = best?;
        self.pieces(&path, from.connection, to.connection)
    }

    /// The hexes from `from` through `corners` to `to`, never using a hex twice.
    fn path(&self, from: Hex, corners: &[Hex], to: Hex) -> Option<Vec<Hex>> {
        let mut path = vec![from];
        let stops = corners.iter().copied().chain([to]).collect::<Vec<_>>();

        for (index, &stop) in stops.iter().enumerate() {
            let last = *path.last()?;
            if stop == last {
                continue;
            }
            if path.contains(&stop) {
                return None;
            }
            // Later corners are kept clear too, so no part runs over them early.
            let avoid = [&path[..], &stops[index + 1..]].concat();
            let part = self.grid.conveyor_path(last, stop, &avoid)?;
            path.extend_from_slice(&part[1..]);
        }
        Some(path)
    }

    /// Picks the conveyor for every hex of `path`. Ends without a given connection
    /// turn towards a port facing them, or else run straight into a loose end.
    fn pieces(
        &self,
        path: &[Hex],
        from: Option<Connection>,
        to: Option<Connection>,
    ) -> Option<Vec<ConveyorPlacement>> {
        let (&first, &last) = (path.first()?, path.last()?);

        let onwards = match path.get(1) {
            Some(&next) => direction(first, next)?,
            None => to?.dir,
        };
        let from = from.or_else(|| self.facing_port(first, onwards, to));
        let back = from.map_or(onwards.opposite(), |from| from.dir);

        let inwards = match path.len() {
            1 => back,
            length => direction(last, path[length - 2])?,
        };
        let to = to.or_else(|| self.facing_port(last, inwards, from));
        let front = to.map_or(inwards.opposite(), |to| to.dir);

        path.iter()
            .enumerate()
            .map(|(index, &hex)| {
                let a = match index {
                    0 => back,
                    _ => direction(hex, path[index - 1])?,
                };
                let b = match path.get(index + 1) {
                    Some(&next) => direction(hex, next)?,
                    None => front,
                };
                let (piece, angle) = ConveyorPiece::for_directions(a, b)?;
                Some(ConveyorPlacement { hex, piece, angle })
            })
            .collect()
    }

    /// A port next to `hex` that opens into it and fits the `other` end of the route.
    /// The direction `taken` is where the route itself leaves `hex`. Going straight on
    /// is preferred over a turn.
    fn facing_port(
        &self,
        hex: Hex,
        taken: HexDir,
        other: Option<Connection>,
    ) -> Option<Connection> {
        std::iter::once(taken.opposite())
            .chain(HexDir::ALL)
            .filter(|&dir| dir != taken)
            .filter_map(|dir| {
                let port = self.index.get(hex + dir.offset(), dir.opposite())?;
                Some(Connection {
                    entity: port.entity,
                    kind: self.role(port.entity, port.kind),
                    dir,
                })
            })
            .find(|port| {
                other.is_none_or(|other| {
                    other.entity != port.entity && other.kind.connects_to(port.kind)
                })
            })
    }
}

fn direction(from: Hex, to: Hex) -> Option<HexDir> {
    HexDir::ALL
        .into_iter()
        .find(|dir| from + dir.offset() == to)
}

/// How many hexes a route through `corners` needs with nothing in its way.
fn shortest_length(from: Hex, corners: &[Hex], to: Hex) -> usize {
    let mut last = from;
    let mut length = 1;
    for &stop in corners.iter().chain([&to]) {
        length += last.distance(stop) as usize;
        last = stop;
    }
    length
}

fn laying(placement: &PlacementState) -> Option<&ActivePlacement> {
    placement
        .active
        .as_ref()
        .filter(|active| active.tower_type == TowerType::Conveyor)
}

fn lay_on_press(
    press: On<WorldPress>,
    mut commands: Commands,
    mut placement: ResMut<PlacementState>,
    router: Router,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut currency: ResMut<Currency>,
    assets: Res<TowerAssets>,
    layout: Res<HexLayout>,
    mut mode: ResMut<NextState<InteractionMode>>,
) {
    let Some(active) = placement
        .active
        .as_mut()
        .filter(|active| active.tower_type == TowerType::Conveyor)
    else {
        return;
    };

    if active.route.is_empty() {
        if !router.anchors(press.hex).is_empty() {
            active.route.push(press.hex);
        }
        return;
    }

    // Blocked: keep the route so the player can pick another spot.
    let Some(pieces) = router.plan(&active.route, press.hex, active.angle) else {
        return;
    };

    // Buildings can only be ends, so there Shift changes nothing.
    let shift = keyboard.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if shift && router.grid.is_free(press.hex) {
        if active.route.last() != Some(&press.hex) {
            active.route.push(press.hex);
        }
        return;
    }

    if !currency.try_spend(cost(&pieces)) {
        return;
    }
    for placed in pieces {
        towers::spawn_conveyor(
            &mut commands,
            placed.piece,
            placed.hex,
            placed.angle,
            &layout,
            &assets,
        );
    }
    mode.set(InteractionMode::Normal);
}

const PREVIEW_HEIGHT: f32 = 0.7;
const CORNER_RADIUS: f32 = 0.2;
const VALID_COLOR: Color = Color::srgb(0.35, 1.0, 0.55);
const INVALID_COLOR: Color = Color::srgb(1.0, 0.25, 0.2);

/// Draws the belt of every conveyor the next press would build, up to the edges it
/// connects, and a ball on each hex the player has fixed.
fn draw_route_preview(
    placement: Res<PlacementState>,
    router: Router,
    cursor: Res<CursorHex>,
    layout: Res<HexLayout>,
    currency: Res<Currency>,
    mut gizmos: Gizmos,
) {
    let Some(active) = laying(&placement).filter(|active| !active.route.is_empty()) else {
        return;
    };
    let plan = cursor
        .0
        .and_then(|goal| router.plan(&active.route, goal, active.angle));
    let color = match &plan {
        Some(pieces) if cost(pieces) <= currency.0 => VALID_COLOR,
        _ => INVALID_COLOR,
    };

    for &hex in &active.route {
        let center = layout.hex_to_world(hex).with_y(PREVIEW_HEIGHT);
        gizmos.sphere(Isometry3d::from_translation(center), CORNER_RADIUS, color);
    }

    if let Some(pieces) = plan {
        for placed in pieces {
            let ports = Ports::from_defs(placed.piece.ports(), placed.hex, placed.angle);
            let center = layout.hex_to_world(placed.hex);
            for port in ports.0 {
                let edge = layout.edge_midpoint(placed.hex, port.edge);
                gizmos.line(
                    center.with_y(PREVIEW_HEIGHT),
                    edge.with_y(PREVIEW_HEIGHT),
                    color,
                );
            }
        }
    } else if let Some(goal) = cursor.0 {
        let corners = layout.corners(goal, 0.08);
        gizmos.linestrip(corners.into_iter().chain([corners[0]]), color);
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::{
        grid::{
            Terrain,
            footprint::{self, Footprint},
        },
        logistics::port_index,
        towers::ports::PortDef,
    };

    /// A world with these single-hex buildings on it.
    fn world(buildings: &[(Hex, &[PortDef])]) -> World {
        let mut app = App::new();
        app.insert_resource(Grid {
            radius: 8,
            terrain: Hex::ZERO
                .range(8)
                .map(|hex| (hex, Terrain::Buildable))
                .collect(),
            ..default()
        });
        footprint::plugin(&mut app);
        port_index::plugin(&mut app);
        let mut world = std::mem::take(app.world_mut());
        for &(hex, ports) in buildings {
            world.spawn((
                Footprint(vec![hex]),
                Ports::from_defs(ports, hex, HexDir(0)),
            ));
        }
        world
    }

    fn plan(world: &mut World, route: &[Hex], goal: Hex) -> Option<Vec<ConveyorPlacement>> {
        let route = route.to_vec();
        world
            .run_system_once(move |router: Router| router.plan(&route, goal, HexDir(1)))
            .unwrap()
    }

    fn hexes(pieces: &[ConveyorPlacement]) -> Vec<Hex> {
        pieces.iter().map(|placed| placed.hex).collect()
    }

    /// Whether `placed` has an end on the edge towards `neighbor`.
    fn faces(placed: &ConveyorPlacement, neighbor: Hex) -> bool {
        Ports::from_defs(placed.piece.ports(), placed.hex, placed.angle)
            .0
            .iter()
            .any(|port| port.facing() == neighbor)
    }

    fn assert_connected(pieces: &[ConveyorPlacement]) {
        for pair in pieces.windows(2) {
            assert!(faces(&pair[0], pair[1].hex) && faces(&pair[1], pair[0].hex));
        }
    }

    #[test]
    fn a_route_on_one_hex_is_a_single_conveyor_at_the_chosen_angle() {
        let pieces = plan(&mut world(&[]), &[Hex::ZERO], Hex::ZERO).unwrap();
        assert_eq!(pieces.len(), 1);
        assert_eq!(
            (pieces[0].piece, pieces[0].angle),
            (ConveyorPiece::Straight, HexDir(1))
        );
    }

    #[test]
    fn pinned_corners_decide_where_the_route_runs() {
        let mut world = world(&[]);
        let (start, corner, goal) = (Hex::ZERO, Hex::new(0, 3), Hex::new(4, 0));

        let direct = plan(&mut world, &[start], goal).unwrap();
        assert_eq!(direct.len(), 5);
        assert!(!hexes(&direct).contains(&corner));

        let bent = plan(&mut world, &[start, corner], goal).unwrap();
        assert!(hexes(&bent).contains(&corner));
        assert_connected(&bent);

        // Finishing on the last corner adds nothing, going back over the start is refused.
        let finished = plan(&mut world, &[start, corner], corner).unwrap();
        assert_eq!(finished.len(), 4);
        assert!(plan(&mut world, &[start, corner], start).is_none());
    }

    #[test]
    fn loose_ends_turn_towards_ports_facing_them() {
        // The source opens into the start from the side, the sink into the end.
        let source = Hex::new(0, -1);
        let sink = Hex::new(4, -1);
        let mut world = world(&[
            (source, &[PortDef::output(Hex::ZERO, 5)]),
            (sink, &[PortDef::input(Hex::ZERO, 4)]),
        ]);

        let pieces = plan(&mut world, &[Hex::ZERO], Hex::new(3, 0)).unwrap();
        assert_connected(&pieces);
        assert!(faces(&pieces[0], source));
        assert!(faces(pieces.last().unwrap(), sink));
    }

    #[test]
    fn an_end_ignores_ports_that_would_push_against_the_start() {
        let source = Hex::new(-1, 0);
        let other_source = Hex::new(4, 0);
        let mut world = world(&[
            (source, &[PortDef::output(Hex::ZERO, 0)]),
            (other_source, &[PortDef::output(Hex::ZERO, 2)]),
        ]);

        let goal = other_source + HexDir(2).offset();
        let pieces = plan(&mut world, &[source], goal).unwrap();
        assert!(!faces(pieces.last().unwrap(), other_source));
    }

    #[test]
    fn buildings_are_connected_through_their_closest_fitting_ports() {
        let (from, to) = (Hex::ZERO, Hex::new(4, 0));
        let mut world = world(&[
            (
                from,
                &[PortDef::input(Hex::ZERO, 0), PortDef::output(Hex::ZERO, 1)],
            ),
            (
                to,
                &[PortDef::output(Hex::ZERO, 3), PortDef::input(Hex::ZERO, 2)],
            ),
        ]);

        // Input to output is shortest: straight across.
        let pieces = plan(&mut world, &[from], to).unwrap();
        assert_eq!(pieces.len(), 3);
        assert_connected(&pieces);
        assert!(faces(&pieces[0], from) && faces(&pieces[2], to));

        // With a conveyor in between, the other pair is used.
        world.spawn(Footprint(vec![Hex::new(1, 0)]));
        let pieces = plan(&mut world, &[from], to).unwrap();
        assert_eq!(pieces[0].hex, from + HexDir(1).offset());
        assert_connected(&pieces);

        assert!(plan(&mut world, &[from], from).is_none());
    }

    #[test]
    fn touching_buildings_and_blocked_goals_have_no_route() {
        let (from, to) = (Hex::ZERO, Hex::new(1, 0));
        let mut world = world(&[
            (
                from,
                &[PortDef::output(Hex::ZERO, 0), PortDef::output(Hex::ZERO, 1)],
            ),
            (
                to,
                &[PortDef::input(Hex::ZERO, 3), PortDef::input(Hex::ZERO, 2)],
            ),
            (Hex::new(0, 3), &[]),
        ]);
        assert!(plan(&mut world, &[from], to).is_none());
        assert!(plan(&mut world, &[from], Hex::new(0, 3)).is_none());
        assert!(plan(&mut world, &[from], Hex::new(20, 0)).is_none());
    }
}
