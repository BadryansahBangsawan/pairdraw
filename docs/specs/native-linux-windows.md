# The native app on Linux and Windows

`rust/desktop` was built on a Mac. This page says what works on the other two systems, how it was proved, what is open,
and what only a person with a real computer can judge. Work happens on `native/linux-windows`; macOS does not change.

## How to build on Linux

1. Packages (Ubuntu 24.04): `clang ninja-build generate-ninja python3 pkg-config libgtk-3-dev libwebkit2gtk-4.1-dev
   libfontconfig-dev libfreetype-dev libxkbcommon-dev libdbus-1-dev`, and `mesa-vulkan-drivers` where there is no
   graphics card.
2. `sh rust/tools/fetch-skia.sh` puts the pinned Skia source in place. The first build of a workspace then fetches
   Skia's own dependencies from `googlesource.com` and `chrome-infra-packages.appspot.com`.
3. `rust/app`, `rust/mcp`, `rust/desktop` and `rust/parity/flows/rs` are four workspaces that each build Skia, once per
   profile. `ccache` in front of `clang` on the `PATH` makes all but the first quick.

The four workspaces use the toolchain in `rust/rust-toolchain.toml` (1.99.1).

## 1. Linux compiles

Ubuntu 24.04, x86-64, Rust 1.99.1.

| Workspace | `cargo clippy --locked --all-targets -- -D warnings` | Tests |
|---|---|---|
| `rust/app` | passes | not run yet |
| `rust/mcp` | not run yet | not run yet |
| `rust/desktop` | not run yet | milestone 3 |
| `rust/parity/flows/rs` | not run yet | milestone 3 |

What had to change:

- Skia's Metal backend was on for every system. macOS keeps it; Windows gets Direct3D, the others Vulkan. `cargo tree
  --target aarch64-apple-darwin` is the same before and after for the app, the MCP server, the desktop app, the flows
  and the renderer.
- The build queue (`build-slot.sh`, `rustc-queue.sh`) calls `lockf` and `memory_pressure`, which Linux lacks. Two small
  programs in `rust/tools/linux-bin` stand in for them; macOS does not see them.
- A real bug: the app's data folder is under `~/.local/share`, and the check for hidden folders refused it, so recovery
  copies and drafts were never written. The app's own folder is allowed now, on Linux only.

The tests of `shared/desktop-services` must not run as root: two of them check that a folder without permission is
refused, and root has every permission.

## 2. Linux draws

Open. Code is written but has not been compiled in the app or run yet.

## 3. Linux behaves

Open. Code is written but has not been compiled in the app or run yet.

## 4. Windows

Open. Code is written but has not been compiled in the app or run yet.

## 5. Downloads

Open.
