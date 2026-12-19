use bevy::prelude::*;

use crate::construction::placement::PlacementState;

pub fn plugin(app: &mut App) {
    app.init_state::<GameState>()
        .add_sub_state::<InGameState>()
        .add_sub_state::<PhaseState>()
        .add_sub_state::<InteractionMode>();
    app.add_systems(Update, handle_escape.run_if(in_state(GameState::Playing)));
}

#[derive(Resource, States, Debug, Clone, PartialEq, Eq, Hash)]
pub enum GameState {
    MainMenu,
    Playing,
    GameOver,
    GameWon,
}

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Hash, SubStates)]
#[source(GameState = GameState::Playing)]
pub enum InGameState {
    #[default]
    Running,
    Paused,
}

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Hash, SubStates)]
#[source(GameState = GameState::Playing)]
pub enum PhaseState {
    #[default]
    Preparing,
    Active,
}

/// What a press on the world means right now.
///
/// Changes apply after every handler has seen the press, so one press can't
/// trigger the actions of two modes.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Hash, SubStates)]
#[source(GameState = GameState::Playing)]
pub enum InteractionMode {
    #[default]
    Normal,
    /// A building is picked and waits for a spot. See `construction::placement`.
    Placing,
    /// Presses remove buildings until the mode is left. See `construction::destruction`.
    Destroying,
}

impl Default for GameState {
    fn default() -> Self {
        GameState::MainMenu
    }
}

#[derive(Resource)]
pub struct LevelState {
    pub index: u64,
    pub timer: Timer,
}

pub fn handle_escape(
    input: Res<ButtonInput<KeyCode>>,
    current_state: Res<State<InGameState>>,
    mut next_state: ResMut<NextState<InGameState>>,
    mut placement: ResMut<PlacementState>,
    interaction: Res<State<InteractionMode>>,
    mut next_interaction: ResMut<NextState<InteractionMode>>,
) {
    if !input.just_pressed(KeyCode::Escape) {
        return;
    }

    // Dropping a started conveyor route and leaving destruction come before pausing.
    if placement.cancel_route() {
        return;
    }
    if *interaction.get() == InteractionMode::Destroying {
        next_interaction.set(InteractionMode::Normal);
        return;
    }

    next_state.set(match current_state.get() {
        InGameState::Running => InGameState::Paused,
        InGameState::Paused => InGameState::Running,
    });
}
