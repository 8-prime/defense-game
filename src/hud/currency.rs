use bevy::prelude::*;

use crate::{currency::Currency, hud::theme, state::GameState};

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        update_currency_text.run_if(in_state(GameState::Playing)),
    );
}

#[derive(Component)]
struct CurrencyText;

pub fn spawn_currency(bar: &mut ChildSpawnerCommands, currency: &Currency) {
    bar.spawn((
        Name::new("Currency"),
        Node {
            // Wide enough that the bar doesn't jump around while the amount grows.
            min_width: px(116),
            padding: UiRect::horizontal(px(12)),
            align_items: AlignItems::Center,
            column_gap: px(12),
            ..default()
        },
    ))
    .with_children(|row| {
        row.spawn(theme::currency_gem(14.0));
        row.spawn((
            CurrencyText,
            Text::new(currency.0.to_string()),
            TextFont::from_font_size(26.0),
            TextColor(theme::TEXT),
        ));
    });
}

fn update_currency_text(currency: Res<Currency>, mut text: Single<&mut Text, With<CurrencyText>>) {
    if !currency.is_changed() {
        return;
    }

    text.0 = currency.0.to_string();
}
