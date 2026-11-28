//! Chunked tile world, streamed around [`ChunkAnchor`]s.
//!
//! The world is a grid of square chunks of [`ChunkConfig::size`] tiles. Every
//! anchor (for now a stand-in for the player; later each local player) keeps
//! exactly the `(2 * load_radius + 1)²` chunks around its *center chunk*
//! loaded, and everything else is unloaded. The center only moves to a
//! neighboring chunk once the anchor is [`ChunkConfig::recenter_margin`]
//! tiles past the border, so walking back and forth across a border doesn't
//! load and unload chunks every step. The anchor is always inside the loaded
//! area: at most `recenter_margin` tiles into a neighbor of the center.
//!
//! # Data
//!
//! [`ChunkData`] is plain, serializable data: tiles plus the chunk's lights.
//! Later, entities that live in a chunk belong here too. The loaded chunks
//! live in [`TileWorld`]; edit them through it (e.g.
//! [`TileWorld::set_wall`]) so the chunk is re-meshed and marked modified.
//!
//! # Streaming
//!
//! A chunk that comes into range is loaded on the async compute pool: its
//! data is taken from the [`ChunkStore`] if it was saved, otherwise produced
//! by the game's [`ChunkGenerator`], and its meshes are built on the same
//! task. The main thread only spawns the finished result, so loading never
//! stalls a frame. Modified chunks are written back to the [`ChunkStore`]
//! when they unload, so edits survive leaving and coming back.
//!
//! [`ChunkStore`] is in memory for now; it is the seam where saving to disk
//! plugs in, by reading and writing [`ChunkData`] (which already implements
//! `Serialize` / `Deserialize`) inside the same async load task.
//!
//! # Rendering
//!
//! Each chunk is one entity with up to three batched meshes (floor, wall
//! top/front faces, shadow-only wall volumes) and its lights as children.
//! Bevy frustum-culls each mesh by its bounds, so off-screen chunks are not
//! drawn, and lights load and unload with their chunk.

use std::sync::Arc;

use bevy::{
    ecs::system::SystemParam,
    light::NotShadowCaster,
    platform::collections::{HashMap, HashSet},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use serde::{Deserialize, Serialize};

use crate::{
    manifest::Atlas,
    render::{self, TileMeshBuilder},
    state::AppState,
};

/// Chunk position in chunk units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChunkCoord(pub IVec2);

/// One tile of the world.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tile {
    /// Floor atlas tile index.
    pub floor: u16,
    /// Wall atlas tile index, if there is a wall on this tile.
    pub wall: Option<u16>,
}

/// A point light that belongs to a chunk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChunkLight {
    /// Position relative to the chunk's origin (its north-west corner).
    pub position: Vec3,
    /// Light color.
    pub color: Color,
    /// Luminous power in lumens.
    pub intensity: f32,
    /// Range in world units.
    pub range: f32,
}

/// Everything stored for one chunk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChunkData {
    size: u32,
    tiles: Vec<Tile>,
    /// Lights in this chunk.
    pub lights: Vec<ChunkLight>,
}

impl ChunkData {
    /// An empty `size`x`size` chunk.
    #[must_use]
    pub fn new(size: u32) -> Self {
        Self {
            size,
            tiles: vec![Tile::default(); (size * size) as usize],
            lights: Vec::new(),
        }
    }

    /// Side length in tiles.
    #[must_use]
    pub const fn size(&self) -> u32 {
        self.size
    }

    fn index(&self, local: UVec2) -> Option<usize> {
        (local.x < self.size && local.y < self.size)
            .then(|| (local.y * self.size + local.x) as usize)
    }

    /// The tile at `local` (from the chunk's north-west corner).
    #[must_use]
    pub fn tile(&self, local: UVec2) -> Option<Tile> {
        self.index(local).map(|i| self.tiles[i])
    }

    /// Mutable access to the tile at `local`.
    pub fn tile_mut(&mut self, local: UVec2) -> Option<&mut Tile> {
        self.index(local).map(|i| &mut self.tiles[i])
    }

