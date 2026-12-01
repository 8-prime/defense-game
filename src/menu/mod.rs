use bevy::prelude::*;

mod game_over_menu;
mod game_won_menu;
mod start_menu;

pub fn plugin(app: &mut App) {
    game_over_menu::plugin(app);
    start_menu::plugin(app);
    game_won_menu::plugin(app);
}

#[derive(Component)]
pub struct MainMenuButton;
