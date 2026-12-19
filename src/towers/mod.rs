use std::collections::HashMap;

use bevy::prelude::*;

use crate::{
    grid::{footprint::Footprint, hex::Hex, hex_dir::HexDir, hex_layout::HexLayout},
    state::GameState,
    towers::{
        conveyor::{Conveyor, ConveyorPiece},
        light_bullet_factory::LightBulletFactory,
        light_shell_factory::LightShellFactory,
        merger::Merger,
        mortar::Mortar,
        ports::Ports,
        scrapper::Scrapper,
        splitter::Splitter,
        tower_type::TowerType,
    },
};

pub mod conveyor;
mod light_bullet_factory;
mod light_shell_factory;
pub mod merger;
pub mod miner;
mod mortar;
pub mod ports;
mod scrapper;
pub mod splitter;
pub mod stats;
pub mod tower_type;
mod turret;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, load_tower_assets);
    turret::plugin(app);
    mortar::plugin(app);
    scrapper::plugin(app);
}

/// A building the player paid for and may remove again, unlike the ones a level places.
#[derive(Component)]
pub struct PlayerBuilt;

#[derive(Resource)]
pub struct TowerAssets {
    pub towers: HashMap<TowerType, TowerVisuals>,
    pub conveyors: HashMap<ConveyorPiece, Handle<WorldAsset>>,
}

pub struct TowerVisuals {
    pub scene: Handle<WorldAsset>,
    pub icon: Handle<Image>,
}

fn load_tower_assets(mut commands: Commands, asset_server: Res<AssetServer>) {
    let mut towers = HashMap::new();

    for tower_type in TowerType::ALL {
        let definition = tower_type.define();
        towers.insert(
            tower_type,
            TowerVisuals {
                scene: asset_server
                    .load(GltfAssetLabel::Scene(0).from_asset(definition.scene_path)),
                icon: asset_server.load(definition.icon_path),
            },
        );
    }
    let conveyors = ConveyorPiece::ALL
        .into_iter()
        .map(|piece| {
            let scene = asset_server.load(GltfAssetLabel::Scene(0).from_asset(piece.scene_path()));
            (piece, scene)
        })
        .collect();

    commands.insert_resource(TowerAssets { towers, conveyors });
}

pub fn spawn_tower(
    commands: &mut Commands,
    tower_type: TowerType,
    origin: Hex,
    angle: HexDir,
    hex_layout: &HexLayout,
    tower_assets: &TowerAssets,
) {
    let definition = tower_type.define();
    let transform = Transform::from_translation(hex_layout.hex_to_world(origin))
        .with_rotation(angle.to_rotation())
        .with_scale(Vec3::splat(definition.scale));

    let spawned = match tower_type {
        TowerType::Turret => turret::spawn_turret(commands, transform, tower_assets),
        TowerType::Scrapper => {
            spawn_structure(commands, tower_type, Scrapper, transform, tower_assets)
        }
        TowerType::Conveyor => {
            spawn_conveyor(
                commands,
                ConveyorPiece::Straight,
                origin,
                angle,
                hex_layout,
                tower_assets,
            );
            return;
        }
        TowerType::Splitter => {
            spawn_structure(commands, tower_type, Splitter, transform, tower_assets)
        }
        TowerType::Merger => spawn_structure(commands, tower_type, Merger, transform, tower_assets),
        TowerType::LightBulletFactory => spawn_structure(
            commands,
            tower_type,
            LightBulletFactory,
            transform,
            tower_assets,
        ),
        TowerType::Mortar => spawn_structure(commands, tower_type, Mortar, transform, tower_assets),
        TowerType::LightShellFactory => spawn_structure(
            commands,
            tower_type,
            LightShellFactory,
            transform,
            tower_assets,
        ),
    };

    if let Some(entity) = spawned {
        commands.entity(entity).insert((
            PlayerBuilt,
            tower_type,
            Ports::from_defs(definition.ports, origin, angle),
            Footprint::placed(definition.footprint, origin, angle),
        ));
    }
}

/// Spawns one conveyor mesh with belt ends matching its model and rotation.
pub fn spawn_conveyor(
    commands: &mut Commands,
    piece: ConveyorPiece,
    origin: Hex,
    angle: HexDir,
    hex_layout: &HexLayout,
    tower_assets: &TowerAssets,
) -> Option<Entity> {
    let scene = tower_assets.conveyors.get(&piece)?.clone();
    let transform = Transform::from_translation(hex_layout.hex_to_world(origin))
        .with_rotation(angle.to_rotation());

    let entity = commands
        .spawn((
            Conveyor,
            WorldAssetRoot(scene),
            transform,
            DespawnOnExit(GameState::Playing),
        ))
        .id();
    commands.entity(entity).insert((
        PlayerBuilt,
        TowerType::Conveyor,
        Ports::from_defs(piece.ports(), origin, angle),
        Footprint::placed(&[Hex::ZERO], origin, angle),
    ));
    Some(entity)
}

/// Spawns a structure that only needs its scene and a marker component.
fn spawn_structure(
    commands: &mut Commands,
    tower_type: TowerType,
    marker: impl Component,
    transform: Transform,
    tower_assets: &TowerAssets,
) -> Option<Entity> {
    let visuals = tower_assets.towers.get(&tower_type)?;

    let entity = commands
        .spawn((
            marker,
            WorldAssetRoot(visuals.scene.clone()),
            transform,
            DespawnOnExit(GameState::Playing),
        ))
        .id();
    Some(entity)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logistics::items::{Inbox, ItemKind, Outbox};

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
