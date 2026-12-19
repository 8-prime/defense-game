//! Lobs shells at crowds of enemies.

use std::f32::consts::FRAC_PI_6;

use bevy::prelude::*;

use crate::{
    core::MovementSpeed,
    enemies::Enemy,
    logistics::{
        items::{Inbox, ItemKind},
        transport::LogisticsStep,
    },
    paths::{PathFollower, Paths},
    shell::{FLIGHT_SECS, Shell, ShellAssets, elevation, in_blast, spawn_shell},
    towers::{
        stats::TowerStats,
        tower_type::TowerType,
        turret::{
            flash::{MuzzleFlash, MuzzleFlashAssets, muzzle_flash},
            glow::{MuzzleLight, muzzle_light},
        },
    },
};

/// Fires the light shells that arrive in its inbox, but only when there is something
/// to hit. Shells are too expensive to waste; until then they wait.
#[derive(Component)]
#[require(Inbox = Inbox::new(20, &[ItemKind::LightShell]), Gunner, TowerStats)]
pub struct Mortar;

/// Fixed ticks between two shots: as fast as one factory makes shells. Only matters for
/// working off shells that piled up.
const RELOAD_TICKS: u32 = 8;
const TURN_SPEED: f32 = 240.0_f32.to_radians();
/// How far off the barrel may still point when it fires, in radians.
const AIM_TOLERANCE: f32 = 0.1;
/// A mortar shot lights up as much as this many turret shots.
const GLOW_SHOTS: u32 = 4;

/// What a mortar is about to do.
#[derive(Component, Default)]
pub struct Gunner {
    target: Option<Entity>,
    reload: u32,
}

#[derive(Component)]
pub struct MortarParts {
    /// Turns sideways.
    head: Entity,
    /// Tilts up and down.
    barrel: Entity,
    muzzle: Entity,
    light: Entity,
    flash: Entity,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, resolve_mortar_parts);
    app.add_systems(FixedUpdate, fire_mortars.in_set(LogisticsStep::Process));
}

fn resolve_mortar_parts(
    mut commands: Commands,
    mortars: Query<Entity, (With<Mortar>, Without<MortarParts>)>,
    children: Query<&Children>,
    names: Query<&Name>,
    flash_assets: Res<MuzzleFlashAssets>,
) {
    for mortar in &mortars {
        let part = |name: &str| {
            children
                .iter_descendants(mortar)
                .find(|&node| names.get(node).is_ok_and(|found| found.as_str() == name))
        };
        let (Some(head), Some(barrel), Some(muzzle)) =
            (part("Mortar Head"), part("Barrel"), part("Shell origin"))
        else {
            continue;
        };

        let light = commands.spawn((muzzle_light(), ChildOf(muzzle))).id();
        // On the head instead of the steep barrel, where it would be seen edge-on from above.
        let flash = commands
            .spawn((
                muzzle_flash(&flash_assets, mortar.index_u32()),
                Transform::from_xyz(0.0, 1.3, -0.35)
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_6)),
                ChildOf(head),
            ))
            .id();
        commands.entity(mortar).insert(MortarParts {
            head,
            barrel,
            muzzle,
            light,
            flash,
        });
    }
}

/// An enemy as a mortar sees it.
struct Mark {
    enemy: Entity,
    /// Where it will be when a shell fired now lands.
    lands_at: Vec3,
    /// A shell that will hit it is already in the air.
    covered: bool,
}

impl Mark {
    /// Whether a mortar at `position` has a reason to fire at it.
    fn is_open_to(&self, position: Vec3, range: f32) -> bool {
        !self.covered && self.lands_at.xz().distance(position.xz()) <= range
    }
}

/// The enemy in range with the most others around it. Only counts those that no shell is on its
/// way to yet, so a barrage spreads out instead of hitting the same spot over and over.
fn best_target(marks: &[Mark], position: Vec3, range: f32) -> Option<&Mark> {
    marks
        .iter()
        .filter(|target| target.is_open_to(position, range))
        .max_by_key(|target| {
            marks
                .iter()
                .filter(|mark| !mark.covered && in_blast(target.lands_at, mark.lands_at))
                .count()
        })
}

