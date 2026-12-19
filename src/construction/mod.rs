use bevy::prelude::*;

mod destruction;
mod hex;
pub mod placement;
pub mod routing;

pub fn plugin(app: &mut App) {
    placement::plugin(app);
    routing::plugin(app);
    destruction::plugin(app);
    hex::plugin(app);
}
