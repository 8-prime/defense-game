//! Shells: lobbed in a high arc, they hit the ground and hurt everything around.

use bevy::{gltf::GltfAssetLabel, light::NotShadowCaster, prelude::*};

use crate::{bullet::trail_mesh, damage::DamageMessage, enemies::Enemy, state::GameState};

/// Every shell flies this long, however far it goes. That makes it easy to aim at
/// where an enemy will be.
pub const FLIGHT_SECS: f32 = 1.1;
/// How high a shell rises above the straight line to its target.
const ARC_HEIGHT: f32 = 6.0;

/// Everything closer to the impact than this gets hit, in world units.
pub const BLAST_RADIUS: f32 = 2.5;
/// Dealt in full to every enemy in the blast. A light bullet deals 33.
const DAMAGE: f32 = 150.0;

const SIZE: f32 = 8.0;
/// How a shell and its trail look. Values above 1 bloom.
const GLOW: LinearRgba = LinearRgba::rgb(1.8, 0.2, 0.025);
/// Relative to the trail of a bullet. Only a stub that shows which way the shell moves:
/// the trail is straight, so a longer one would visibly not follow the arc.
const TRAIL_SCALE: Vec3 = Vec3::new(2.0, 2.0, 0.18);

pub fn plugin(app: &mut App) {
    app.add_message::<ShellImpact>();
    app.add_systems(Startup, load_shell_assets);
    app.add_systems(
        FixedUpdate,
        (fly_shells, blast)
            .chain()
            .run_if(in_state(GameState::Playing)),
    );
}

#[derive(Component)]
pub struct Shell {
    /// The tower that fired it. May be gone by the time the shell lands.
    source: Entity,
    from: Vec3,
    /// Where it will hit the ground.
    pub to: Vec3,
    age: f32,
}

impl Shell {
    pub fn secs_left(&self) -> f32 {
        FLIGHT_SECS - self.age
    }

    fn transform(&self) -> Transform {
        let t = self.age / FLIGHT_SECS;
        let rise = 4.0 * ARC_HEIGHT * t * (1.0 - t);
        let climb = 4.0 * ARC_HEIGHT * (1.0 - 2.0 * t);
        Transform::from_translation(self.from.lerp(self.to, t) + Vec3::Y * rise)
            .looking_to(self.to - self.from + Vec3::Y * climb, Vec3::Y)
            .with_scale(Vec3::splat(SIZE))
    }
}

/// How steep a barrel has to point up to reach something `distance` away, in radians.
pub fn elevation(distance: f32) -> f32 {
    (4.0 * ARC_HEIGHT).atan2(distance)
}

/// A shell hit the ground.
#[derive(Message)]
pub struct ShellImpact {
    /// The tower that fired the shell.
    pub source: Entity,
    pub at: Vec3,
}

#[derive(Resource)]
pub struct ShellAssets {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    trail_mesh: Handle<Mesh>,
    trail_material: Handle<StandardMaterial>,
}

fn load_shell_assets(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(ShellAssets {
        // The same mesh as a bullet, only bigger.
        mesh: asset_server.load(
            GltfAssetLabel::Primitive {
                mesh: 0,
                primitive: 0,
            }
            .from_asset("bullet.glb"),
        ),
        material: materials.add(StandardMaterial {
            base_color: Color::BLACK,
            emissive: GLOW,
            ..default()
        }),
        trail_mesh: meshes.add(trail_mesh()),
        // Added on top of whatever is behind it, so black is invisible.
        trail_material: materials.add(StandardMaterial {
            base_color: GLOW.into(),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            ..default()
        }),
    });
}

