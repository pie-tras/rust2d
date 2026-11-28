# rust2d

A [Bevy](https://bevyengine.org) framework for "2D" games rendered with 3D
geometry and an orthographic camera, in the style of Enter the Gungeon and
Core Keeper. Pixel-art floors, walls and sprites live in a real 3D scene, so
we get real lighting, shadows and depth sorting for free.

## Layout

```text
crates/rust2d/   reusable framework (library)
  camera.rs      tilted orthographic MainCamera + CameraFocus
  loading.rs     AssetCollection + LoadingQueue, drives AppState::Loading
  state.rs       AppState / GamePhase / Simulating + GameplaySystems set
  window.rs      WindowConfig, runtime WindowSettings, fullscreen, pause on focus loss
game/            the top-down game built on the framework (lib + thin main.rs)
assets/          textures, shared by the workspace (see .cargo/config.toml)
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

- `AppState::Loading` waits for every registered `AssetCollection`.
- `GamePhase` is a sub-state that only exists in `InGame` and always starts as
  `Running`.
- `Simulating` is a computed state that exists only while `InGame` and
  `Running`. Systems in the `GameplaySystems` set (in `Update` or
  `FixedUpdate`) only run while simulating, so pausing freezes the world.
- Tag entities with `DespawnOnExit(state)` to clean them up automatically.

## World conventions

- `X` east, `Y` up, `Z` south (toward the bottom of the screen).
- 1 world unit = 1 tile = 8 px of source art.
- The tile grid lies on the `XZ` plane; walls extrude along `+Y`.
- The camera looks from `+Z`, so walls only need their top and front (`+Z`)
  faces. Floors need only their top face.

## Planned

- Chunked floor/wall meshes, rebuilt when a wall is mined.
- Entities as camera-facing textured quads that depth-sort against walls.
- Pixel-perfect camera snapping / integer scaling.
- Per-player input mapping for local multiplayer.
