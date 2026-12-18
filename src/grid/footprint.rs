//! Which hexes a building covers, and keeping [`Grid::occupant`] in sync with that.

use bevy::prelude::*;

use crate::grid::{Grid, hex::Hex, hex_dir::HexDir};

pub fn plugin(app: &mut App) {
    app.add_observer(occupy_hexes).add_observer(free_hexes);
}

/// The hexes a placed building covers, in grid coordinates.
///
/// While an entity has this component, its hexes are marked as occupied in the [`Grid`].
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct Footprint(pub Vec<Hex>);

impl Footprint {
    /// `hexes` are relative to the origin hex at rotation `HexDir(0)`.
    pub fn placed(hexes: &[Hex], origin: Hex, angle: HexDir) -> Self {
        Self(
            hexes
                .iter()
                .map(|hex| origin + hex.rotated(angle.0))
                .collect(),
        )
    }
}

fn occupy_hexes(add: On<Add<Footprint>>, footprints: Query<&Footprint>, mut grid: ResMut<Grid>) {
    let Ok(footprint) = footprints.get(add.entity) else {
        return;
    };
    for &hex in &footprint.0 {
        if let Some(previous) = grid.occupant.insert(hex, add.entity) {
            warn!("{} took {hex:?} from {previous}", add.entity);
        }
    }
}

/// `Remove` fires before the component is gone (also on despawn), so it can still be read.
fn free_hexes(
    remove: On<Remove<Footprint>>,
    footprints: Query<&Footprint>,
    mut grid: ResMut<Grid>,
) {
    let Ok(footprint) = footprints.get(remove.entity) else {
        return;
    };
    for hex in &footprint.0 {
        // Only free the hex if it still belongs to this entity.
        if grid.occupant.get(hex) == Some(&remove.entity) {
            grid.occupant.remove(hex);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{grid::Terrain, towers::tower_type::TowerType};

    fn world_with_grid(radius: i32) -> World {
        let mut world = World::new();
        world.insert_resource(Grid {
            radius,
            terrain: Hex::ZERO
                .range(radius)
                .map(|hex| (hex, Terrain::Buildable))
                .collect(),
            ..default()
        });
        world.add_observer(occupy_hexes);
        world.add_observer(free_hexes);
        world
    }

    #[test]
    fn a_building_blocks_its_hexes_until_it_is_despawned() {
        let mut world = world_with_grid(3);
        let footprint = Footprint::placed(&[Hex::ZERO, Hex::new(1, 0)], Hex::ZERO, HexDir(0));
        let building = world.spawn(footprint).id();

        let grid = world.resource::<Grid>();
        assert_eq!(grid.occupant.get(&Hex::ZERO), Some(&building));
        assert_eq!(grid.occupant.get(&Hex::new(1, 0)), Some(&building));

        // Overlapping with only one of its hexes is enough to not fit.
        let overlapping =
            Footprint::placed(&[Hex::ZERO, Hex::new(1, 0)], Hex::new(1, 0), HexDir(0));
        let beside = Footprint::placed(&[Hex::ZERO], Hex::new(2, 0), HexDir(0));
        assert!(!grid.fits(&overlapping));
        assert!(grid.fits(&beside));

        world.despawn(building);
        let grid = world.resource::<Grid>();
        assert!(grid.occupant.is_empty());
        assert!(grid.fits(&overlapping));
    }

    #[test]
    fn a_building_hanging_over_the_edge_of_the_grid_does_not_fit() {
        let world = world_with_grid(3);
        let grid = world.resource::<Grid>();
        let hexes = [Hex::ZERO, Hex::new(1, 0)];
        let edge = Hex::new(3, 0);

        assert!(!grid.fits(&Footprint::placed(&hexes, edge, HexDir(0))));
        assert!(grid.fits(&Footprint::placed(&hexes, edge, HexDir(3))));
    }

    #[test]
    fn every_tower_covers_the_hexes_its_ports_sit_on() {
        for tower_type in TowerType::ALL {
            let definition = tower_type.define();
            for port in definition.ports {
                assert!(
                    definition.footprint.contains(&port.hex),
                    "{tower_type:?} has a port on {:?} but does not cover it",
                    port.hex
                );
            }
        }
    }
}
