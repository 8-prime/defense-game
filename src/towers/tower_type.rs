#[derive(Eq, PartialEq, Hash, Debug, Clone, Copy)]
pub enum TowerType {
    Turret,
    Scrapper,
    // Always defined as the straight piece; placement picks the turn variant.
    Conveyor,
    Splitter,
    Merger,
    LightBulletFactory,
}

impl TowerType {
    pub const ALL: [Self; 6] = [
        Self::Turret,
        Self::Scrapper,
        Self::Conveyor,
        Self::Splitter,
        Self::Merger,
        Self::LightBulletFactory,
    ];

    pub fn define(&self) -> TowerDefinition {
        match self {
            TowerType::Turret => TowerDefinition {
                name: "Turret",
                price: 4,
                range: 10.0,
                scale: 1.0,
                scene_path: "turret.glb",
                icon_path: "ui/turret.png",
            },
            TowerType::Scrapper => TowerDefinition {
                name: "Scrapper",
                price: 10,
                range: 0.0,
                scale: 1.0,
                scene_path: "scrapper.glb",
                icon_path: "ui/scrapper.png",
            },
            TowerType::Conveyor => TowerDefinition {
                name: "Conveyor",
                price: 1,
                range: 0.0,
                scale: 1.0,
                scene_path: "conveyor_straight.glb",
                icon_path: "ui/conveyor.png",
            },
            TowerType::Splitter => TowerDefinition {
                name: "Splitter",
                price: 2,
                range: 0.0,
                scale: 1.0,
                scene_path: "splitter.glb",
                icon_path: "ui/splitter.png",
            },
            TowerType::Merger => TowerDefinition {
                name: "Merger",
                price: 2,
                range: 0.0,
                scale: 1.0,
                scene_path: "merger.glb",
                icon_path: "ui/merger.png",
            },
            TowerType::LightBulletFactory => TowerDefinition {
                name: "Light Bullet Factory",
                price: 8,
                range: 0.0,
                scale: 1.0,
                scene_path: "light_bullet_factory.glb",
                icon_path: "ui/light_bullet_factory.png",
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
}
