use bevy::prelude::*;

mod hex;
mod placement;
mod ui;

pub fn plugin(app: &mut App) {
    ui::plugin(app);
    placement::plugin(app);
    hex::plugin(app);
}
