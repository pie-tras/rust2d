//! Loading screen, main menu and pause overlay.
//!
//! Menus are a vertical list of buttons. One is always selected: move the
//! selection with `MenuUp` / `MenuDown` (or by hovering with the mouse) and
//! activate it with `Confirm` (or a click).

use bevy::prelude::*;
use rust2d::prelude::*;

use crate::input::Action;

/// Menu screens and their transitions.
#[derive(Debug, Default)]
pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<MenuCommand>()
            .init_resource::<MenuSelection>()
            .add_observer(select_on_hover)
            .add_observer(activate_on_click)
            .add_systems(OnEnter(AppState::Loading), spawn_loading_screen)
            .add_systems(
                Update,
                update_loading_screen.run_if(in_state(AppState::Loading)),
            )
            .add_systems(OnEnter(AppState::MainMenu), spawn_main_menu)
            .add_systems(OnEnter(GamePhase::Paused), spawn_pause_menu)
            .add_systems(
                Update,
                (
                    pause.run_if(in_state(GamePhase::Running)),
                    resume.run_if(in_state(GamePhase::Paused)),
                )
                    .run_if(action_just_pressed(Action::Pause)),
            )
            .add_systems(
                Update,
                (
                    navigate_with_actions,
                    confirm_selection.run_if(action_just_pressed(Action::Confirm)),
                    apply_menu_commands,
                    style_buttons,
                )
                    .chain(),
            );
    }
}

/// What a menu button does.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
enum MenuCommand {
    StartGame,
    ExitApp,
    Resume,
    QuitToMenu,
}

/// A menu button and its position in the list.
#[derive(Component, Debug, Clone, Copy)]
struct MenuButton {
    command: MenuCommand,
    index: usize,
}

/// Index of the selected button in the open menu.
#[derive(Resource, Debug, Default)]
struct MenuSelection(usize);

#[derive(Component)]
struct LoadingText;

const BUTTON_IDLE: Color = Color::srgb(0.15, 0.15, 0.2);
const BUTTON_SELECTED: Color = Color::srgb(0.35, 0.3, 0.2);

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

fn button(text: &str, command: MenuCommand, index: usize) -> impl Bundle {
    (
        MenuButton { command, index },
        Node {
            width: px(240),
            padding: UiRect::axes(px(16), px(8)),
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(BUTTON_IDLE),
        children![label(text, 24.0)],
    )
}

fn spawn_loading_screen(mut commands: Commands) {
    commands.spawn((
        screen(AppState::Loading, Color::NONE),
        children![(LoadingText, label("Loading 0%", 24.0))],
    ));
}

fn update_loading_screen(queue: Res<LoadingQueue>, mut text: Single<&mut Text, With<LoadingText>>) {
    text.0 = format!("Loading {:.0}%", queue.displayed_progress() * 100.0);
}

fn spawn_main_menu(mut commands: Commands, mut selection: ResMut<MenuSelection>) {
    selection.0 = 0;
    commands.spawn((
        screen(AppState::MainMenu, Color::NONE),
        children![
            label("rust2d", 64.0),
            button("Start", MenuCommand::StartGame, 0),
            button("Quit", MenuCommand::ExitApp, 1),
        ],
    ));
}

fn spawn_pause_menu(mut commands: Commands, mut selection: ResMut<MenuSelection>) {
    selection.0 = 0;
    commands.spawn((
        screen(GamePhase::Paused, Color::srgba(0.0, 0.0, 0.0, 0.6)),
        children![
            label("Paused", 48.0),
            button("Resume", MenuCommand::Resume, 0),
            button("Quit to menu", MenuCommand::QuitToMenu, 1),
        ],
    ));
}

fn navigate_with_actions(
    actions: Res<ActionState<Action>>,
    buttons: Query<&MenuButton>,
    mut selection: ResMut<MenuSelection>,
) {
    let count = buttons.iter().count();
    if count == 0 {
        return;
    }
    if actions.just_pressed(Action::MenuDown) {
        selection.0 = (selection.0 + 1) % count;
    }
    if actions.just_pressed(Action::MenuUp) {
        selection.0 = (selection.0 + count - 1) % count;
    }
}

fn select_on_hover(
    event: On<PointerOver>,
    buttons: Query<&MenuButton>,
    mut selection: ResMut<MenuSelection>,
) {
    if let Ok(button) = buttons.get(event.entity) {
        selection.0 = button.index;
    }
}

fn activate_on_click(
    event: On<PointerClick>,
    buttons: Query<&MenuButton>,
    mut commands: MessageWriter<MenuCommand>,
) {
    if event.button != PointerButton::Primary {
        return;
    }
    if let Ok(button) = buttons.get(event.entity) {
        commands.write(button.command);
    }
}

fn confirm_selection(
    buttons: Query<&MenuButton>,
    selection: Res<MenuSelection>,
    mut commands: MessageWriter<MenuCommand>,
) {
    if let Some(button) = buttons.iter().find(|button| button.index == selection.0) {
        commands.write(button.command);
    }
}

fn apply_menu_commands(
    mut commands: MessageReader<MenuCommand>,
    mut app_state: ResMut<NextState<AppState>>,
    mut phase: ResMut<NextState<GamePhase>>,
    mut exit: MessageWriter<AppExit>,
) {
    for command in commands.read() {
        match command {
            MenuCommand::StartGame => app_state.set(AppState::InGame),
            MenuCommand::ExitApp => {
                exit.write(AppExit::Success);
            }
            MenuCommand::Resume => phase.set(GamePhase::Running),
            MenuCommand::QuitToMenu => app_state.set(AppState::MainMenu),
        }
    }
}

fn style_buttons(
    selection: Res<MenuSelection>,
    mut buttons: Query<(&MenuButton, &mut BackgroundColor)>,
) {
    for (button, mut background) in &mut buttons {
        let color = if button.index == selection.0 {
            BUTTON_SELECTED
        } else {
            BUTTON_IDLE
        };
        background.set_if_neq(BackgroundColor(color));
    }
}

fn pause(mut next: ResMut<NextState<GamePhase>>) {
    next.set(GamePhase::Paused);
}

fn resume(mut next: ResMut<NextState<GamePhase>>) {
    next.set(GamePhase::Running);
}
