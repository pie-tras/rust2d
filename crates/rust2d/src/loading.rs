//! Asset loading during [`AppState::Loading`].
//!
//! Anything that must be ready before the main menu is added to the
//! [`LoadingQueue`]: the asset manifest
//! ([`ManifestAppExt`](crate::manifest::ManifestAppExt)) and input bindings
//! ([`InputActionAppExt`](crate::input::InputActionAppExt)) do this for you.
//! The app stays in [`AppState::Loading`] until every queued asset (and its
//! dependencies) has finished loading and a minimum time has passed, then
//! moves to [`AppState::MainMenu`]. The minimum keeps the loading screen from
//! flashing by; [`LoadingQueue::displayed_progress`] eases over that time.

use std::time::Duration;

use bevy::{
    asset::{RecursiveDependencyLoadState, UntypedAssetId},
    prelude::*,
};

use crate::state::AppState;

/// Assets still being waited on.
#[derive(Resource, Debug, Default)]
pub struct LoadingQueue {
    pending: Vec<UntypedAssetId>,
    total: usize,
    elapsed: Duration,
    min_duration: Duration,
}

impl LoadingQueue {
    /// Adds assets to wait for.
    pub fn extend(&mut self, ids: impl IntoIterator<Item = UntypedAssetId>) {
        let before = self.pending.len();
        self.pending.extend(ids);
        self.total += self.pending.len() - before;
    }

    /// Fraction of queued assets that are done, in `0.0..=1.0`.
    #[must_use]
    pub fn progress(&self) -> f32 {
        if self.total == 0 {
            return 1.0;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "asset counts are far below f32 precision limits"
        )]
        let progress = 1.0 - self.pending.len() as f32 / self.total as f32;
        progress
    }

    /// Progress to show on screen: [`Self::progress`], but never ahead of
    /// the elapsed fraction of the minimum loading time.
    #[must_use]
    pub fn displayed_progress(&self) -> f32 {
        let time = if self.min_duration.is_zero() {
            1.0
        } else {
            self.elapsed.as_secs_f32() / self.min_duration.as_secs_f32()
        };
        self.progress().min(time.min(1.0))
    }

    /// True once nothing is pending and the minimum time has passed.
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.pending.is_empty() && self.elapsed >= self.min_duration
    }
}

/// Drives the [`AppState::Loading`] state.
#[derive(Debug, Default)]
pub struct LoadingPlugin {
    /// Shortest time to stay in [`AppState::Loading`].
    pub min_duration: Duration,
}

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(LoadingQueue {
            min_duration: self.min_duration,
            ..default()
        })
        .add_systems(Update, poll_loading.run_if(in_state(AppState::Loading)));
    }
}

fn poll_loading(
    time: Res<Time>,
    mut queue: ResMut<LoadingQueue>,
    server: Res<AssetServer>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    queue.elapsed += time.delta();
    queue
        .pending
        .retain(|&id| match server.recursive_dependency_load_state(id) {
            RecursiveDependencyLoadState::Loaded => false,
            RecursiveDependencyLoadState::Failed(err) => {
                // Don't hang on the loading screen; the asset will render as missing.
                if let Some(path) = server.get_path(id) {
                    error!("failed to load {path}: {err}");
                } else {
                    error!("failed to load asset {id:?}: {err}");
                }
                false
            }
            RecursiveDependencyLoadState::NotLoaded | RecursiveDependencyLoadState::Loading => true,
        });

    if queue.is_done() {
        info!("loaded {} assets", queue.total);
        next_state.set(AppState::MainMenu);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_tracks_pending() {
        let mut queue = LoadingQueue::default();
        assert!(queue.is_done());
        assert!((queue.progress() - 1.0).abs() < f32::EPSILON);

        queue.extend([
            UntypedAssetId::from(AssetId::<Image>::default()),
            UntypedAssetId::from(AssetId::<Mesh>::default()),
        ]);
        assert!(!queue.is_done());
        assert!(queue.progress().abs() < f32::EPSILON);

        queue.pending.pop();
        assert!((queue.progress() - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn waits_for_min_duration() {
        let mut queue = LoadingQueue {
            min_duration: Duration::from_secs(1),
            ..default()
        };
        assert!((queue.progress() - 1.0).abs() < f32::EPSILON);
        assert!(queue.displayed_progress().abs() < f32::EPSILON);
        assert!(!queue.is_done());

        queue.elapsed = Duration::from_millis(250);
        assert!((queue.displayed_progress() - 0.25).abs() < f32::EPSILON);
        assert!(!queue.is_done());

        queue.elapsed = Duration::from_secs(1);
        assert!((queue.displayed_progress() - 1.0).abs() < f32::EPSILON);
        assert!(queue.is_done());
    }
}
