# Render calibration (row 3.1, ADR-020)

Measures how far native Skia m158 draws from CanvasKit 0.41.1 on the same draw calls. Results and
method: `rust/research/render-calibration.md`.

From the worktree root:

1. Skia source, once (cargo's git fetch pulls Skia's whole history, too slow here):
   ```sh
   D=rust/target/skia-src/rust-skia; mkdir -p "$D" && cd "$D" && git init -q &&
     git remote add origin https://github.com/rust-skia/rust-skia.git &&
     git fetch -q --depth 1 origin c3c2677cb236ce57e5c587fee4544de48d9107c4 &&
     git checkout -q FETCH_HEAD && git submodule update --init --depth 1 skia-bindings/skia
   ```
   The first build then syncs Skia's third-party sources (shallow, about 800 MB).
2. `sh rust/parity/render/calib/capture.sh [out]`: renders the fixtures with the TS renderer and
   writes `<name>.skp`, `<name>.direct.rgba`, `<name>.replay.rgba`, `<name>.export.png` and the
   manifests into `rust/target/calib/capture`.
3. `sh rust/parity/render/calib/build-players.sh`: builds `calib-player-m158` (Skia from source,
   about 10 minutes here) and `calib-player-m150` (prebuilt) into `rust/target/ra/release`.
4. `rust/target/ra/release/calib-player-m158 rust/target/calib/capture m158` (and `m150`).
5. `env -u CI bun rust/parity/render/calib/compare.ts rust/target/calib/capture direct m158`.

The m150 player reads no images and, on macOS, no embedded FreeType fonts (its prebuilt Skia has
neither the image proc nor the FreeType factory), so compare it on shapes and effects only.
