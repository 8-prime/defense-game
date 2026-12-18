//! Turns turret heads towards their target.

use bevy::prelude::*;

use crate::{
    damage::Health,
    enemies::Enemy,
    towers::turret::{Turret, TurretParts},
};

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
