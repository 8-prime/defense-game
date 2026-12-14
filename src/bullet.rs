use bevy::{
    app::{App, Update},
    asset::AssetServer,
    camera::primitives::Aabb,
    ecs::{
        component::Component,
        entity::Entity,
        message::MessageWriter,
        query::With,
        schedule::IntoScheduleConfigs,
        system::{Commands, Query, Res},
    },
    gltf::GltfAssetLabel,
    math::Vec3,
    prelude::{
        FixedUpdate, Handle, Mesh, Mesh3d, MeshMaterial3d, Resource, StandardMaterial, Startup,
    },
    shape::IntersectsVolume,
    state::{condition::in_state, state_scoped::DespawnOnExit},
    time::{Time, Timer, TimerMode},
    transform::components::{GlobalTransform, Transform},
};

use crate::{
    damage::DamageMessage,
    enemies::Enemy,
    hitbox::{Hitbox, to_aabb2d},
    state::GameState,
};

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, load_bullet_assets);
    // Bullets move once per fixed tick, the same clock turrets fire on, so the
    // spacing turrets give a burst stays exact however many ticks a frame runs.
    app.add_systems(
        FixedUpdate,
        bullet_movement.run_if(in_state(GameState::Playing)),
    );
    app.add_systems(
        Update,
        (bullet_damage, expire_bullets)
            .chain()
            .run_if(in_state(GameState::Playing)),
    );
}

/// The one mesh and material every bullet shares.
///
/// Sharing the same handles lets Bevy draw all bullets as one instanced batch.
#[derive(Resource)]
pub struct BulletAssets {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

fn load_bullet_assets(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(BulletAssets {
        // Only the mesh, not the scene: rotation and scale are applied in Blender,
        // so the vertices are already in the bullet's own space.
        mesh: asset_server.load(
            GltfAssetLabel::Primitive {
                mesh: 0,
                primitive: 0,
            }
            .from_asset("bullet.glb"),
        ),
        // `Material0` is the renderer-neutral glTF material; `/std` is the
        // `StandardMaterial` Bevy builds from it.
        material: asset_server.load("bullet.glb#Material0/std"),
    });
}

#[derive(Component)]
pub struct Bullet {
    pub dir: Vec3,
    pub speed: f32,
    pub damage: f32,
}

/// How long a bullet lives before it is despawned, hit or not.
const BULLET_TTL_SECS: f32 = 3.0;

/// Time left until the entity is despawned.
#[derive(Component)]
pub struct Ttl(pub Timer);

impl Ttl {
    pub fn from_secs(secs: f32) -> Self {
        Self(Timer::from_seconds(secs, TimerMode::Once))
    }
}

fn bullet_movement(time: Res<Time>, mut bullets: Query<(Entity, &mut Transform, &Bullet)>) {
    for (_, mut transform, bullet) in &mut bullets.iter_mut() {
        transform.translation += bullet.dir * bullet.speed * time.delta_secs();
    }
}

/// Despawns bullets whose time to live ran out.
fn expire_bullets(
    mut commands: Commands,
    time: Res<Time>,
    mut bullets: Query<(Entity, &mut Ttl), With<Bullet>>,
) {
    for (entity, mut ttl) in &mut bullets {
        if ttl.0.tick(time.delta()).is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

fn bullet_damage(
    mut commands: Commands,
    bullets: Query<(Entity, &Bullet, &Hitbox)>,
    enemies: Query<(Entity, &Hitbox), With<Enemy>>,
    hitboxes: Query<(&Aabb, &GlobalTransform)>,
    mut message_writer: MessageWriter<DamageMessage>,
) {
    for (bullet_entity, bullet, bullet_hitbox) in &bullets {
        let Ok((bullet_aabb, bullet_transform)) = hitboxes.get(bullet_hitbox.0) else {
            continue;
        };

        let bullet_bounds = to_aabb2d(bullet_aabb, bullet_transform);

        for (enemy_entity, enemy_hitbox) in &enemies {
            let Ok((enemy_aabb, enemy_transform)) = hitboxes.get(enemy_hitbox.0) else {
                continue;
            };

            let enemy_bounds = to_aabb2d(enemy_aabb, enemy_transform);

            if !bullet_bounds.intersects(&enemy_bounds) {
                continue;
            }

            message_writer.write(DamageMessage {
                target: enemy_entity,
                amount: bullet.damage,
            });

            commands.entity(bullet_entity).despawn();
            break;
        }
    }
}

/// Spawns a bullet as a single entity (no scene, no children).
pub fn spawn_bullet(
    commands: &mut Commands,
    assets: &BulletAssets,
    dir: Vec3,
    position: Vec3,
    speed: f32,
    damage: f32,
    size: f32,
) {
    let target_transform = Transform::from_translation(position)
        .with_scale(Vec3::splat(size))
        .looking_to(dir, Vec3::Y);

    let mut bullet = commands.spawn((
        Bullet { dir, speed, damage },
        Ttl::from_secs(BULLET_TTL_SECS),
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(assets.material.clone()),
        DespawnOnExit(GameState::Playing),
        target_transform,
    ));
    // The mesh's own bounds (the `Aabb` Bevy computes for it) are the hitbox.
    let id = bullet.id();
    bullet.insert(Hitbox(id));
}
