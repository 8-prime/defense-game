//! What a bullet does to an enemy, for the eye.
//!
//! Borrowed from anime: for two very short "impact frames" the enemy is nothing but a
//! white shape, then a black one in front of red speed lines. On top of that
//! the body gives way and wobbles back, and the hit lights up the dark for a moment.
//!
//! Only the visible model reacts. The enemy itself, and with it the hitbox, stays put.

use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};

use crate::{
    bullet::BulletHit,
    damage::{Health, apply_damage, handle_deaths},
    enemies::Enemy,
    random::VisualRng,
    state::GameState,
};

/// How long the white and the black frame last.
const HIT_FRAMES: [f32; 2] = [0.034, 0.034];
const KILL_FRAMES: [f32; 2] = [0.034, 0.05];
/// Under constant fire an enemy only gets new impact frames this often; hits in between
/// just make it wobble and light up. Otherwise it would flicker without pause.
const FRAMES_EVERY_SECS: f32 = 0.25;

/// In a horde many of these show at once, so they barely bloom. The muzzles and tracers
/// are what should shine.
const WHITE_FRAME: LinearRgba = LinearRgba::rgb(1.0, 0.8, 0.6);
const WHITE_LINES: LinearRgba = LinearRgba::rgb(0.95, 0.6, 0.34);
const RED_LINES: LinearRgba = LinearRgba::rgb(1.1, 0.05, 0.02);

/// Columns of `impact_lines.png`, each a variation. Rows: hit, kill.
const LINE_VARIATIONS: u32 = 4;
/// Side lengths of the speed lines, in world units.
const HIT_LINES_SIZE: f32 = 2.2;
const KILL_LINES_SIZE: f32 = 3.0;
/// How many speed lines there can be at once. Beyond that, hits and kills go without, so
/// the effects don't pile up the more enemies there are.
const MAX_LINES: usize = 10;
/// Below the top of an enemy, so its silhouette covers the middle.
const LINES_HEIGHT: f32 = 0.12;
/// A killed enemy swells for its last frames.
const KILL_SWELL: f32 = 1.15;

/// How hard the body springs back into shape, and how quickly it calms down.
const STIFFNESS: f32 = 420.0;
const DAMPING: f32 = 13.0;
/// Speed a hit gives the body, in world units per second.
const PUSH: f32 = 5.0;
const SQUASH: f32 = 7.0;
/// Limits for a body under constant fire.
const MAX_PUSH: f32 = 0.3;
const MAX_SQUASH: f32 = 0.4;

const LIGHT_COLOR: Color = Color::srgb(1.0, 0.62, 0.3);
const HIT_LIGHT: f32 = 50_000.0;
const KILL_LIGHT: f32 = 160_000.0;
/// Seconds until about a third of the light is left.
const LIGHT_FADE_SECS: f32 = 0.07;

#[derive(Resource)]
struct ImpactAssets {
    hit_lines: Vec<Handle<Mesh>>,
    kill_lines: Vec<Handle<Mesh>>,
    white_lines: Handle<StandardMaterial>,
    red_lines: Handle<StandardMaterial>,
    white: Handle<StandardMaterial>,
    black: Handle<StandardMaterial>,
}

/// The parts of an enemy that react to hits. Added once its model has loaded.
#[derive(Component)]
pub struct EnemyParts {
    /// The node that moves.
    body: Entity,
    /// The entity with the mesh, and what it normally looks like.
    model: Entity,
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    light: Entity,
}

/// Shows an entity in one material, then another, then goes back or despawns it.
#[derive(Component)]
struct ImpactFrames {
    age: f32,
    secs: [f32; 2],
    second: Handle<StandardMaterial>,
    /// The material to go back to. Without one, the entity only exists for its frames.
    after: Option<Handle<StandardMaterial>>,
}

/// How far the body is out of shape, and how fast that changes.
#[derive(Component, Default)]
pub struct Wobble {
    push: Vec3,
    push_speed: Vec3,
    squash: f32,
    squash_speed: f32,
}

impl Wobble {
    fn hit(&mut self, dir: Vec3) {
        self.push_speed += dir * PUSH;
        self.squash_speed += SQUASH;
    }

