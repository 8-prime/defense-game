//! Turns delivered bullets into shots.

use bevy::prelude::*;

use crate::{
    bullet::{BulletAssets, spawn_bullet},
    logistics::items::{Inbox, ItemKind},
    towers::turret::{Turret, TurretParts},
};

#[derive(Resource)]
pub struct TurretSounds {
    pub fire: Handle<AudioSource>,
}

pub fn load_turret_sounds(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(TurretSounds {
        fire: asset_server.load("shot.flac"),
    });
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