    /// Every tile with its local position, row by row.
    pub fn tiles(&self) -> impl Iterator<Item = (UVec2, Tile)> + '_ {
        let size = self.size;
        self.tiles.iter().enumerate().map(move |(i, &tile)| {
            let i = u32::try_from(i).unwrap_or(u32::MAX);
            (UVec2::new(i % size, i / size), tile)
        })
    }
}

/// The chunk containing world tile `tile`, and the tile's position in it.
#[must_use]
pub fn tile_to_chunk(tile: IVec2, size: u32) -> (ChunkCoord, UVec2) {
    let size = i32::try_from(size).unwrap_or(i32::MAX);
    let chunk = tile.div_euclid(IVec2::splat(size));
    let local = tile.rem_euclid(IVec2::splat(size)).as_uvec2();
    (ChunkCoord(chunk), local)
}

/// The world tile under world position `position`.
#[must_use]
pub fn world_to_tile(position: Vec3) -> IVec2 {
    Vec2::new(position.x, position.z).floor().as_ivec2()
}

/// World tile of `local` in chunk `coord`.
#[must_use]
pub fn chunk_tile(coord: ChunkCoord, local: UVec2, size: u32) -> IVec2 {
    coord.0 * IVec2::splat(i32::try_from(size).unwrap_or(i32::MAX)) + local.as_ivec2()
}

/// Chebyshev distance between chunks, i.e. how many rings apart they are.
#[must_use]
pub fn chunk_distance(a: ChunkCoord, b: ChunkCoord) -> u32 {
    let d = (a.0 - b.0).abs();
    d.x.max(d.y).cast_unsigned()
}

/// Every chunk within `radius` rings of any of `centers`.
#[must_use]
pub fn chunks_in_range(centers: &[ChunkCoord], radius: u32) -> HashSet<ChunkCoord> {
    let r = i32::try_from(radius).unwrap_or(i32::MAX);
    let mut wanted = HashSet::default();
    for center in centers {
        for z in -r..=r {
            for x in -r..=r {
                wanted.insert(ChunkCoord(center.0 + IVec2::new(x, z)));
            }
        }
    }
    wanted
}

/// Chunk streaming settings.
#[derive(Resource, Debug, Clone)]
pub struct ChunkConfig {
    /// Side length of a chunk in tiles.
    pub size: u32,
    /// Rings of chunks kept loaded around each anchor. `1` gives 3x3.
    pub load_radius: u32,
    /// How many tiles past its center chunk's border an anchor must move
    /// before the center switches. Must be less than `size`.
    pub recenter_margin: u32,
    /// Height of wall blocks in world units.
    pub wall_height: f32,
}

impl Default for ChunkConfig {
    fn default() -> Self {
        Self {
            size: 8,
            load_radius: 1,
            recenter_margin: 2,
            wall_height: 1.0,
        }
    }
}

/// Keeps the chunks around this entity loaded.
#[derive(Component, Debug, Default)]
pub struct ChunkAnchor {
    center: Option<ChunkCoord>,
}

impl ChunkAnchor {
    /// The chunk the loaded area is currently centered on.
    #[must_use]
    pub const fn center(&self) -> Option<ChunkCoord> {
        self.center
    }
}

/// The new center chunk for an anchor on `tile` whose center was `current`.
///
/// Keeps `current` while `tile` is within `margin` tiles of it; otherwise
/// switches to the chunk containing `tile`.
#[must_use]
pub fn recenter(current: Option<ChunkCoord>, tile: IVec2, size: u32, margin: u32) -> ChunkCoord {
    let containing = tile_to_chunk(tile, size).0;
    let Some(current) = current else {
        return containing;
    };
    let margin = IVec2::splat(i32::try_from(margin).unwrap_or(0));
    let min = chunk_tile(current, UVec2::ZERO, size) - margin;
    let max = chunk_tile(current, UVec2::splat(size), size) + margin;
    let inside = tile.cmpge(min).all() && tile.cmplt(max).all();
    if inside { current } else { containing }
}

