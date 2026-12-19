use bevy::prelude::*;

mod bullet;
mod camera;
mod construction;
mod core;
mod currency;
mod damage;
mod debug;
mod enemies;
mod explosion;
mod grid;
mod hitbox;
mod hud;
mod input;
mod levels;
mod lighting;
mod logistics;
mod menu;
mod paths;
mod random;
mod shell;
mod state;
mod towers;

pub fn plugin(app: &mut App) {
    app.add_plugins((
        levels::plugin,
        damage::plugin,
        enemies::plugin,
        bullet::plugin,
        state::plugin,
        towers::plugin,
        construction::plugin,
        camera::plugin,
        debug::plugin,
        currency::plugin,
        menu::plugin,
        grid::plugin,
        hud::plugin,
        input::plugin,
        logistics::plugin,
    ))
    // A tuple of plugins ends at 15.
    .add_plugins((lighting::plugin, shell::plugin, explosion::plugin));
}
