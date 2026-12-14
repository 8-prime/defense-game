use std::collections::HashMap;

use bevy::prelude::*;

use crate::{
    grid::{hex::Hex, hex_dir::HexDir},
    towers::ports::{Port, PortKind, Ports},
};

pub fn plugin(app: &mut App) {
    app.init_resource::<PortIndex>()
        .add_observer(index_ports)
        .add_observer(unindex_ports);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortRef {
    pub entity: Entity,
    pub index: usize,
    pub kind: PortKind,
}

#[derive(Resource, Default)]
pub struct PortIndex(HashMap<(Hex, HexDir), PortRef>);

impl PortIndex {
    pub fn get(&self, hex: Hex, edge: HexDir) -> Option<PortRef> {
        self.0.get(&(hex, edge)).copied()
    }

    /// The port sitting across the shared edge from `port`
    pub fn partner(&self, port: &Port) -> Option<PortRef> {
        self.get(port.facing(), port.edge.opposite())
    }

    pub(crate) fn insert(&mut self, entity: Entity, ports: &Ports) {
        for (index, port) in ports.0.iter().enumerate() {
            let previous = self.0.insert(
                (port.hex, port.edge),
                PortRef {
                    entity,
                    index,
                    kind: port.kind,
                },
            );
            if let Some(previous) = previous {
                warn!(
                    "port at {:?} edge {:?} of {entity} replaced one of {}",
                    port.hex, port.edge, previous.entity
                );
            }
        }
    }

    fn remove(&mut self, entity: Entity, ports: &Ports) {
        for port in &ports.0 {
            // Only drop the entry if it still belongs to this entity.
            if self.get(port.hex, port.edge).map(|p| p.entity) == Some(entity) {
                self.0.remove(&(port.hex, port.edge));
            }
        }
    }
}

fn index_ports(add: On<Add<Ports>>, ports: Query<&Ports>, mut index: ResMut<PortIndex>) {
    if let Ok(ports) = ports.get(add.entity) {
        index.insert(add.entity, ports);
    }
}

/// `Remove` fires before the component is gone (also on despawn), so it can still be read.
fn unindex_ports(remove: On<Remove<Ports>>, ports: Query<&Ports>, mut index: ResMut<PortIndex>) {
    if let Ok(ports) = ports.get(remove.entity) {
        index.remove(remove.entity, ports);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::towers::ports::PortDef;

    fn placed(defs: &[PortDef], origin: Hex, angle: u8) -> Ports {
        Ports::from_defs(defs, origin, HexDir(angle))
    }

    #[test]
    fn facing_ports_are_partners() {
        let mut index = PortIndex::default();
        let factory = Entity::from_raw_u32(1).unwrap();
        let turret = Entity::from_raw_u32(2).unwrap();

        // Factory at origin, output on (1,0) edge 0 → opens into (2,0).
        let factory_ports = placed(
            &[
                PortDef::input(Hex::ZERO, 3),
                PortDef::output(Hex::new(1, 0), 0),
            ],
            Hex::ZERO,
            0,
        );
        // Turret at (2,0), input on edge 3 → opens back into (1,0).
        let turret_ports = placed(&[PortDef::input(Hex::ZERO, 3)], Hex::new(2, 0), 0);

        index.insert(factory, &factory_ports);
        index.insert(turret, &turret_ports);

        let out = factory_ports.0[1];
        assert_eq!(
            index.partner(&out),
            Some(PortRef {
                entity: turret,
                index: 0,
                kind: PortKind::In
            })
        );
        // Nothing faces the factory's input.
        assert_eq!(index.partner(&factory_ports.0[0]), None);

        index.remove(turret, &turret_ports);
        assert_eq!(index.partner(&out), None);
    }

    #[test]
    fn rotated_turret_misses_the_output() {
        let mut index = PortIndex::default();
        let factory = Entity::from_raw_u32(1).unwrap();
        let turret = Entity::from_raw_u32(2).unwrap();

        let factory_ports = placed(&[PortDef::output(Hex::new(1, 0), 0)], Hex::ZERO, 0);
        // Same hex, but rotated one step: its input now faces a different neighbour.
        let turret_ports = placed(&[PortDef::input(Hex::ZERO, 3)], Hex::new(2, 0), 1);

        index.insert(factory, &factory_ports);
        index.insert(turret, &turret_ports);

        assert_eq!(index.partner(&factory_ports.0[0]), None);
    }
    const CONVEYOR: &[PortDef] = &[PortDef::belt(Hex::ZERO, 3), PortDef::belt(Hex::ZERO, 0)];

    #[test]
    fn conveyor_keeps_its_placement_rotation() {
        // Rotated one step, the ends sit on edges 4 and 1 instead of 3 and 0.
        let ports = placed(CONVEYOR, Hex::ZERO, 1);
        assert_eq!(ports.0[0].edge, HexDir(4));
        assert_eq!(ports.0[1].edge, HexDir(1));
    }

    #[test]
    fn conveyors_in_a_row_connect_to_each_other_and_to_buildings() {
        let mut index = PortIndex::default();
        let first = Entity::from_raw_u32(1).unwrap();
        let second = Entity::from_raw_u32(2).unwrap();
        let turret = Entity::from_raw_u32(3).unwrap();

        let first_ports = placed(CONVEYOR, Hex::ZERO, 0);
        let second_ports = placed(CONVEYOR, Hex::new(1, 0), 0);
        let turret_ports = placed(&[PortDef::input(Hex::ZERO, 3)], Hex::new(2, 0), 0);
        index.insert(first, &first_ports);
        index.insert(second, &second_ports);
        index.insert(turret, &turret_ports);

        // first's +X end meets second's -X end.
        let link = index.partner(&first_ports.0[1]).unwrap();
        assert_eq!((link.entity, link.index), (second, 0));
        assert!(PortKind::Belt.connects_to(link.kind));

        // second's +X end meets the turret's input.
        let link = index.partner(&second_ports.0[1]).unwrap();
        assert_eq!((link.entity, link.kind), (turret, PortKind::In));

        // first's -X end is a loose end.
        assert_eq!(index.partner(&first_ports.0[0]), None);
    }

    #[test]
    fn sideways_conveyor_does_not_connect() {
        let mut index = PortIndex::default();
        let first = Entity::from_raw_u32(1).unwrap();
        let second = Entity::from_raw_u32(2).unwrap();

        let first_ports = placed(CONVEYOR, Hex::ZERO, 0);
        // Next hex along, but turned so its ends face edges 4 and 1.
        let second_ports = placed(CONVEYOR, Hex::new(1, 0), 1);
        index.insert(first, &first_ports);
        index.insert(second, &second_ports);

        assert_eq!(index.partner(&first_ports.0[1]), None);
    }

    #[test]
    fn same_kind_building_ports_do_not_connect() {
        assert!(!PortKind::Out.connects_to(PortKind::Out));
        assert!(!PortKind::In.connects_to(PortKind::In));
        assert!(PortKind::Out.connects_to(PortKind::In));
        assert!(PortKind::Belt.connects_to(PortKind::Out));
    }
}