    fn advance(&mut self, secs: f32) {
        self.push_speed += (-STIFFNESS * self.push - DAMPING * self.push_speed) * secs;
        self.push = (self.push + self.push_speed * secs).clamp_length_max(MAX_PUSH);
        self.squash_speed += (-STIFFNESS * self.squash - DAMPING * self.squash_speed) * secs;
        self.squash = (self.squash + self.squash_speed * secs).clamp(-MAX_SQUASH, MAX_SQUASH);
    }

    fn is_calm(&self) -> bool {
        self.push.length_squared() < 1e-6
            && self.push_speed.length_squared() < 1e-4
            && self.squash.abs() < 1e-3
            && self.squash_speed.abs() < 1e-2
    }

    /// Flatter means wider, so the body seems to keep its volume.
    fn transform(&self) -> Transform {
        let wider = 1.0 + self.squash * 0.6;
        Transform::from_translation(self.push).with_scale(Vec3::new(
            wider,
            1.0 - self.squash,
            wider,
        ))
    }
}

/// Marks speed lines, to count them.
#[derive(Component)]
struct SpeedLines;

/// A light that goes out by itself.
#[derive(Component)]
struct Afterglow {
    despawn: bool,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, load_impact_assets);
    app.add_systems(
        Update,
        (
            resolve_enemy_parts,
            play_impact_frames,
            show_hits,
            show_kills.after(apply_damage).before(handle_deaths),
            wobble,
            fade_lights,
        )
            .chain()
            .run_if(in_state(GameState::Playing)),
    );
}

fn load_impact_assets(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let texture = asset_server.load("impact_lines.png");
    let mut lines = |color: LinearRgba| {
        materials.add(StandardMaterial {
            base_color: color.into(),
            base_color_texture: Some(texture.clone()),
            unlit: true,
            // Added on top of whatever is behind it, so the black background is invisible.
            alpha_mode: AlphaMode::Add,
            ..default()
        })
    };
    let (white_lines, red_lines) = (lines(WHITE_LINES), lines(RED_LINES));
    let mut flat = |color: LinearRgba| {
        materials.add(StandardMaterial {
            base_color: color.into(),
            unlit: true,
            ..default()
        })
    };
    let (white, black) = (flat(WHITE_FRAME), flat(LinearRgba::BLACK));
    let mut quads = |row: u32, size: f32| {
        (0..LINE_VARIATIONS)
            .map(|column| meshes.add(lines_quad(column, row, size)))
            .collect()
    };
    commands.insert_resource(ImpactAssets {
        hit_lines: quads(0, HIT_LINES_SIZE),
        kill_lines: quads(1, KILL_LINES_SIZE),
        white_lines,
        red_lines,
        white,
        black,
    });
}

/// A quad lying flat, facing up, showing one cell of the texture. What points right in
/// the texture points along -Z.
fn lines_quad(column: u32, row: u32, size: f32) -> Mesh {
    let (left, right) = (
        column as f32 / LINE_VARIATIONS as f32,
        (column + 1) as f32 / LINE_VARIATIONS as f32,
    );
    let (top, bottom) = (row as f32 / 2.0, (row + 1) as f32 / 2.0);
    Plane3d::new(Vec3::Y, Vec2::splat(size / 2.0))
        .mesh()
        .build()
        // In the order of the plane's corners: (-x, -z), (+x, -z), (-x, +z), (+x, +z).
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_UV_0,
            vec![[right, top], [right, bottom], [left, top], [left, bottom]],
        )
}

