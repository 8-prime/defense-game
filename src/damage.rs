use bevy::{
    app::{App, Update},
    ecs::{
        component::Component,
        entity::Entity,
        message::{Message, MessageReader},
        schedule::IntoScheduleConfigs,
        system::{Commands, Query},
    },
    state::condition::in_state,
};

use crate::{state::GameState, towers::stats::TowerStats};

pub fn plugin(app: &mut App) {
    app.add_message::<DamageMessage>();
    // apply_damage
    app.add_systems(
        Update,
        (apply_damage, handle_deaths)
            .chain()
            .run_if(in_state(GameState::Playing)),
    );
}

#[derive(Component)]
pub struct Health(pub f32);

#[derive(Message)]
pub struct DamageMessage {
    /// The tower that gets the credit, if it still stands.
    pub source: Entity,
    pub target: Entity,
    pub amount: f32,
}

pub fn apply_damage(
    mut messages: MessageReader<DamageMessage>,
    mut health: Query<&mut Health>,
    mut stats: Query<&mut TowerStats>,
) {
    for message in messages.read() {
        let Ok(mut hp) = health.get_mut(message.target) else {
            continue;
        };
        // Several hits can land before a dead enemy is gone, so there may be nothing left.
        let dealt = message.amount.min(hp.0.max(0.0));
        hp.0 -= message.amount;

        if let Ok(mut stats) = stats.get_mut(message.source) {
            stats.damage += f64::from(dealt);
        }
    }
}

pub fn handle_deaths(entities: Query<(Entity, &Health)>, mut commands: Commands) {
    for (entity, health) in &entities {
        if health.0 <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::{message::Messages, system::RunSystemOnce, world::World};

    use super::*;

    #[test]
    fn towers_are_credited_for_the_health_they_took() {
        let mut world = World::new();
        world.init_resource::<Messages<DamageMessage>>();
        let target = world.spawn(Health(100.0)).id();
        let [first, second, destroyed] = [(); 3].map(|()| world.spawn(TowerStats::default()).id());
        world.despawn(destroyed);

        for (source, amount) in [
            (first, 30.0),
            (destroyed, 20.0),
            (second, 80.0),
            // Already dead by now.
            (first, 30.0),
        ] {
            world.write_message(DamageMessage {
                source,
                target,
                amount,
            });
        }
        world.run_system_once(apply_damage).unwrap();

        let damage = |tower| world.get::<TowerStats>(tower).unwrap().damage;
        assert_eq!(damage(first), 30.0);
        assert_eq!(damage(second), 50.0, "overkill doesn't count");
        assert_eq!(world.get::<Health>(target).unwrap().0, -60.0);
    }
}