/// Produces a chunk that has never been saved. Runs on a worker thread.
#[derive(Resource, Clone)]
pub struct ChunkGenerator(Arc<dyn Fn(ChunkCoord, u32) -> ChunkData + Send + Sync>);

impl ChunkGenerator {
    /// Wraps a generator function taking the chunk and the chunk size.
    pub fn new(generate: impl Fn(ChunkCoord, u32) -> ChunkData + Send + Sync + 'static) -> Self {
        Self(Arc::new(generate))
    }

    /// Generates chunk `coord`.
    #[must_use]
    pub fn generate(&self, coord: ChunkCoord, size: u32) -> ChunkData {
        (self.0)(coord, size)
    }
}

impl std::fmt::Debug for ChunkGenerator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ChunkGenerator")
    }
}

/// Saved chunks: every chunk that was modified and then unloaded.
///
/// In memory for now. This is where persistence plugs in.
#[derive(Resource, Debug, Default)]
pub struct ChunkStore {
    chunks: HashMap<ChunkCoord, ChunkData>,
}

impl ChunkStore {
    /// The saved data for `coord`, if any.
    #[must_use]
    pub fn get(&self, coord: ChunkCoord) -> Option<&ChunkData> {
        self.chunks.get(&coord)
    }

    /// Saves `data` for `coord`.
    pub fn insert(&mut self, coord: ChunkCoord, data: ChunkData) {
        self.chunks.insert(coord, data);
    }

    /// Number of saved chunks.
    #[must_use]
    pub fn len(&self) -> usize {
        self.chunks.len()
    }

    /// True if nothing is saved.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }
}

/// The atlases chunk meshes sample. Insert this to start streaming chunks.
#[derive(Resource, Debug, Clone)]
pub struct ChunkAtlases {
    /// Floor spritesheet; [`Tile::floor`] indexes into it.
    pub floor: Atlas,
    /// Wall spritesheet; [`Tile::wall`] indexes into it.
    pub wall: Atlas,
}

/// A loaded chunk.
#[derive(Debug)]
struct LoadedChunk {
    data: ChunkData,
    entity: Entity,
    modified: bool,
}

/// All loaded chunks.
#[derive(Resource, Debug)]
pub struct TileWorld {
    size: u32,
    loaded: HashMap<ChunkCoord, LoadedChunk>,
    dirty: HashSet<ChunkCoord>,
}

impl TileWorld {
    fn new(size: u32) -> Self {
        Self {
            size,
            loaded: HashMap::default(),
            dirty: HashSet::default(),
        }
    }

    /// Side length of a chunk in tiles.
    #[must_use]
    pub const fn chunk_size(&self) -> u32 {
        self.size
    }

    /// Whether chunk `coord` is loaded.
    #[must_use]
    pub fn is_loaded(&self, coord: ChunkCoord) -> bool {
        self.loaded.contains_key(&coord)
    }

    /// Number of loaded chunks.
    #[must_use]
    pub fn loaded_count(&self) -> usize {
        self.loaded.len()
    }

    /// The data of loaded chunk `coord`.
    #[must_use]
    pub fn chunk(&self, coord: ChunkCoord) -> Option<&ChunkData> {
        self.loaded.get(&coord).map(|chunk| &chunk.data)
    }

    /// The world tile `tile`, if its chunk is loaded.
    #[must_use]
    pub fn tile(&self, tile: IVec2) -> Option<Tile> {
        let (coord, local) = tile_to_chunk(tile, self.size);
        self.chunk(coord)?.tile(local)
    }

    /// Places (`Some`) or removes (`None`) the wall on world tile `tile`.
    /// Returns `false` if the tile's chunk is not loaded.
    pub fn set_wall(&mut self, tile: IVec2, wall: Option<u16>) -> bool {
        let (coord, local) = tile_to_chunk(tile, self.size);
        let Some(chunk) = self.loaded.get_mut(&coord) else {
            return false;
        };
        let Some(target) = chunk.data.tile_mut(local) else {
            return false;
        };
        if target.wall != wall {
            target.wall = wall;
            chunk.modified = true;
            self.dirty.insert(coord);
        }
        true
    }
}

