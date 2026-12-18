use bevy::prelude::*;

use crate::{
    logistics::{
        items::{Inbox, ItemKind},
        transport::LogisticsStep,
    },
    state::GameState,
    towers::{
        TowerAssets,
        turret::{
            aim::aim_turrets,
            fire::{fire_turrets, load_turret_sounds},
        },
    },
};

mod aim;
mod fire;

/// Fires one shot per light bullet that arrives in its inbox.
#[derive(Component)]
#[require(Inbox = Inbox::new(200, &[ItemKind::LightBullet]))]
pub struct Turret;

#[derive(Component)]
pub struct TurretParts {
    pub head: Entity,
    pub muzzle: Entity,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, load_turret_sounds);
    app.add_systems(Update, (resolve_turret_parts, aim_turrets).chain());
    // Right after delivery, in the same tick the bullets arrived in.
    app.add_systems(FixedUpdate, fire_turrets.in_set(LogisticsStep::Process));
}

pub fn resolve_turret_parts(
    mut commands: Commands,
    turrets: Query<Entity, (With<Turret>, Without<TurretParts>)>,
    children: Query<&Children>,
    names: Query<&Name>,
) {
    for turret in turrets {
        let mut head = None;
        let mut muzzle = None;

        for entity in children.iter_descendants(turret) {
            let Ok(name) = names.get(entity) else {
                continue;
            };

            match name.as_str() {
                "Bullet origin" => muzzle = Some(entity),
                "Turret Head" => head = Some(entity),
                _ => {}
            }
        }

        let (Some(head), Some(muzzle)) = (head, muzzle) else {
            continue;
        };

        commands.entity(turret).insert(TurretParts { head, muzzle });
    }
}

pub fn spawn_turret(
    commands: &mut Commands,
    transform: Transform,
    tower_assets: &TowerAssets,
) -> Option<Entity> {
    let visuals = tower_assets
        .towers
        .get(&super::tower_type::TowerType::Turret)?;

    let entity = commands
        .spawn((
            Turret,
            WorldAssetRoot(visuals.scene.clone()),
            transform,
            DespawnOnExit(GameState::Playing),
        ))
        .id();
    Some(entity)
}
