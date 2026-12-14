//! Moving items between buildings: which ports connect, conveyor lines, and item transport.

use bevy::prelude::*;

mod debug;
pub mod items;
pub mod lines;
pub mod port_index;
pub mod production;
pub mod transport;

pub fn plugin(app: &mut App) {
    app.add_plugins((
        port_index::plugin,
        lines::plugin,
        transport::plugin,
        production::plugin,
        debug::plugin,
    ));
}
