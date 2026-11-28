//! Asset loading during [`AppState::Loading`].
//!
//! Games describe the assets they need as an [`AssetCollection`] resource and
//! register it with [`AssetCollectionAppExt::init_asset_collection`]. The app
//! stays in [`AppState::Loading`] until every registered asset (and its
//! dependencies) has finished loading, then moves to [`AppState::MainMenu`].

use bevy::{
    asset::{RecursiveDependencyLoadState, UntypedAssetId},
    prelude::*,
};

use crate::state::AppState;

/// A resource holding handles to assets that must be loaded before leaving
/// [`AppState::Loading`].
///
/// The resource is created with [`FromWorld`], which is where the handles
/// should be loaded from the [`AssetServer`].
pub trait AssetCollection: Resource + FromWorld {
    /// Every asset in this collection.
    fn asset_ids(&self) -> Vec<UntypedAssetId>;
}

/// Registers [`AssetCollection`]s on an [`App`].
pub trait AssetCollectionAppExt {
    /// Creates the collection (starting its loads) and blocks leaving
    /// [`AppState::Loading`] until it has finished loading.
    fn init_asset_collection<T: AssetCollection>(&mut self) -> &mut Self;
}

impl AssetCollectionAppExt for App {
    fn init_asset_collection<T: AssetCollection>(&mut self) -> &mut Self {
        self.init_resource::<T>();
        let ids = self.world().resource::<T>().asset_ids();
        self.world_mut().resource_mut::<LoadingQueue>().extend(ids);
        self
    }
}

/// Assets still being waited on.
#[derive(Resource, Debug, Default)]
pub struct LoadingQueue {
    pending: Vec<UntypedAssetId>,
    total: usize,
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

    /// True once nothing is pending.
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.pending.is_empty()
    }
}

/// Drives the [`AppState::Loading`] state.
#[derive(Debug, Default)]
pub struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LoadingQueue>()
            .add_systems(Update, poll_loading.run_if(in_state(AppState::Loading)));
    }
}

fn poll_loading(
    mut queue: ResMut<LoadingQueue>,
    server: Res<AssetServer>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    queue
        .pending
        .retain(|&id| match server.recursive_dependency_load_state(id) {
            RecursiveDependencyLoadState::Loaded => false,
            RecursiveDependencyLoadState::Failed(err) => {
                // Don't hang on the loading screen; the asset will render as missing.
                error!("failed to load asset {id:?}: {err}");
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
}