/// Marks a chunk entity.
#[derive(Component, Debug)]
pub struct Chunk(pub ChunkCoord);

/// Marks the mesh children of a chunk, which are replaced on re-mesh.
#[derive(Component, Debug)]
struct ChunkMeshPart;

/// Shared materials for chunk meshes.
#[derive(Resource, Debug)]
struct ChunkMaterials {
    floor: Handle<StandardMaterial>,
    wall: Handle<StandardMaterial>,
    shadow: Handle<StandardMaterial>,
}

/// Meshes for one chunk, in chunk-local coordinates.
#[derive(Debug)]
pub struct ChunkMeshes {
    /// Floor faces.
    pub floor: Option<Mesh>,
    /// Visible wall faces (top and front).
    pub walls: Option<Mesh>,
    /// Full wall volumes for shadow casting only.
    pub shadows: Option<Mesh>,
}

/// Builds the meshes of a chunk.
#[must_use]
pub fn build_chunk_meshes(
    data: &ChunkData,
    atlases: &ChunkAtlases,
    wall_height: f32,
) -> ChunkMeshes {
    let mut floor = TileMeshBuilder::new();
    let mut walls = TileMeshBuilder::new();
    let mut shadows = TileMeshBuilder::new();
    for (local, tile) in data.tiles() {
        let at = local.as_ivec2();
        if let Some(wall) = tile.wall {
            // The wall hides the floor under it.
            let uv = atlases.wall.uv_rect_index(u32::from(wall));
            walls.wall(at, wall_height, uv, uv);
            shadows.block(at, wall_height);
        } else {
            floor.floor(at, atlases.floor.uv_rect_index(u32::from(tile.floor)));
        }
    }
    let finish = |builder: TileMeshBuilder| (!builder.is_empty()).then(|| builder.build());
    ChunkMeshes {
        floor: finish(floor),
        walls: finish(walls),
        shadows: finish(shadows),
    }
}

/// A chunk being loaded on a worker thread.
type ChunkTask = Task<(ChunkData, ChunkMeshes)>;

/// Chunks being loaded.
#[derive(Resource, Default)]
struct PendingChunks(HashMap<ChunkCoord, ChunkTask>);

/// Streams chunks around [`ChunkAnchor`]s while in [`AppState::InGame`].
///
/// Requires a [`ChunkGenerator`] resource. Streaming starts once a
/// [`ChunkAtlases`] resource is inserted.
#[derive(Debug, Default)]
pub struct ChunkPlugin {
    /// Streaming settings.
    pub config: ChunkConfig,
}

/// Gizmo group for chunk debug outlines. On in debug builds; toggle with
/// [`toggle_chunk_outlines`] or through [`GizmoConfigStore`].
///
/// Outlines are drawn at floor level on top of everything:
/// - green: loaded chunks
/// - yellow: chunks loading on a worker thread
/// - cyan (inset): each anchor's center chunk
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct ChunkGizmos;

/// Turns the chunk outlines on or off.
pub fn toggle_chunk_outlines(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<ChunkGizmos>();
    config.enabled = !config.enabled;
}

fn configure_chunk_gizmos(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<ChunkGizmos>();
    config.enabled = cfg!(debug_assertions);
    // Draw over walls so the borders are always visible.
    config.depth_bias = -1.0;
    config.line.width = 2.0;
}

fn chunk_outline(coord: ChunkCoord, size: u32, inset: f32) -> [Vec3; 4] {
    let min = chunk_tile(coord, UVec2::ZERO, size).as_vec2() + inset;
    let max = chunk_tile(coord, UVec2::splat(size), size).as_vec2() - inset;
    let y = 0.02;
    [
        Vec3::new(min.x, y, min.y),
        Vec3::new(max.x, y, min.y),
        Vec3::new(max.x, y, max.y),
        Vec3::new(min.x, y, max.y),
    ]
}

