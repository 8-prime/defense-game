use std::f32::consts::FRAC_PI_2;

use bevy::{
    app::{App, Update},
    asset::{AssetServer, Assets},
    camera::primitives::Aabb,
    color::{Color, LinearRgba},
    ecs::{
        component::Component,
        entity::Entity,
        message::{Message, MessageWriter},
        query::With,
        schedule::IntoScheduleConfigs,
        system::{Commands, Query, Res, ResMut},
    },
    gltf::GltfAssetLabel,
    light::NotShadowCaster,
    math::Vec3,
    mesh::ConeAnchor,
    prelude::{
        AlphaMode, ButtonInput, Cone, FixedUpdate, Handle, KeyCode, Mesh, Mesh3d, MeshBuilder,
        MeshMaterial3d, Meshable, PointLight, Quat, Resource, StandardMaterial, Startup, default,
        resource_changed,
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
    app.add_message::<BulletHit>();
    app.init_resource::<BulletGlow>();
    app.add_systems(Startup, load_bullet_assets);
    app.add_systems(
        Update,
        (
            toggle_bullet_glow,
            apply_bullet_glow.run_if(resource_changed::<BulletGlow>),
        )
            .chain(),
    );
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

/// The meshes and materials all bullets share.
///
/// Sharing the same handles lets Bevy draw all bullets as one instanced batch,
/// and all tracer trails as another.
#[derive(Resource)]
pub struct BulletAssets {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    tracer_material: Handle<StandardMaterial>,
    trail_mesh: Handle<Mesh>,
    trail_material: Handle<StandardMaterial>,
}

/// Length of the streak behind a tracer, in world units.
const TRAIL_LENGTH: f32 = 2.4;
const TRAIL_RADIUS: f32 = 0.045;
/// The light a tracer casts on its surroundings.
const TRACER_COLOR: Color = Color::srgb(1.0, 0.12, 0.05);
/// How the tracer itself looks. Values above 1 bloom.
const TRACER_GLOW: LinearRgba = LinearRgba::rgb(4.0, 0.06, 0.015);
/// Glow of the bullets between tracers, if they have any (see [`BulletGlow`]).
const BULLET_GLOW: LinearRgba = LinearRgba::rgb(1.2, 0.03, 0.01);
/// Light a tracer gives off, in lumens.
const TRACER_INTENSITY: f32 = 22_000.0;
/// Keep this short: what costs is how many lights overlap, not how many there are.
const TRACER_RANGE: f32 = 3.5;

/// Which bullets glow. Two looks to compare while playing, switched with Ctrl+B.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum BulletGlow {
    /// Only tracers; the bullets between them are plain brass that shows up
    /// where light falls on it.
    #[default]
    TracersOnly,
    /// Every bullet, tracers brightest.
    All,
}

fn toggle_bullet_glow(keyboard: Res<ButtonInput<KeyCode>>, mut glow: ResMut<BulletGlow>) {
    if keyboard.pressed(KeyCode::ControlLeft) && keyboard.just_pressed(KeyCode::KeyB) {
        *glow = match *glow {
            BulletGlow::TracersOnly => BulletGlow::All,
            BulletGlow::All => BulletGlow::TracersOnly,
        };
    }
}

/// Changes the one material all normal bullets share, so it also affects those in flight.
fn apply_bullet_glow(
    glow: Res<BulletGlow>,
    assets: Res<BulletAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if let Some(mut material) = materials.get_mut(&assets.material) {
        material.emissive = match *glow {
            BulletGlow::TracersOnly => LinearRgba::BLACK,
            BulletGlow::All => BULLET_GLOW,
        };
    }
}

fn load_bullet_assets(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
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
        // Its glow is set by `apply_bullet_glow`.
        material: materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 0.6, 0.22),
            metallic: 0.6,
            perceptual_roughness: 0.45,
            ..default()
        }),
        // Bright enough to bloom, but the light it casts is a separate point light.
        tracer_material: materials.add(StandardMaterial {
            base_color: Color::BLACK,
            emissive: TRACER_GLOW,
            ..default()
        }),
        trail_mesh: meshes.add(trail_mesh()),
        // Added on top of whatever is behind it, so black is invisible.
        trail_material: materials.add(StandardMaterial {
            base_color: TRACER_GLOW.into(),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            ..default()
        }),
    });
}

/// A streak that starts at the origin and thins and fades out along +Z, which is
/// behind a bullet flying forward.
pub fn trail_mesh() -> Mesh {
    let mesh = Cone {
        radius: TRAIL_RADIUS,
        height: TRAIL_LENGTH,
    }
    .mesh()
    .resolution(6)
    .anchor(ConeAnchor::Base)
    .build()
    .rotated_by(Quat::from_rotation_x(FRAC_PI_2));

    let colors: Vec<[f32; 4]> = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|positions| positions.as_float3())
        .unwrap_or_default()
        .iter()
        .map(|[_, _, z]| {
            let strength = 1.0 - z / TRAIL_LENGTH;
            [strength, strength, strength, 1.0]
        })
        .collect();
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

/// A bullet struck an enemy.
#[derive(Message)]
pub struct BulletHit {
    pub enemy: Entity,
    /// The way the bullet flew.
    pub dir: Vec3,
}

#[derive(Component)]
pub struct Bullet {
    /// The tower that fired it. May be gone by the time the bullet hits.
    pub source: Entity,
    pub dir: Vec3,
    pub speed: f32,
    pub damage: f32,
}

/// How far a bullet flies before it is despawned, in world units.
const BULLET_RANGE: f32 = 30.0;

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
    mut hits: MessageWriter<BulletHit>,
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
                source: bullet.source,
                target: enemy_entity,
                amount: bullet.damage,
            });

            hits.write(BulletHit {
                enemy: enemy_entity,
                dir: bullet.dir,
            });

            commands.entity(bullet_entity).despawn();
            break;
        }
    }
}

/// Spawns a bullet as a single entity (no scene).
///
/// A `tracer` also casts light and drags a glowing trail, which is a child entity.
pub fn spawn_bullet(
    commands: &mut Commands,
    assets: &BulletAssets,
    source: Entity,
    dir: Vec3,
    position: Vec3,
    speed: f32,
    damage: f32,
    size: f32,
    tracer: bool,
) {
    let target_transform = Transform::from_translation(position)
        .with_scale(Vec3::splat(size))
        .looking_to(dir, Vec3::Y);

    let mut bullet = commands.spawn((
        Bullet {
            source,
            dir,
            speed,
            damage,
        },
        Ttl::from_secs(BULLET_RANGE / speed),
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(if tracer {
            assets.tracer_material.clone()
        } else {
            assets.material.clone()
        }),
        // Something that glows has no business casting a shadow.
        NotShadowCaster,
        DespawnOnExit(GameState::Playing),
        target_transform,
    ));
    // The mesh's own bounds (the `Aabb` Bevy computes for it) are the hitbox.
    let id = bullet.id();
    bullet.insert(Hitbox(id));

    if tracer {
        bullet
            .insert(PointLight {
                color: TRACER_COLOR,
                intensity: TRACER_INTENSITY,
                range: TRACER_RANGE,
                ..default()
            })
            .with_child((
                Mesh3d(assets.trail_mesh.clone()),
                MeshMaterial3d(assets.trail_material.clone()),
                NotShadowCaster,
                // The trail is measured in world units; undo the bullet's scale.
                Transform::from_scale(Vec3::splat(1.0 / size)),
            ));
    }
}