fn resolve_enemy_parts(
    mut commands: Commands,
    enemies: Query<Entity, (With<Enemy>, Without<EnemyParts>)>,
    children: Query<&Children>,
    names: Query<&Name>,
    models: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>)>,
) {
    for enemy in &enemies {
        let Some(body) = children
            .iter_descendants(enemy)
            .find(|&node| names.get(node).is_ok_and(|name| name.as_str() == "Enemy"))
        else {
            continue;
        };
        // The mesh might be on the named node itself or on one of its descendants.
        let Some((model, (mesh, material))) = std::iter::once(body)
            .chain(children.iter_descendants(body))
            .find_map(|node| Some((node, models.get(node).ok()?)))
        else {
            continue;
        };

        let light = commands
            .spawn((
                Afterglow { despawn: false },
                point_light(0.0),
                Visibility::Hidden,
                ChildOf(enemy),
                DespawnOnExit(GameState::Playing),
            ))
            .id();
        // Enemies can be despawned by others at any time, hence `try_` here and below.
        commands.entity(enemy).try_insert((
            EnemyParts {
                body,
                model,
                mesh: mesh.0.clone(),
                material: material.0.clone(),
                light,
            },
            Wobble::default(),
        ));
    }
}

fn point_light(intensity: f32) -> PointLight {
    PointLight {
        color: LIGHT_COLOR,
        intensity,
        range: 6.0,
        ..default()
    }
}

fn show_hits(
    mut commands: Commands,
    mut hits: MessageReader<BulletHit>,
    mut enemies: Query<(&EnemyParts, &mut Wobble)>,
    mut lights: Query<(&mut PointLight, &mut Transform, &mut Visibility), With<Afterglow>>,
    in_frames: Query<(), With<ImpactFrames>>,
    centers: Query<&GlobalTransform>,
    lines: Query<(), With<SpeedLines>>,
    assets: Res<ImpactAssets>,
    mut rng: Local<VisualRng>,
) {
    // Frames that were started by an earlier hit of this very update.
    let mut started = Vec::new();
    let mut line_count = lines.iter().count();

    for hit in hits.read() {
        let Ok((parts, mut wobble)) = enemies.get_mut(hit.enemy) else {
            continue;
        };
        wobble.hit(hit.dir);
        if let Ok((mut light, mut transform, mut visibility)) = lights.get_mut(parts.light) {
            light.intensity = HIT_LIGHT;
            // On the side the bullet came from, so the hit side lights up.
            transform.translation = Vec3::Y * 1.1 - hit.dir * 0.7;
            visibility.set_if_neq(Visibility::Inherited);
        }

        if in_frames.contains(parts.model) || started.contains(&parts.model) {
            continue;
        }
        started.push(parts.model);
        let Ok(center) = centers.get(hit.enemy) else {
            continue;
        };
        commands.entity(parts.model).try_insert((
            MeshMaterial3d(assets.white.clone()),
            ImpactFrames {
                age: 0.0,
                secs: HIT_FRAMES,
                second: assets.black.clone(),
                after: Some(parts.material.clone()),
            },
        ));
        if line_count >= MAX_LINES {
            continue;
        }
        line_count += 1;
        let variation = rng.next_u32() % LINE_VARIATIONS;
        commands.spawn(speed_lines(
            &assets,
            assets.hit_lines[variation as usize].clone(),
            HIT_FRAMES,
            Transform::from_translation(center.translation() + Vec3::Y * LINES_HEIGHT)
                .looking_to(hit.dir, Vec3::Y),
        ));
    }
}

fn show_kills(
    mut commands: Commands,
    enemies: Query<(&Health, &GlobalTransform, &EnemyParts), (With<Enemy>, Changed<Health>)>,
    models: Query<&GlobalTransform>,
    lines: Query<(), With<SpeedLines>>,
    assets: Res<ImpactAssets>,
    mut rng: Local<VisualRng>,
) {
    let mut line_count = lines.iter().count();
    for (health, center, parts) in &enemies {
        if health.0 > 0.0 {
            continue;
        }
        let center = center.translation();
        commands.spawn((
            Afterglow { despawn: true },
            point_light(KILL_LIGHT),
            Transform::from_translation(center + Vec3::Y * 1.5),
            DespawnOnExit(GameState::Playing),
        ));

        if line_count < MAX_LINES {
            line_count += 1;
            let variation = rng.next_u32() % LINE_VARIATIONS;
            let turn = Quat::from_rotation_y(rng.range(0.0, std::f32::consts::TAU));
            commands.spawn(speed_lines(
                &assets,
                assets.kill_lines[variation as usize].clone(),
                KILL_FRAMES,
                Transform::from_translation(center + Vec3::Y * LINES_HEIGHT).with_rotation(turn),
            ));
        }

        // The enemy is gone right away; what freezes in its place is a copy of its model.
        if let Ok(model) = models.get(parts.model) {
            let mut transform = model.compute_transform();
            transform.scale *= KILL_SWELL;
            commands.spawn((
                Mesh3d(parts.mesh.clone()),
                MeshMaterial3d(assets.white.clone()),
                ImpactFrames {
                    age: 0.0,
                    secs: KILL_FRAMES,
                    second: assets.black.clone(),
                    after: None,
                },
                transform,
                NotShadowCaster,
                DespawnOnExit(GameState::Playing),
            ));
        }
    }
}