fn draw_chunk_outlines(
    mut gizmos: Gizmos<ChunkGizmos>,
    config: Res<ChunkConfig>,
    world: Res<TileWorld>,
    pending: Res<PendingChunks>,
    anchors: Query<&ChunkAnchor>,
) {
    for &coord in world.loaded.keys() {
        gizmos.lineloop(
            chunk_outline(coord, config.size, 0.05),
            Color::srgb(0.2, 1.0, 0.3),
        );
    }
    for &coord in pending.0.keys() {
        gizmos.lineloop(
            chunk_outline(coord, config.size, 0.05),
            Color::srgb(1.0, 0.85, 0.1),
        );
    }
    for center in anchors.iter().filter_map(ChunkAnchor::center) {
        gizmos.lineloop(
            chunk_outline(center, config.size, 0.4),
            Color::srgb(0.2, 0.9, 1.0),
        );
    }
}

/// Chunk systems, in order. Runs in [`Update`].
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChunkSystems {
    /// Loads chunks coming into range and unloads those leaving it.
    Stream,
    /// Re-meshes chunks edited through [`TileWorld`].
    Remesh,
}

impl Plugin for ChunkPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.config.clone())
            .insert_resource(TileWorld::new(self.config.size))
            .init_resource::<ChunkStore>()
            .init_resource::<PendingChunks>()
            .configure_sets(
                Update,
                (ChunkSystems::Stream, ChunkSystems::Remesh)
                    .chain()
                    .run_if(in_state(AppState::InGame))
                    .run_if(resource_exists::<ChunkAtlases>),
            )
            .add_systems(
                Update,
                (
                    create_materials.run_if(resource_exists_and_changed::<ChunkAtlases>),
                    (request_chunks, receive_chunks).chain(),
                )
                    .chain()
                    .in_set(ChunkSystems::Stream),
            )
            .add_systems(Update, remesh_dirty.in_set(ChunkSystems::Remesh))
            .init_gizmo_group::<ChunkGizmos>()
            .add_systems(Startup, configure_chunk_gizmos)
            .add_systems(
                Update,
                draw_chunk_outlines
                    .after(ChunkSystems::Remesh)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(OnExit(AppState::InGame), unload_all);
    }
}

fn create_materials(
    mut commands: Commands,
    atlases: Res<ChunkAtlases>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut atlas_material = |atlas: &Atlas| {
        materials.add(StandardMaterial {
            base_color_texture: Some(atlas.image.clone()),
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..default()
        })
    };
    let floor = atlas_material(&atlases.floor);
    let wall = atlas_material(&atlases.wall);
    let shadow = materials.add(StandardMaterial::default());
    commands.insert_resource(ChunkMaterials {
        floor,
        wall,
        shadow,
    });
}

/// What chunk meshing needs.
#[derive(SystemParam)]
struct MeshInputs<'w> {
    config: Res<'w, ChunkConfig>,
    atlases: Res<'w, ChunkAtlases>,
}

/// Updates each anchor's center chunk and returns all centers.
fn update_anchor_centers(
    anchors: &mut Query<(&GlobalTransform, &mut ChunkAnchor)>,
    config: &ChunkConfig,
) -> Vec<ChunkCoord> {
    anchors
        .iter_mut()
        .map(|(transform, mut anchor)| {
            let tile = world_to_tile(transform.translation());
            let center = recenter(anchor.center, tile, config.size, config.recenter_margin);
            if anchor.center != Some(center) {
                anchor.center = Some(center);
            }
            center
        })
        .collect()
}

