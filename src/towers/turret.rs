use bevy::prelude::*;

use crate::{
    bullet::{BulletAssets, spawn_bullet},
    damage::Health,
    enemies::Enemy,
    logistics::{
        items::{Inbox, ItemKind},
        transport::LogisticsStep,
    },
    state::GameState,
    towers::TowerAssets,
};

/// Fires one shot per light bullet that arrives in its inbox.
#[derive(Component)]
#[require(Inbox = Inbox::new(200, &[ItemKind::LightBullet]))]
pub struct Turret;

#[derive(Component)]
pub struct TurretParts {
    pub head: Entity,
    pub muzzle: Entity,
}

#[derive(Resource)]
pub struct TurretSounds {
    pub fire: Handle<AudioSource>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, load_turret_sounds);
    app.add_systems(Update, (resolve_turret_parts, aim_turrets).chain());
    // Right after delivery, in the same tick the bullets arrived in.
    app.add_systems(FixedUpdate, fire_turrets.in_set(LogisticsStep::Process));
}

pub fn load_turret_sounds(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(TurretSounds {
        fire: asset_server.load("shot.flac"),
    });
}

pub fn aim_turrets(
    time: Res<Time>,
    enemies: Query<(&GlobalTransform, &Health), With<Enemy>>,
    turrets: Query<&TurretParts, With<Turret>>,
    globals: Query<&GlobalTransform>,
    mut transforms: Query<&mut Transform>,
) {
    let Some((target, _)) = enemies.iter().min_by(|(_, a), (_, b)| a.0.total_cmp(&b.0)) else {
        return;
    };

    let max_angle = 90.0_f32.to_radians() * time.delta_secs();

    for parts in &turrets {
        let Ok(head_global) = globals.get(parts.head) else {
            continue;
        };

        let mut dir = target.translation() - head_global.translation();

        dir.y = 0.0;

        if dir.length_squared() == 0.0 {
            continue;
        }

        let Ok(mut head) = transforms.get_mut(parts.head) else {
            continue;
        };

        // `dir` is in world space, but `head.rotation` is relative to its parent,
        // which may itself be rotated (e.g. the turret's placement angle).
        let parent_rotation = head_global.rotation() * head.rotation.inverse();
        let world_target = Transform::IDENTITY.looking_to(dir, Vec3::Y).rotation;
        let target_rotation = parent_rotation.inverse() * world_target;
        head.rotation = head.rotation.rotate_towards(target_rotation, max_angle)
    }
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

const BULLET_SPEED: f32 = 10.0;

/// Shoots every bullet in the inbox: as many shots per tick as bullets arrived.
///
/// There is no fire rate; the supply line decides how fast a turret shoots.
/// The shots are spread over the tick as if each was fired at its own moment
/// within it, so a steady supply looks like a steady stream (see below).
pub fn fire_turrets(
    time: Res<Time<Fixed>>,
    turrets: Query<(&mut Inbox, &TurretParts), With<Turret>>,
    sounds: Res<TurretSounds>,
    mut commands: Commands,
    bullet_assets: Res<BulletAssets>,
    globals: Query<&GlobalTransform>,
) {
    for (mut inbox, parts) in turrets {
        // Without a muzzle (model still loading) the bullets stay in the inbox.
        let Ok(muzzle) = globals.get(parts.muzzle) else {
            continue;
        };

        let pos = muzzle.translation();
        let dir = muzzle.forward().as_vec3();

        let shots = inbox.take(ItemKind::LightBullet, u32::MAX);
        if shots == 0 {
            continue;
        }

        // Pretend shot `i` of `n` left the muzzle `i/n` of the way into the tick that
        // just passed, so by now it has flown the rest of the tick. The first shot
        // has flown a full tick, the last one `1/n` of a tick. Next tick's first shot
        // then trails this tick's last by the same gap as all the others.
        let gap = BULLET_SPEED * time.timestep().as_secs_f32() / shots as f32;
        for i in 0..shots {
            let flown = gap * (shots - i) as f32;
            spawn_bullet(
                &mut commands,
                &bullet_assets,
                dir,
                pos + dir * flown,
                BULLET_SPEED,
                33.0, // damage
                5.0,  // size
            );
        }

        // commands.spawn((
        //     AudioPlayer::new(sounds.fire.clone()),
        //     PlaybackSettings::DESPAWN.with_volume(Volume::Linear(0.01)),
        // ));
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
