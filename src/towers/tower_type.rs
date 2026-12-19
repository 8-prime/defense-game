use bevy::ecs::component::Component;

use crate::{grid::hex::Hex, towers::ports::PortDef};

/// Which building something is. Everything the player builds carries it.
#[derive(Component, Eq, PartialEq, Hash, Debug, Clone, Copy)]
pub enum TowerType {
    Turret,
    Scrapper,
    // Always defined as the straight piece; placement picks the turn variant.
    Conveyor,
    Splitter,
    Merger,
    LightBulletFactory,
    Mortar,
    LightShellFactory,
}

impl TowerType {
    pub const ALL: [Self; 8] = [
        Self::Turret,
        Self::Scrapper,
        Self::Conveyor,
        Self::Splitter,
        Self::Merger,
        Self::LightBulletFactory,
        Self::Mortar,
        Self::LightShellFactory,
    ];

    pub fn define(&self) -> TowerDefinition {
        match self {
            TowerType::Turret => TowerDefinition {
                name: "Turret",
                price: 10,
                range: 10.0,
                scale: 1.0,
                scene_path: "turret.glb",
                icon_path: "ui/turret.png",
                footprint: &[Hex::ZERO],
                // Feed chute on the back edge.
                ports: const { &[PortDef::input(Hex::ZERO, 3)] },
            },
            TowerType::Scrapper => TowerDefinition {
                name: "Scrapper",
                price: 10,
                range: 0.0,
                scale: 1.0,
                scene_path: "scrapper.glb",
                icon_path: "ui/scrapper.png",
                footprint: const { &[Hex::ZERO, Hex::new(1, -1), Hex::new(1, 0)] },
                // One intake on the outer edge of each of its three hexes.
                ports: const {
                    &[
                        PortDef::input(Hex::ZERO, 3),
                        PortDef::input(Hex::new(1, -1), 1),
                        PortDef::input(Hex::new(1, 0), 5),
                    ]
                },
            },
            TowerType::Conveyor => TowerDefinition {
                name: "Conveyor",
                price: 1,
                range: 0.0,
                scale: 1.0,
                scene_path: "conveyor_straight.glb",
                icon_path: "ui/conveyor.png",
                footprint: &[Hex::ZERO],
                // The straight piece runs along its local X axis; rotating it on
                // placement rotates both ends with it.
                ports: const { &[PortDef::belt(Hex::ZERO, 3), PortDef::belt(Hex::ZERO, 0)] },
            },
            TowerType::Splitter => TowerDefinition {
                name: "Splitter",
                price: 2,
                range: 0.0,
                scale: 1.0,
                scene_path: "splitter.glb",
                icon_path: "ui/splitter.png",
                footprint: &[Hex::ZERO],
                ports: const {
                    &[
                        PortDef::input(Hex::ZERO, 3),
                        PortDef::output(Hex::ZERO, 0),
                        PortDef::output(Hex::ZERO, 1),
                        PortDef::output(Hex::ZERO, 2),
                        PortDef::output(Hex::ZERO, 4),
                        PortDef::output(Hex::ZERO, 5),
                    ]
                },
            },
            TowerType::Merger => TowerDefinition {
                name: "Merger",
                price: 2,
                range: 0.0,
                scale: 1.0,
                scene_path: "merger.glb",
                icon_path: "ui/merger.png",
                footprint: &[Hex::ZERO],
                ports: const {
                    &[
                        PortDef::output(Hex::ZERO, 0),
                        PortDef::input(Hex::ZERO, 1),
                        PortDef::input(Hex::ZERO, 2),
                        PortDef::input(Hex::ZERO, 3),
                        PortDef::input(Hex::ZERO, 4),
                        PortDef::input(Hex::ZERO, 5),
                    ]
                },
            },
            TowerType::LightBulletFactory => TowerDefinition {
                name: "Light Bullet Factory",
                price: 8,
                range: 0.0,
                scale: 1.0,
                scene_path: "light_bullet_factory.glb",
                icon_path: "ui/light_bullet_factory.png",
                footprint: const { &[Hex::ZERO, Hex::new(1, 0)] },
                // Spans the origin hex and its HexDir(0) neighbour; flows along that axis.
                ports: const {
                    &[
                        PortDef::input(Hex::ZERO, 3),
                        PortDef::output(Hex::new(1, 0), 0),
                    ]
                },
            },
            TowerType::Mortar => TowerDefinition {
                name: "Mortar",
                price: 20,
                range: 16.0,
                scale: 1.0,
                scene_path: "mortar.glb",
                icon_path: "ui/mortar.png",
                footprint: &[Hex::ZERO],
                // Feed chute on the back edge.
                ports: const { &[PortDef::input(Hex::ZERO, 3)] },
            },
            TowerType::LightShellFactory => TowerDefinition {
                name: "Light Shell Factory",
                price: 15,
                range: 0.0,
                scale: 1.0,
                scene_path: "light_shell_factory.glb",
                icon_path: "ui/light_shell_factory.png",
                footprint: const { &[Hex::ZERO, Hex::new(1, 0)] },
                // Laid out like the light bullet factory.
                ports: const {
                    &[
                        PortDef::input(Hex::ZERO, 3),
                        PortDef::output(Hex::new(1, 0), 0),
                    ]
                },
            },
        }
    }
}

pub struct TowerDefinition {
    pub name: &'static str,
    pub price: u64,
    pub range: f32,
    pub scale: f32,
    pub scene_path: &'static str,
    pub icon_path: &'static str,
    /// Every hex the building covers, relative to the origin hex at rotation `HexDir(0)`.
    pub footprint: &'static [Hex],
    /// Item ports, relative to the origin hex at rotation `HexDir(0)`.
    pub ports: &'static [PortDef],
}
