# rust2d

A [Bevy](https://bevyengine.org) framework for "2D" games rendered with 3D
geometry and an orthographic camera, in the style of Enter the Gungeon and
Core Keeper. Pixel-art floors, walls and sprites live in a real 3D scene, so
we get real lighting, shadows and depth sorting for free.

## Layout

```text
crates/rust2d/   reusable framework (library)
  camera.rs      tilted orthographic MainCamera, smoothed follow + zoom via CameraTarget
  chunk.rs       chunked tile world streamed around ChunkAnchors on worker threads
  input.rs       data-driven action bindings loaded from *.input.toml
  loading.rs     LoadingQueue, drives AppState::Loading
  manifest.rs    data-driven asset manifest loaded from *.assets.toml
  render.rs      render layers, TileMeshBuilder (batched tile faces), tile_variant
  state.rs       AppState / GamePhase / Simulating + GameplaySystems set
  window.rs      WindowConfig, runtime WindowSettings, fullscreen, pause on focus loss
game/            the top-down game built on the framework (lib + thin main.rs)
assets/          shared by the workspace (see .cargo/config.toml)
  config/        game.assets.toml: every asset by name
                 game.input.toml: key / gamepad bindings
  texture/       pixel art
```

## Running

```bash
cargo run
```

Faster incremental builds while developing (dynamically links Bevy):

```bash
cargo run --features dev
```

On Linux you need Bevy's system dependencies, e.g. on Debian/Ubuntu:

```bash
sudo apt-get install libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev
```

## States

```text
AppState::Loading ──► AppState::MainMenu ◄──► AppState::InGame
                                                └─ GamePhase::Running ◄──► GamePhase::Paused
```

- `AppState::Loading` waits for the asset manifest, input bindings and
  anything else in the `LoadingQueue`, for at least `min_loading_time`.
- `GamePhase` is a sub-state that only exists in `InGame` and always starts as
  `Running`.
- `Simulating` is a computed state that exists only while `InGame` and
  `Running`. Systems in the `GameplaySystems` set (in `Update` or
  `FixedUpdate`) only run while simulating, so pausing freezes the world.
- Tag entities with `DespawnOnExit(state)` to clean them up automatically.

## Assets

Every asset is listed by name in `assets/config/game.assets.toml`:

```toml
[images]
boat = "texture/boat.png"

[atlases.floor]
image = "texture/floor.png"
tile_size = [8, 8]   # columns and rows come from the image size
```

Look them up with the `Manifest` system param: `manifest.image("boat")`,
`manifest.atlas("floor")`. A missing file or an image that doesn't split into
whole tiles fails the load with an error naming the entry. A test also checks
the shipped manifest against the files on disk.

## Input

Actions are a game-defined enum; bindings live in
`assets/config/game.input.toml`:

```toml
[confirm]
keys = ["Enter", "Space"]   # bevy KeyCode names
gamepad = ["South"]         # bevy GamepadButton names
```

Unknown actions, keys or buttons fail to load. Read actions through
`Res<ActionState<Action>>` or `.run_if(action_just_pressed(Action::Confirm))`.
F11 always toggles fullscreen.

## Chunks

The world is a grid of `ChunkConfig::size` (8) tile chunks. Each entity with a
`ChunkAnchor` keeps exactly the chunks within `load_radius` (1, so 3x3) of its
center chunk loaded; everything else unloads. The center only moves once the
anchor is `recenter_margin` (2) tiles past the border, so walking along a
border doesn't reload chunks. F3 toggles chunk outlines (on in debug builds):
green loaded, yellow loading, cyan each anchor's center.

- `ChunkData` (tiles + lights) is serializable. Loaded chunks live in
  `TileWorld`; edit through it (`set_wall`) so the chunk re-meshes.
- Chunks load on the async compute pool: saved data from `ChunkStore`, or the
  game's `ChunkGenerator`, plus mesh building. Modified chunks are written back
  to `ChunkStore` on unload. `ChunkStore` is in memory for now and is where disk
  saving plugs in.
- Each chunk is one entity with batched floor / wall / shadow meshes and its
  lights as children, so it is frustum-culled as a unit and its lights load
  and unload with it.

In the debug scene, `dig` (E / gamepad West) toggles the wall under the
player.

## World conventions

- `X` east, `Y` up, `Z` south (toward the bottom of the screen).
- 1 world unit = 1 tile = 8 px of source art.
- The tile grid lies on the `XZ` plane; walls extrude along `+Y`.
- The camera looks from `+Z`, so walls only need their top and front (`+Z`)
  faces. Floors need only their top face.
- Shadows still come from solid volumes: shadow-only geometry goes on
  `render::SHADOW_LAYER`, which lights see (`render::light_layers()`) but the
  camera does not.

## Planned

- Persisting `ChunkStore` to disk; entities stored in chunks.
- Entities as camera-facing textured quads that depth-sort against walls.
- Pixel-perfect camera snapping / integer scaling.
- Per-player input mapping for local multiplayer.
