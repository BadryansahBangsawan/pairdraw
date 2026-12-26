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
   profile. `ccache` in front of `clang` on the `PATH` helps.
4. The interface needs more than 10 GB of memory to compile. With 16 GB, set `CARGO_INCREMENTAL=0` and add 8 GB of swap.

The four workspaces use the toolchain in `rust/rust-toolchain.toml` (1.99.1).

## 1. Linux compiles

Ubuntu 24.04, x86-64, Rust 1.99.1.

| Workspace | `cargo clippy --locked --all-targets -- -D warnings` | Tests |
|---|---|---|
| `rust/app` | passes | 12 of 12 pass (`--release`, as a normal user) |
| `rust/mcp` | passes | 145 pass, 2 fail (`--release`): both on the same 6 recorded pictures, see below |
| `rust/desktop` | passes | milestone 3 |
| `rust/parity/flows/rs` | passes | milestone 3 |

The recorded MCP cases need the Git LFS files (`git lfs pull`) and a release build. One test in `rust/app` and two in
`shared/desktop-services` check that a folder without permission is refused, so they fail as root.

### Pictures that differ from the recordings: 6 of 1,029 cases, for the owner to decide

First 31 cases differed. The recordings are not tied to the Mac: the TypeScript recorder, run on this Linux machine,
wrote all 22 `export_image` pictures byte for byte as committed. The cause was in our code. Skia's fast CPU path takes
only surfaces in the system's own channel order, which is RGBA on macOS and in CanvasKit but BGRA on Linux and Windows.
We always asked for RGBA, so Skia used another path there. With `ColorType::N32` 25 of the 31 cases pass and no PNG is
off by more than 1.

What is left is one document (`circle-text.fig`) saved as JPEG or WebP. Pixels that are off by 1 before compression
grow in it, which ADR-046 foresaw. The WebP encoder is not the cause: given the recorded pixels it writes the recorded
bytes. For JPEG the same holds by inference only: a JPEG whose picture has no such pixels (`rand_19`) is byte-identical.
The limit is 2; it was not changed.

| Case | File | Largest difference | Channel values over 2 |
|---|---|---|---|
| `export_image/rand_5` | WebP 1214×1214 | 10 | 2,700 of 5.9 million |
| `export_image/rand_6`, `rand_16`, `rand_17`, `rand_18` | JPEG 607×607 | 3 | 1 of 1.5 million |
| `export_image/rand_10` | JPEG 304×304 | 5 | 36 of 370,000 |

What had to change:

- Skia's Metal backend was on for every system. macOS keeps it; Windows gets Direct3D, the others Vulkan. `cargo tree
  --target aarch64-apple-darwin` is the same before and after for the app, the MCP server, the desktop app, the flows
  and the renderer.
- Layer thumbnails copied the raw bytes of a CPU surface, which are BGRA on Linux and Windows: red and blue would have
  been swapped.
- The build queue (`build-slot.sh`, `rustc-queue.sh`) calls `lockf` and `memory_pressure`, which Linux lacks. Two small
  programs in `rust/tools/linux-bin` stand in for them; macOS does not see them.
- A real bug: the app's data folder is under `~/.local/share`, and the check for hidden folders refused it, so recovery
  copies and drafts were never written. The app's own folder is allowed now, on Linux only.

## 2. Linux draws

Done. Under Xvfb with openbox and Mesa's software drivers, `bash rust/desktop/check.sh` and its window check
(`PAIRDRAW_DESKTOP_CHECK`) end with `CHECK ok` in all three ways. A screenshot of the X screen shows the window drawn
with Vulkan and with OpenGL; the two differ in 0.7 % of the pixels.

| Way | How it was forced | Window | Canvas | Frame p50 |
|---|---|---|---|---|
| Normal | nothing | Vulkan | Vulkan, no copy | 7.9 ms |
| Canvas on the processor | `PAIRDRAW_CANVAS=cpu` | Vulkan | processor, copied | 10.5 ms |
| No Vulkan | `VK_DRIVER_FILES` names no file | OpenGL | processor, copied | 10.3 ms |

`check.sh` also compares the canvas with the CLI's export for three documents: every channel is within 2. The frame
times are those of a software driver on 4 virtual processors, with the interface compiled without optimization; they say
nothing about a real card.

- The app chooses the first driver with a graphics card, Vulkan before OpenGL, and takes a software driver only when
  there is no card. `WGPU_BACKEND` overrules it.
- Slint cannot use OpenGL on X11 by itself (it opens it without naming the X server), so the app opens it and hands it
  over. A computer with neither Vulkan nor OpenGL cannot show the window.
- Opening `gold-preview.fig` takes 5 to 6 seconds here, in the optimized CLI too. The time goes into copying data in the
  shared `.fig` reader, not into anything that is Linux only.

## 3. Linux behaves

Open. The code compiles but has not run yet.

## 4. Windows

Open. Code is written but has not been compiled in the app or run yet.

## 5. Downloads

Open.