fn request_chunks(
    mut commands: Commands,
    inputs: MeshInputs,
    mut anchors: Query<(&GlobalTransform, &mut ChunkAnchor)>,
    generator: Res<ChunkGenerator>,
    mut store: ResMut<ChunkStore>,
    mut world: ResMut<TileWorld>,
    mut pending: ResMut<PendingChunks>,
) {
    let config = &inputs.config;
    let centers = update_anchor_centers(&mut anchors, config);
    let wanted = chunks_in_range(&centers, config.load_radius);

    // Unload chunks that left the area, saving edits.
    let leaving: Vec<ChunkCoord> = world
        .loaded
        .keys()
        .copied()
        .filter(|coord| !wanted.contains(coord))
        .collect();
    for coord in leaving {
        if let Some(chunk) = world.loaded.remove(&coord) {
            debug!("unloading chunk {} (modified: {})", coord.0, chunk.modified);
            if chunk.modified {
                store.insert(coord, chunk.data);
            }
            commands.entity(chunk.entity).despawn();
        }
        world.dirty.remove(&coord);
    }
    // Dropping a task cancels it.
    pending.0.retain(|coord, _| wanted.contains(coord));

    // Start loading chunks that came into range.
    let pool = AsyncComputeTaskPool::get();
    for coord in wanted {
        if world.is_loaded(coord) || pending.0.contains_key(&coord) {
            continue;
        }
        let saved = store.get(coord).cloned();
        let generator = generator.clone();
        let atlases = inputs.atlases.clone();
        let (size, wall_height) = (config.size, config.wall_height);
        let task = pool.spawn(async move {
            let data = saved.unwrap_or_else(|| generator.generate(coord, size));
            let meshes = build_chunk_meshes(&data, &atlases, wall_height);
            (data, meshes)
        });
        pending.0.insert(coord, task);
    }
}

fn spawn_mesh_parts(
    parent: &mut ChildSpawnerCommands,
    built: ChunkMeshes,
    meshes: &mut Assets<Mesh>,
    materials: &ChunkMaterials,
) {
    if let Some(floor) = built.floor {
        parent.spawn((
            ChunkMeshPart,
            Mesh3d(meshes.add(floor)),
            MeshMaterial3d(materials.floor.clone()),
        ));
    }
    if let Some(walls) = built.walls {
        parent.spawn((
            ChunkMeshPart,
            Mesh3d(meshes.add(walls)),
            MeshMaterial3d(materials.wall.clone()),
            NotShadowCaster,
        ));
    }
    if let Some(shadows) = built.shadows {
        parent.spawn((
            ChunkMeshPart,
            Mesh3d(meshes.add(shadows)),
            MeshMaterial3d(materials.shadow.clone()),
            render::shadow_layers(),
        ));
    }
}

fn chunk_origin(coord: ChunkCoord, size: u32) -> Vec3 {
    let corner = chunk_tile(coord, UVec2::ZERO, size).as_vec2();
    Vec3::new(corner.x, 0.0, corner.y)
}

fn receive_chunks(
    mut commands: Commands,
    config: Res<ChunkConfig>,
    materials: Res<ChunkMaterials>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut world: ResMut<TileWorld>,
    mut pending: ResMut<PendingChunks>,
) {
    let mut finished = Vec::new();
    for (&coord, task) in &mut pending.0 {
        if let Some(result) = check_ready(task) {
            finished.push((coord, result));
        }
    }
    for (coord, (data, built)) in finished {
        pending.0.remove(&coord);
        debug!("loaded chunk {}", coord.0);
        let entity = commands
            .spawn((
                Name::new(format!("Chunk {}", coord.0)),
                Chunk(coord),
                Transform::from_translation(chunk_origin(coord, config.size)),
                Visibility::default(),
                DespawnOnExit(AppState::InGame),
            ))
            .with_children(|parent| {
                spawn_mesh_parts(parent, built, &mut meshes, &materials);
                for light in &data.lights {
                    parent.spawn((
                        PointLight {
                            color: light.color,
                            intensity: light.intensity,
                            range: light.range,
                            shadow_maps_enabled: true,
                            ..default()
                        },
                        render::light_layers(),
                        Transform::from_translation(light.position),
                    ));
                }
            })
            .id();
        world.loaded.insert(
            coord,
            LoadedChunk {
                data,
                entity,
                modified: false,
            },
        );
    }
}

