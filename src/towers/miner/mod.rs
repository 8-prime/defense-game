//! The miner: a fixed building the level places, the source of all ore.

use bevy::prelude::*;

use crate::{
    grid::{footprint::Footprint, hex::Hex, hex_dir::HexDir, hex_layout::HexLayout},
    lighting::miner_light,
    logistics::{
        items::{ItemKind, Outbox, Stack},
        production::Recipe,
    },
    state::GameState,
    towers::ports::{PortDef, Ports},
};

/// Produces ore into its outbox, which leaves through its single output.
#[derive(Component)]
#[require(Outbox = Outbox::new(500), Recipe = MINER_RECIPE)]
pub struct Miner;

/// 1 ore every 8 ticks: 8 per second.
const MINER_RECIPE: Recipe = Recipe::new(None, Stack::new(ItemKind::Ore, 1), 8);

/// The chute runs out along local -X and opens on the far edge of the hex next to the centre.
const PORTS: &[PortDef] = &[PortDef::output(Hex::new(-1, 0), 3)];

/// The centre hex and all six around it.
const FOOTPRINT_RADIUS: i32 = 1;

pub fn spawn_miner(
    commands: &mut Commands,
    asset_server: &AssetServer,
    origin: Hex,
    hex_layout: &HexLayout,
) {
    commands
        .spawn((
            Miner,
            WorldAssetRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset("miner.glb"))),
            Transform::from_translation(hex_layout.hex_to_world(origin)),
            Ports::from_defs(PORTS, origin, HexDir(0)),
            Footprint(origin.range(FOOTPRINT_RADIUS).collect()),
            DespawnOnExit(GameState::Playing),
        ))
        .with_child(miner_light());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logistics::port_index::PortIndex;
    use crate::towers::ports::PortKind;

    #[test]
    fn conveyor_west_of_the_chute_picks_up_its_output() {
        let mut index = PortIndex::default();
        let miner = Entity::from_raw_u32(1).unwrap();
        let conveyor = Entity::from_raw_u32(2).unwrap();

        let miner_ports = Ports::from_defs(PORTS, Hex::ZERO, HexDir(0));
        let conveyor_ports = Ports::from_defs(
            &[PortDef::belt(Hex::ZERO, 3), PortDef::belt(Hex::ZERO, 0)],
            Hex::new(-2, 0),
            HexDir(0),
        );
        index.insert(miner, &miner_ports);
        index.insert(conveyor, &conveyor_ports);

        let link = index.partner(&miner_ports.0[0]).unwrap();
        assert_eq!(
            (link.entity, link.index, link.kind),
            (conveyor, 1, PortKind::Belt)
        );
    }
}
