use bevy::prelude::*;

use crate::{
    currency::{Currency, setup_currency},
    state::GameState,
};

pub fn plugin(app: &mut App) {
    app.add_systems(
        OnEnter(GameState::Playing),
        spawn_currency_ui.after(setup_currency),
    );
    app.add_systems(
        Update,
        update_currency_ui
            .after(setup_currency)
            .run_if(in_state(GameState::Playing)),
    );
}

#[derive(Component)]
pub struct CurrencyUi;

#[derive(Component)]
pub struct CurrencyText;

pub fn update_currency_ui(
    currency: Res<Currency>,
    mut text: Single<&mut Text, With<CurrencyText>>,
) {
    if !currency.is_changed() {
        return;
    }

    **text = Text::new(format!("Currency: {}", currency.0));
}

pub fn spawn_currency_ui(mut commands: Commands, currency: Res<Currency>) {
    commands
        .spawn((
            CurrencyUi,
            Name::new("Currency UI"),
            Node {
                position_type: PositionType::Absolute,
                top: px(0),
                right: px(0),
                width: px(150),
                height: px(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: px(12),
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.05, 0.07, 0.9)),
            DespawnOnExit(GameState::Playing),
        ))
        .with_child((
            Name::new("Currency info"),
            CurrencyText,
            Text::new(format!("Currency: {}", currency.0)),
            TextFont::from_font_size(18.0),
            TextColor(Color::WHITE),
            Node {
                bottom: px(15),
                right: px(15),
                ..default()
            },
        ));
}