fn remesh_dirty(
    mut commands: Commands,
    inputs: MeshInputs,
    materials: Res<ChunkMaterials>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut world: ResMut<TileWorld>,
    children: Query<&Children>,
    parts: Query<(), With<ChunkMeshPart>>,
) {
    let dirty: Vec<ChunkCoord> = world.dirty.drain().collect();
    for coord in dirty {
        let Some(chunk) = world.loaded.get(&coord) else {
            continue;
        };
        // An 8x8 chunk meshes in microseconds; no need for a task here.
        let built = build_chunk_meshes(&chunk.data, &inputs.atlases, inputs.config.wall_height);
        for child in children.iter_descendants(chunk.entity) {
            if parts.contains(child) {
                commands.entity(child).despawn();
            }
        }
        commands.entity(chunk.entity).with_children(|parent| {
            spawn_mesh_parts(parent, built, &mut meshes, &materials);
        });
    }
}

fn unload_all(
    mut world: ResMut<TileWorld>,
    mut store: ResMut<ChunkStore>,
    mut pending: ResMut<PendingChunks>,
) {
    for (coord, chunk) in world.loaded.drain() {
        if chunk.modified {
            store.insert(coord, chunk.data);
        }
    }
    world.dirty.clear();
    pending.0.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_atlas() -> Atlas {
        Atlas {
            image: Handle::default(),
            layout: Handle::default(),
            tile_size: UVec2::splat(8),
            grid: UVec2::splat(8),
        }
    }

    #[test]
    fn tiles_map_to_chunks_across_negative_coordinates() {
        assert_eq!(
            tile_to_chunk(IVec2::new(0, 0), 8),
            (ChunkCoord(IVec2::ZERO), UVec2::ZERO)
        );
        assert_eq!(
            tile_to_chunk(IVec2::new(9, 7), 8),
            (ChunkCoord(IVec2::new(1, 0)), UVec2::new(1, 7))
        );
        assert_eq!(
            tile_to_chunk(IVec2::new(-1, -8), 8),
            (ChunkCoord(IVec2::new(-1, -1)), UVec2::new(7, 0))
        );
        for tile in [IVec2::new(-17, 5), IVec2::new(3, -9), IVec2::new(31, 32)] {
            let (coord, local) = tile_to_chunk(tile, 8);
            assert_eq!(chunk_tile(coord, local, 8), tile, "round trip of {tile}");
        }
    }

    #[test]
    fn world_positions_floor_to_tiles() {
        assert_eq!(world_to_tile(Vec3::new(0.5, 3.0, 0.9)), IVec2::new(0, 0));
        assert_eq!(
            world_to_tile(Vec3::new(-0.1, 0.0, -1.5)),
            IVec2::new(-1, -2)
        );
    }

    #[test]
    fn range_covers_squares_around_every_anchor() {
        let one = chunks_in_range(&[ChunkCoord(IVec2::ZERO)], 1);
        assert_eq!(one.len(), 9);
        let two = chunks_in_range(&[ChunkCoord(IVec2::ZERO), ChunkCoord(IVec2::new(1, 0))], 1);
        assert_eq!(two.len(), 12, "overlapping 3x3 squares share 6 chunks");
        assert_eq!(
            chunk_distance(ChunkCoord(IVec2::new(-2, 1)), ChunkCoord(IVec2::ONE)),
            3
        );
    }

    #[test]
    fn recenter_waits_for_margin_past_the_border() {
        let origin = Some(ChunkCoord(IVec2::ZERO));
        // Inside the chunk, or up to 2 tiles past any border: stay.
        for tile in [
            IVec2::new(4, 4),
            IVec2::new(9, 0),
            IVec2::new(-2, 7),
            IVec2::new(-2, -2),
        ] {
            assert_eq!(
                recenter(origin, tile, 8, 2),
                ChunkCoord(IVec2::ZERO),
                "{tile}"
            );
        }
        // Three tiles past: switch to the chunk containing the tile.
        assert_eq!(
            recenter(origin, IVec2::new(10, 3), 8, 2),
            ChunkCoord(IVec2::new(1, 0))
        );
        assert_eq!(
            recenter(origin, IVec2::new(-3, -3), 8, 2),
            ChunkCoord(IVec2::new(-1, -1))
        );
        // Walking back by one tile doesn't switch back.
        let east = Some(ChunkCoord(IVec2::new(1, 0)));
        assert_eq!(
            recenter(east, IVec2::new(7, 3), 8, 2),
            ChunkCoord(IVec2::new(1, 0))
        );
        // No center yet: use the containing chunk.
        assert_eq!(
            recenter(None, IVec2::new(-1, 0), 8, 2),
            ChunkCoord(IVec2::new(-1, 0))
        );
    }

    #[test]
    fn anchor_stays_inside_loaded_area() {
        // Walk a long zig-zag path and check the anchor's own chunk is
        // always within the 3x3 around its center.
        let mut center = None;
        let mut tile = IVec2::ZERO;
        for step in 0..400 {
            let direction = match (step / 13) % 4 {
                0 => IVec2::X,
                1 => IVec2::Y,
                2 => IVec2::NEG_X,
                _ => IVec2::new(1, -1),
            };
            tile += direction;
            let next = recenter(center, tile, 8, 2);
            center = Some(next);
            let own = tile_to_chunk(tile, 8).0;
            assert!(
                chunk_distance(own, next) <= 1,
                "step {step}: {tile} left the 3x3"
            );
        }
    }

    #[test]
    fn set_wall_marks_chunk_modified_and_dirty() {
        let mut world = TileWorld::new(8);
        let coord = ChunkCoord(IVec2::new(-1, 0));
        world.loaded.insert(
            coord,
            LoadedChunk {
                data: ChunkData::new(8),
                entity: Entity::PLACEHOLDER,
                modified: false,
            },
        );
        assert!(world.set_wall(IVec2::new(-3, 2), Some(5)));
        assert_eq!(world.tile(IVec2::new(-3, 2)).and_then(|t| t.wall), Some(5));
        assert!(world.loaded[&coord].modified);
        assert!(world.dirty.contains(&coord));

        assert!(
            !world.set_wall(IVec2::new(100, 100), Some(1)),
            "unloaded chunk"
        );
    }

    #[test]
    fn meshes_skip_floor_under_walls() {
        let atlases = ChunkAtlases {
            floor: test_atlas(),
            wall: test_atlas(),
        };
        let mut data = ChunkData::new(8);
        for x in 0..3 {
            data.tile_mut(UVec2::new(x, 0)).unwrap().wall = Some(0);
        }
        let built = build_chunk_meshes(&data, &atlases, 1.0);
        let quads = |mesh: &Option<Mesh>| mesh.as_ref().map_or(0, |m| m.count_vertices() / 4);
        assert_eq!(quads(&built.floor), 61);
        assert_eq!(quads(&built.walls), 6, "top and front per wall");
        assert_eq!(quads(&built.shadows), 18, "six faces per wall");

        let empty = build_chunk_meshes(&ChunkData::new(8), &atlases, 1.0);
        assert!(empty.walls.is_none() && empty.shadows.is_none());
    }

    #[test]
    fn chunk_data_round_trips_through_serde() {
        let mut data = ChunkData::new(4);
        data.tile_mut(UVec2::new(1, 2)).unwrap().wall = Some(3);
        data.lights.push(ChunkLight {
            position: Vec3::new(2.0, 1.5, 2.0),
            color: Color::srgb(1.0, 0.6, 0.3),
            intensity: 1000.0,
            range: 6.0,
        });
        let text = toml::to_string(&data).unwrap();
        assert_eq!(toml::from_str::<ChunkData>(&text).unwrap(), data);
    }
}
