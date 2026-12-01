use bevy::{prelude::*, ui::Pressed, ui_widgets::Button};

use crate::{
    menu::{MainMenuButton, start_menu::StartGameButton},
    state::GameState,
};

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(GameState::GameWon), setup_game_won_menu);
    app.add_systems(Update, handle_main_menu_button);
}

pub fn setup_game_won_menu(mut commands: Commands) {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                ..default()
            },
            DespawnOnExit(GameState::GameWon),
        ))
        .with_children(|parent| {
            parent
                .spawn((Node {
                    width: Val::Px(200.0),
                    height: Val::Px(60.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },))
                .with_child((Text::new("You won!"), TextFont::from_font_size(24.0)));
            parent
                .spawn((
                    Button,
                    StartGameButton,
                    Node {
                        width: Val::Px(200.0),
                        height: Val::Px(60.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                ))
                .with_child((Text::new("Start New Game"), TextFont::from_font_size(24.0)));
            parent
                .spawn((
                    Button,
                    MainMenuButton,
                    Node {
                        width: Val::Px(200.0),
                        height: Val::Px(60.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                ))
                .with_child((Text::new("Main Menu"), TextFont::from_font_size(24.0)));
        });
}

pub fn handle_main_menu_button(
    buttons: Query<Has<Pressed>, With<MainMenuButton>>,
    mut game_state: ResMut<NextState<GameState>>,
) {
    for button in buttons {
        if button {
            game_state.set(GameState::MainMenu);
        }
    }
}