pub fn spawn_shell(
    commands: &mut Commands,
    assets: &ShellAssets,
    source: Entity,
    from: Vec3,
    to: Vec3,
) {
    let shell = Shell {
        source,
        from,
        to,
        age: 0.0,
    };
    commands
        .spawn((
            shell.transform(),
            shell,
            Mesh3d(assets.mesh.clone()),
            MeshMaterial3d(assets.material.clone()),
            NotShadowCaster,
            DespawnOnExit(GameState::Playing),
        ))
        .with_child((
            Mesh3d(assets.trail_mesh.clone()),
            MeshMaterial3d(assets.trail_material.clone()),
            NotShadowCaster,
            // The trail is measured in world units; undo the shell's scale.
            Transform::from_scale(TRAIL_SCALE / SIZE),
        ));
}

fn fly_shells(
    mut commands: Commands,
    time: Res<Time>,
    mut shells: Query<(Entity, &mut Shell, &mut Transform)>,
    mut impacts: MessageWriter<ShellImpact>,
) {
    for (entity, mut shell, mut transform) in &mut shells {
        shell.age += time.delta_secs();
        if shell.secs_left() <= 0.0 {
            impacts.write(ShellImpact {
                source: shell.source,
                at: shell.to,
            });
            commands.entity(entity).despawn();
            continue;
        }
        *transform = shell.transform();
    }
}

fn blast(
    mut impacts: MessageReader<ShellImpact>,
    enemies: Query<(Entity, &Transform), With<Enemy>>,
    mut damage: MessageWriter<DamageMessage>,
) {
    for impact in impacts.read() {
        for (target, transform) in &enemies {
            if in_blast(impact.at, transform.translation) {
                damage.write(DamageMessage {
                    source: impact.source,
                    target,
                    amount: DAMAGE,
                });
            }
        }
    }
}

/// Whether a shell that lands `at` hits something at `position`. Height doesn't matter.
pub fn in_blast(at: Vec3, position: Vec3) -> bool {
    at.xz().distance_squared(position.xz()) <= BLAST_RADIUS * BLAST_RADIUS
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{
        damage::{Health, apply_damage},
        towers::stats::TowerStats,
    };

    #[test]
    fn a_shell_hurts_everything_around_where_it_lands() {
        let mut world = World::new();
        world.init_resource::<Messages<ShellImpact>>();
        world.init_resource::<Messages<DamageMessage>>();
        let mut time = Time::<()>::default();
        time.advance_by(Duration::from_secs_f32(FLIGHT_SECS / 10.0));
        world.insert_resource(time);

        let target = Vec3::new(10.0, 0.0, -5.0);
        let mut enemy = |offset: f32| {
            let transform = Transform::from_translation(target + Vec3::X * offset);
            world
                .spawn((Enemy { damage: 1 }, Health(1000.0), transform))
                .id()
        };
        let enemies = [
            enemy(0.0),
            enemy(BLAST_RADIUS - 0.1),
            enemy(BLAST_RADIUS + 0.1),
        ];
        let source = world.spawn(TowerStats::default()).id();
        world.spawn((
            Shell {
                source,
                from: Vec3::Y,
                to: target,
                age: 0.0,
            },
            Transform::default(),
        ));

        let mut schedule = Schedule::default();
        schedule.add_systems((fly_shells, blast, apply_damage).chain());
        let mut damage_after = |ticks: u32| {
            for _ in 0..ticks {
                schedule.run(&mut world);
            }
            enemies.map(|enemy| 1000.0 - world.get::<Health>(enemy).unwrap().0)
        };

        assert_eq!(damage_after(8), [0.0; 3], "still in the air");
        // It hits once, then it is gone.
        assert_eq!(damage_after(10), [DAMAGE, DAMAGE, 0.0]);
        let stats = world.get::<TowerStats>(source).unwrap();
        assert_eq!(stats.damage, f64::from(2.0 * DAMAGE));
    }

    #[test]
    fn a_shell_leaves_the_barrel_the_way_it_points() {
        let shell = Shell {
            source: Entity::PLACEHOLDER,
            from: Vec3::ZERO,
            to: Vec3::NEG_Z * 12.0,
            age: 0.0,
        };
        let climb = shell.transform().forward().y.asin();
        assert!((climb - elevation(12.0)).abs() < 1e-4);
    }
}
