use bevy::prelude::*;

use crate::logistics::items::{Inbox, ItemKind, Outbox};

/// Passes items straight through. The buffers are large so a junction never
/// becomes the bottleneck of a busy line.
#[derive(Component)]
#[require(Inbox = Inbox::new(500, ItemKind::ALL), Outbox = Outbox::new(500))]
pub struct Splitter;
