use bevy::prelude::*;

mod hex;
pub mod placement;
pub mod ui;

pub fn plugin(app: &mut App) {
    ui::plugin(app);
    placement::plugin(app);
    hex::plugin(app);
}