fn speed_lines(
    assets: &ImpactAssets,
    mesh: Handle<Mesh>,
    secs: [f32; 2],
    transform: Transform,
) -> impl Bundle {
    (
        SpeedLines,
        Mesh3d(mesh),
        MeshMaterial3d(assets.white_lines.clone()),
        ImpactFrames {
            age: 0.0,
            secs,
            second: assets.red_lines.clone(),
            after: None,
        },
        transform,
        NotShadowCaster,
        NotShadowReceiver,
        DespawnOnExit(GameState::Playing),
    )
}

fn play_impact_frames(
    mut commands: Commands,
    time: Res<Time>,
    mut entities: Query<(
        Entity,
        &mut ImpactFrames,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    for (entity, mut frames, mut material) in &mut entities {
        frames.age += time.delta_secs();
        if frames.age < frames.secs[0] {
            continue;
        }
        let over = frames.age >= frames.secs[0] + frames.secs[1];
        let next = match &frames.after {
            _ if !over => &frames.second,
            Some(after) => after,
            None => {
                commands.entity(entity).try_despawn();
                continue;
            }
        };
        if material.0 != *next {
            material.0 = next.clone();
        }
        // Until it is removed, hits don't start new frames.
        if over && frames.age >= FRAMES_EVERY_SECS {
            commands.entity(entity).try_remove::<ImpactFrames>();
        }
    }
}

fn wobble(
    time: Res<Time>,
    mut enemies: Query<(&EnemyParts, &mut Wobble)>,
    mut transforms: Query<&mut Transform>,
) {
    // After a long frame, a stiff spring would overshoot and never calm down.
    let secs = time.delta_secs().min(1.0 / 30.0);
    for (parts, mut wobble) in &mut enemies {
        if wobble.is_calm() {
            continue;
        }
        wobble.advance(secs);
        if let Ok(mut transform) = transforms.get_mut(parts.body) {
            *transform = wobble.transform();
        }
    }
}

fn fade_lights(
    mut commands: Commands,
    time: Res<Time>,
    mut lights: Query<(Entity, &Afterglow, &mut PointLight, &mut Visibility)>,
) {
    let fade = (-time.delta_secs() / LIGHT_FADE_SECS).exp();
    for (entity, afterglow, mut light, mut visibility) in &mut lights {
        if light.intensity > 500.0 {
            light.intensity *= fade;
        } else if afterglow.despawn {
            commands.entity(entity).try_despawn();
        } else {
            // Hidden lights cost nothing to render.
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_body_swings_and_calms_down() {
        let mut body = Wobble::default();
        body.hit(Vec3::X);
        let (mut furthest, mut back) = (0.0_f32, 0.0_f32);
        for _ in 0..60 {
            body.advance(1.0 / 60.0);
            furthest = furthest.max(body.push.x);
            back = back.min(body.push.x);
        }
        assert!(furthest > 0.1, "barely moved: {furthest}");
        assert!(back < -0.01, "never swung back: {back}");
        assert!(body.is_calm());
    }

    #[test]
    fn constant_fire_stays_in_bounds_at_low_frame_rates() {
        let mut body = Wobble::default();
        for _ in 0..300 {
            body.hit(Vec3::X);
            body.hit(Vec3::X);
            body.advance(1.0 / 30.0);
            assert!(body.push.length() <= MAX_PUSH + 1e-4);
            assert!(body.squash.abs() <= MAX_SQUASH);
        }
    }
}
