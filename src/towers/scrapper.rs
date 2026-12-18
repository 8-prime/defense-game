use bevy::prelude::*;

use crate::{
    currency::Currency,
    logistics::{
        items::{Inbox, ItemKind},
        transport::LogisticsStep,
    },
};

/// Takes any item in and turns it into resources.
#[derive(Component)]
#[require(Inbox = Inbox::new(1000, ItemKind::ALL))]
pub struct Scrapper;

pub fn plugin(app: &mut App) {
    app.add_systems(FixedUpdate, scrap_items.in_set(LogisticsStep::Process));
}

pub fn scrap_items(scrappers: Query<&mut Inbox, With<Scrapper>>, mut currency: ResMut<Currency>) {
    for mut inbox in scrappers {
        let worth: u64 = inbox
            .counts()
            .stacks()
            .map(|s| Currency::worth(s.kind).saturating_mul(s.count as u64))
            .sum();

        inbox.clear_all();
        currency.deposit(worth);
    }
}
