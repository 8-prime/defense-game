//! Moving items between buildings: which ports connect, conveyor lines, and item transport.

use bevy::prelude::*;

mod debug;
pub mod port_index;

pub fn plugin(app: &mut App) {
    app.add_plugins((port_index::plugin, debug::plugin));
}