fn fire_mortars(
    mut commands: Commands,
    time: Res<Time>,
    paths: Res<Paths>,
    shell_assets: Res<ShellAssets>,
    mut mortars: Query<
        (
            Entity,
            &Transform,
            &mut Inbox,
            &mut Gunner,
            &mut TowerStats,
            &MortarParts,
        ),
        With<Mortar>,
    >,
    enemies: Query<(Entity, &Transform, &PathFollower, &MovementSpeed), With<Enemy>>,
    shells: Query<&Shell>,
    globals: Query<&GlobalTransform>,
    mut parts_transforms: Query<&mut Transform, (Without<Mortar>, Without<Enemy>)>,
    mut lights: Query<&mut MuzzleLight>,
    mut flashes: Query<&mut MuzzleFlash>,
) {
    let range = TowerType::Mortar.define().range;
    let mut marks: Vec<Mark> = enemies
        .iter()
        .map(|(enemy, transform, follower, speed)| {
            let after = |secs: f32| follower.ahead(&paths, transform.translation, speed.0 * secs);
            Mark {
                enemy,
                lands_at: after(FLIGHT_SECS),
                covered: shells
                    .iter()
                    .any(|shell| in_blast(shell.to, after(shell.secs_left()))),
            }
        })
        .collect();

    for (entity, mortar, mut inbox, mut gunner, mut stats, parts) in &mut mortars {
        gunner.reload = gunner.reload.saturating_sub(1);
        if inbox.counts().get(ItemKind::LightShell) == 0 {
            continue;
        }

        // Stay on a target until it is dealt with, or the barrel would never settle.
        let current = marks.iter().find(|mark| {
            Some(mark.enemy) == gunner.target && mark.is_open_to(mortar.translation, range)
        });
        let target = current.or_else(|| best_target(&marks, mortar.translation, range));
        gunner.target = target.map(|mark| mark.enemy);
        let Some(to) = target.map(|mark| mark.lands_at) else {
            continue;
        };

        let mut dir = to - mortar.translation;
        dir.y = 0.0;
        if dir.length_squared() == 0.0 {
            continue;
        }
        let max_angle = TURN_SPEED * time.delta_secs();

        let Ok(mut head) = parts_transforms.get_mut(parts.head) else {
            continue;
        };
        // `dir` is in world space, but the head turns relative to how the mortar was placed.
        let facing =
            mortar.rotation.inverse() * Transform::default().looking_to(dir, Vec3::Y).rotation;
        head.rotation = head.rotation.rotate_towards(facing, max_angle);
        let off_by = head.rotation.angle_between(facing);

        let Ok(mut barrel) = parts_transforms.get_mut(parts.barrel) else {
            continue;
        };
        let tilt = Quat::from_rotation_x(elevation(dir.length()));
        barrel.rotation = barrel.rotation.rotate_towards(tilt, max_angle);

        if gunner.reload > 0 || off_by > AIM_TOLERANCE {
            continue;
        }
        let Ok(muzzle) = globals.get(parts.muzzle) else {
            continue;
        };

        inbox.take(ItemKind::LightShell, 1);
        gunner.reload = RELOAD_TICKS;
        stats.shots += 1;
        spawn_shell(
            &mut commands,
            &shell_assets,
            entity,
            muzzle.translation(),
            to,
        );
        for mark in &mut marks {
            mark.covered |= in_blast(to, mark.lands_at);
        }
        if let Ok(mut light) = lights.get_mut(parts.light) {
            light.add_shots(GLOW_SHOTS);
        }
        if let Ok(mut flash) = flashes.get_mut(parts.flash) {
            flash.fire();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(positions: &[f32]) -> Vec<Mark> {
        let mut world = World::new();
        positions
            .iter()
            .map(|&x| Mark {
                enemy: world.spawn_empty().id(),
                lands_at: Vec3::X * x,
                covered: false,
            })
            .collect()
    }

    #[test]
    fn aims_for_the_middle_of_the_biggest_crowd_not_yet_fired_at() {
        // Two stragglers, and a crowd that only fits in the blast around its middle.
        let mut marks = marks(&[-20.0, -19.0, 8.0, 10.0, 12.0]);
        let target = |marks: &[Mark], range: f32| {
            best_target(marks, Vec3::ZERO, range).map(|mark| mark.lands_at.x)
        };
        assert_eq!(target(&marks, 30.0), Some(10.0));
        assert_eq!(target(&marks, 9.0), Some(8.0), "the rest is out of range");

        for mark in &mut marks[2..] {
            mark.covered = true;
        }
        assert!(target(&marks, 30.0).unwrap() < 0.0);
        assert_eq!(target(&marks, 9.0), None);

        for mark in &mut marks {
            mark.covered = true;
        }
        assert_eq!(target(&marks, 30.0), None);
    }
}
