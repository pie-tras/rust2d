//! Top-level game state machine.
//!
//! ```text
//! AppState::Loading ──► AppState::MainMenu ◄──► AppState::InGame
//!                                                  └─ GamePhase::Running ◄──► GamePhase::Paused
//! ```
//!
//! - [`AppState`] is the coarse screen the app is on.
//! - [`GamePhase`] only exists while in [`AppState::InGame`]; it is created as
//!   [`GamePhase::Running`] every time a game starts and removed when it ends.
//! - [`Simulating`] is computed from the two and is the run condition for
//!   anything that advances the game world (movement, AI, mining, physics).
//!   Put those systems in [`GameplaySystems`] and they stop while paused.
//!
//! Entities can be tied to a state with [`DespawnOnExit`] so they are cleaned
//! up automatically, e.g. `DespawnOnExit(AppState::InGame)` for the world.

use bevy::prelude::*;

/// The coarse screen the application is on.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Reflect)]
pub enum AppState {
    /// Waiting for everything in the [`LoadingQueue`](crate::loading::LoadingQueue).
    #[default]
    Loading,
    /// Title / main menu.
    MainMenu,
    /// A game session is active.
    InGame,
}

/// Whether the active game session is running or paused.
#[derive(SubStates, Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Reflect)]
#[source(AppState = AppState::InGame)]
pub enum GamePhase {
    /// The world simulation is advancing.
    #[default]
    Running,
    /// The world is frozen, typically behind a pause menu.
    Paused,
}

/// Exists only while a game session is active and not paused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Simulating;

impl ComputedStates for Simulating {
    type SourceStates = Option<GamePhase>;

    fn compute(phase: Option<GamePhase>) -> Option<Self> {
        (phase == Some(GamePhase::Running)).then_some(Self)
    }
}

/// Systems that advance the game world. Only runs while [`Simulating`].
///
/// Configured in [`Update`] and [`FixedUpdate`].
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GameplaySystems;

/// Registers the states and the [`GameplaySystems`] run condition.
#[derive(Debug, Default)]
pub struct StatePlugin;

impl Plugin for StatePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>()
            .add_sub_state::<GamePhase>()
            .add_computed_state::<Simulating>()
            .configure_sets(Update, GameplaySystems.run_if(in_state(Simulating)))
            .configure_sets(FixedUpdate, GameplaySystems.run_if(in_state(Simulating)))
            .add_systems(
                Update,
                (log_transitions::<AppState>, log_transitions::<GamePhase>),
            );
    }
}

fn log_transitions<S: States>(mut transitions: MessageReader<StateTransitionEvent<S>>) {
    for transition in transitions.read() {
        if transition.exited == transition.entered {
            continue;
        }
        debug!(
            "{}: {:?} -> {:?}",
            ShortName::of::<S>(),
            transition.exited,
            transition.entered
        );
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, StatePlugin));
        app.update();
        app
    }

    fn set_state<S: bevy::state::state::FreelyMutableState>(app: &mut App, state: S) {
        app.world_mut().resource_mut::<NextState<S>>().set(state);
        app.update();
    }

    #[test]
    fn game_phase_only_exists_in_game() {
        let mut app = app();
        assert!(app.world().get_resource::<State<GamePhase>>().is_none());

        set_state(&mut app, AppState::InGame);
        assert_eq!(
            **app.world().resource::<State<GamePhase>>(),
            GamePhase::Running
        );

        set_state(&mut app, AppState::MainMenu);
        assert!(app.world().get_resource::<State<GamePhase>>().is_none());
    }

    #[test]
    fn simulating_stops_while_paused() {
        let mut app = app();
        set_state(&mut app, AppState::InGame);
        assert!(app.world().get_resource::<State<Simulating>>().is_some());

        set_state(&mut app, GamePhase::Paused);
        assert!(app.world().get_resource::<State<Simulating>>().is_none());

        set_state(&mut app, GamePhase::Running);
        assert!(app.world().get_resource::<State<Simulating>>().is_some());
    }

    #[test]
    fn new_session_starts_unpaused() {
        let mut app = app();
        set_state(&mut app, AppState::InGame);
        set_state(&mut app, GamePhase::Paused);
        set_state(&mut app, AppState::MainMenu);
        set_state(&mut app, AppState::InGame);
        assert_eq!(
            **app.world().resource::<State<GamePhase>>(),
            GamePhase::Running
        );
    }
}
