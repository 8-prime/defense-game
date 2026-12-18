use bevy::prelude::*;

mod hex;
pub mod placement;

pub fn plugin(app: &mut App) {
    placement::plugin(app);
    hex::plugin(app);
}
