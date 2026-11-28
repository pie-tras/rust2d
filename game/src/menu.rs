//! Loading screen, main menu and pause overlay.
//!
//! Placeholder text-only UI until there is a real menu design.

use bevy::prelude::*;
use rust2d::prelude::*;

use crate::input::{confirm_pressed, pause_pressed, quit_pressed};

/// Menu screens and their transitions.
#[derive(Debug, Default)]
pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::Loading), spawn_loading_screen)
            .add_systems(
                Update,
                update_loading_screen.run_if(in_state(AppState::Loading)),
            )
            .add_systems(OnEnter(AppState::MainMenu), spawn_main_menu)
            .add_systems(
                Update,
                (
                    start_game.run_if(confirm_pressed),
                    exit_app.run_if(pause_pressed),
                    exit_app.run_if(quit_pressed),
                )
                    .run_if(in_state(AppState::MainMenu)),
            )
            .add_systems(OnEnter(GamePhase::Paused), spawn_pause_menu)
            .add_systems(
                Update,
                (
                    pause.run_if(in_state(GamePhase::Running)),
                    resume.run_if(in_state(GamePhase::Paused)),
                )
                    .run_if(pause_pressed),
            )
            .add_systems(
                Update,
                (
                    resume.run_if(confirm_pressed),
                    quit_to_menu.run_if(quit_pressed),
                )
                    .run_if(in_state(GamePhase::Paused)),
            );
    }
}

#[derive(Component)]
struct LoadingText;

/// A full-screen centered column, despawned when leaving `state`.
fn screen<S: States>(state: S, background: Color) -> impl Bundle {
    (
        DespawnOnExit(state),
        Node {
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(12),
            ..default()
        },
        BackgroundColor(background),
    )
}

fn label(text: &str, size: f32) -> impl Bundle {
    (Text::new(text), TextFont::from_font_size(size))
}

fn spawn_loading_screen(mut commands: Commands) {
    commands.spawn((
        screen(AppState::Loading, Color::NONE),
        children![(LoadingText, label("Loading 0%", 24.0))],
    ));
}

fn update_loading_screen(queue: Res<LoadingQueue>, mut text: Single<&mut Text, With<LoadingText>>) {
    text.0 = format!("Loading {:.0}%", queue.progress() * 100.0);
}

fn spawn_main_menu(mut commands: Commands) {
    commands.spawn((
        screen(AppState::MainMenu, Color::NONE),
        children![
            label("rust2d", 64.0),
            label("Enter / (A)  start", 24.0),
            label("Esc / (Start)  quit", 24.0),
            label("F11 / Alt+Enter  toggle fullscreen", 16.0),
        ],
    ));
}

fn spawn_pause_menu(mut commands: Commands) {
    commands.spawn((
        screen(GamePhase::Paused, Color::srgba(0.0, 0.0, 0.0, 0.6)),
        children![
            label("Paused", 48.0),
            label("Esc / Enter  resume", 24.0),
            label("Q / (Select)  quit to menu", 24.0),
        ],
    ));
}

fn start_game(mut next: ResMut<NextState<AppState>>) {
    next.set(AppState::InGame);
}

fn quit_to_menu(mut next: ResMut<NextState<AppState>>) {
    next.set(AppState::MainMenu);
}

fn pause(mut next: ResMut<NextState<GamePhase>>) {
    next.set(GamePhase::Paused);
}

fn resume(mut next: ResMut<NextState<GamePhase>>) {
    next.set(GamePhase::Running);
}

fn exit_app(mut exit: MessageWriter<AppExit>) {
    exit.write(AppExit::Success);
}
