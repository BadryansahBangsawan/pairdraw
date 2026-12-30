# The native app on Linux and Windows

`rust/desktop` was built on a Mac. This page says what works on the other two systems, how it was proved, what is open,
and what only a person with a real computer can judge. Work happens on `native/linux-windows` and is merged into
`rust/rewrite`; macOS does not change. The owner accepted every difference listed here on 2026-12-27 (ADR-073).

**Decided by the owner on 2026-12-27.** Every difference from the recordings listed below is accepted: `core/F06`,
`core/F19`, `core/F24`, `menu/M06` and the six pictures of `circle-text.fig`. Ctrl+Alt+V stays "Paste properties".

**Correction.** `core/F24` was reported with a wrong reason. It did not come from the web app's rule for the wheel on
Windows but from `2c858a09` on this branch, which made Ctrl and the wheel zoom slower than the web app does. The flows
were not run again on Linux after it, so the 51 of 53 reported there was out of date. The commit is undone, the flow
passes on both systems, and it is off the list. Outside Windows, one notch with Ctrl zooms 2.3 times again; whether
that should be gentler is a question for the owner.

The recordings, limits and tests are unchanged and still fail on them. `rust/parity/accepted/check.py` then compares
what they say with the lists beside it, in full: the workflow passes only when the differences are exactly the accepted
ones, and fails for a new one as for one that is gone. The Mac has no such list.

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

| Workspace              | `cargo clippy --locked --all-targets -- -D warnings` | Tests                                                                           |
| ---------------------- | ---------------------------------------------------- | ------------------------------------------------------------------------------- |
| `rust/app`             | passes                                               | 12 of 12 pass (`--release`, as a normal user)                                   |
| `rust/mcp`             | passes                                               | 145 pass, 2 fail (`--release`): both on the same 6 recorded pictures, see below |
| `rust/desktop`         | passes                                               | milestone 3                                                                     |
| `rust/parity/flows/rs` | passes                                               | milestone 3                                                                     |

The recorded MCP cases need the Git LFS files (`git lfs pull`) and a release build. One test in `rust/app` and two in
`shared/desktop-services` check that a folder without permission is refused, so they fail as root.

### Pictures that differed from the recordings: 6 of 1,029 cases, repaired

**Repaired on 2026-12-29.** The rest of this section is how it stood before. The pixels that were off by 1 lie on the
edge of the one gradient in the document. Skia's native builds draw such an edge with 16-bit integer stages that divide by
255 with an error of up to 1; CanvasKit has only the float stages. Exports use the float stages now, and the drawing is
the web app's byte for byte (`rust/shared/core-raster-export/src/precision.rs`).

First 31 cases differed. The recordings are not tied to the Mac: the TypeScript recorder, run on this Linux machine,
wrote all 22 `export_image` pictures byte for byte as committed. The cause was in our code. Skia's fast CPU path takes
only surfaces in the system's own channel order, which is RGBA on macOS and in CanvasKit but BGRA on Linux and Windows.
We always asked for RGBA, so Skia used another path there. With `ColorType::N32` 25 of the 31 cases pass and no PNG is
off by more than 1.

What is left is one document (`circle-text.fig`) saved as JPEG or WebP. Pixels that are off by 1 before compression
grow in it, which ADR-046 foresaw. The WebP encoder is not the cause: given the recorded pixels it writes the recorded
bytes. For JPEG the same holds by inference only: a JPEG whose picture has no such pixels (`rand_19`) is byte-identical.
The limit is 2; it was not changed.

| Case                                                   | File           | Largest difference | Channel values over 2 |
| ------------------------------------------------------ | -------------- | ------------------ | --------------------- |
| `export_image/rand_5`                                  | WebP 1214×1214 | 10                 | 2,700 of 5.9 million  |
| `export_image/rand_6`, `rand_16`, `rand_17`, `rand_18` | JPEG 607×607   | 3                  | 1 of 1.5 million      |
| `export_image/rand_10`                                 | JPEG 304×304   | 5                  | 36 of 370,000         |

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

| Way                     | How it was forced               | Window | Canvas            | Frame p50 |
| ----------------------- | ------------------------------- | ------ | ----------------- | --------- |
| Normal                  | nothing                         | Vulkan | Vulkan, no copy   | 7.9 ms    |
| Canvas on the processor | `PAIRDRAW_CANVAS=cpu`           | Vulkan | processor, copied | 10.5 ms   |
| No Vulkan               | `VK_DRIVER_FILES` names no file | OpenGL | processor, copied | 10.3 ms   |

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

Done, except for two flows whose differences are accepted. Ubuntu 24.04 under Xvfb with openbox, as a normal user.

| Check                                                                         | Result                                  |
| ----------------------------------------------------------------------------- | --------------------------------------- |
| `cargo clippy --locked --all-targets -- -D warnings`, all four workspaces     | passes                                  |
| `cargo test --release --locked` in `rust/desktop`, one test program at a time | all 70 programs pass                    |
| `cargo test --release` in `rust/shared/ui-commands`                           | 20 of 20 pass                           |
| The flow player over all 53 flows                                             | 51 pass, `core/F06` and `menu/M06` fail |

The desktop crate and the interface were compiled without optimization, as `rust/tools/cargo-dev.sh` does, and the flows
with the same settings rather than through `run-rust.sh`. The programs need a display: without one the web view is
missing and `core/F19` fails too. Three tests carry an `#[ignore]` from before this work and did not run: `native_browser` (it wants the
Mac's web view on the main thread), one in `native_help_menu` (an item of the Mac's own menu) and one in `language` that
only prints times.

### Two flows that differ, accepted

- **`core/F06`: the rocket emoji.** The largest channel difference is 245, in 535 pixels within a box of about 27×28. All
  its three document recordings are identical. The text falls back to the system's emoji font: Apple Color Emoji in the
  recording, Noto Color Emoji here.
- **`menu/M06`: Ctrl+Alt+V has two meanings.** From `doc-8` on, a layer has `y` 140 instead of 220. Off macOS both
  "Distribute vertical" and "Paste properties" have this key, in the web app too, and paste wins. With the menu item in
  place of the key the whole flow passes. Paste
  keeps the key; "Distribute vertical" is reached through the menu, and off macOS nothing shows a key for it.

### What was checked in the running window

- The palette (Ctrl+K), undo and redo, drawing, zoom with Ctrl and the wheel, Settings (Ctrl+,).
- Open and Save As through the system's portal: a typed `kopi` becomes `kopi.fig`.
- "Show in folder" opens the folder in the file manager. "Move to Trash" puts the file and its info file in the trash.
- A picture dragged from a file manager lands centred under the pointer.
- Copy as PNG, copy of layers and paste of outside text, with another program on the other side.
- The built-in browser opens a page in a window of its own (ADR-018), takes typing, and its screenshot lands on the
  canvas.
- The window's title bar and buttons are the window manager's. The app menu opens from a button.

Two were checked beside the window. The keyring code wrote, read and removed an entry in a real gnome-keyring, and says
"unavailable" when there is none; saving a key in Settings asks the provider first, which this network does not allow.
The reduced-motion check answers yes with GTK's animations off and no with them on.

### What had to change

- **A crash.** A scene could outlive the canvas and then called into the unloaded Vulkan library. The device now stays as
  long as something holds it.
- **No menu was in sight.** Slint hands the menu bar to the system on macOS and Windows only. A button beside "More" now
  opens the same menus, on Linux only.
- **Names of keys.** Shortcuts read `Ctrl+Shift+K` instead of `⇧⌘K`. The other key of "Use as mask" was read as Ctrl+M
  and listed as `Ctrl+Ctrl+M`; it is `Ctrl+Super+M`. The words "Mac" and "this Mac" became "PC".
- **Web pages** are measured as in other browsers: the default font and the hinting of WebKitGTK differed.
- **File dialogs** also show upper-case endings, add a missing ending and do not overwrite silently.
- **Tests.** They named keys, a font (Menlo) and "Same as Mac" as a Mac has them; they now ask for the system's own. The
  test of the shortcut list returned at once off macOS; it now presses every key here too. The test programs end as the
  app does, without Skia's destructors, which crashed threads that still drew. The kept scene is compared in the channel
  order of the full draw, because Skia rounds gradients by it (one level of 255); the comparison is still exact.

### Seen and left alone

- Dialogs of the portal have no parent window, so a window manager may put them beside the app.
- Google Fonts and Fontsource are closed in this environment. No test depended on them.

### Only a person with a Linux computer can check

- Speed and smoothness on a real graphics card, and sharpness on a screen with 125 % or 200 % scaling.
- Typing Japanese, Chinese or accents with an input method (IBus, Fcitx).
- Dragging files from GNOME Files or Dolphin, and the whole app under a Wayland desktop.
- The keyring's own password prompt, and saving a real key in Settings.

## 4. Windows

Done, except for three flows and the six pictures of milestone 1, whose differences are accepted. There is no
Windows computer behind this work: everything ran on GitHub's `windows-latest` (Windows Server, no graphics card), through
`.github/workflows/native-windows.yml`, which a push to `native/linux-windows` starts. A push that touches only `docs/`
does not.

| Check                                                                     | Result                                                        |
| ------------------------------------------------------------------------- | ------------------------------------------------------------- |
| `cargo clippy --locked --all-targets -- -D warnings`, all four workspaces | passes                                                        |
| `cargo test --release --locked` in `rust/app`                             | 9 of 9 pass                                                   |
| The same in `rust/mcp`                                                    | 138 pass, 2 fail, both on the six pictures below              |
| The same in `rust/desktop`                                                | 279 pass, none fails; 3 have always been marked to be ignored |
| Window check, canvas on the graphics card                                 | `CHECK ok`, Direct3D 12, no copy                              |
| Window check, `PAIRDRAW_CANVAS=cpu`                                       | `CHECK ok`, canvas on the processor, copied                   |
| The flow player over all 53 flows                                         | 50 pass, `core/F06`, `core/F19` and `menu/M06` fail           |

There are fewer tests than on Linux because some have always been for Unix alone (file permissions, a shell script in
place of npm). None was skipped or loosened for Windows. The desktop crate and the interface were compiled without
optimization, as on Linux. The workflow turns the system's animations on first: Windows Server has them off, the app
follows that, and some tests watch things move.

### What differs, accepted

- **`core/F06` and `menu/M06`** differ as on Linux. The rocket is Windows' own emoji: up to 245 off, in 518 pixels
  within a box of 28×28. Ctrl+Alt+V pastes properties instead of distributing.
- **`core/F19`: the name of the default font.** A page that names no font gets `Times New Roman`; the recording has
  `-webkit-standard`. That is Safari's name for it, and WebView2 is Chromium. Two lines of `doc-3` differ.
- **Six pictures of `circle-text.fig`** differed as on Linux; repaired since (see milestone 1).

### What was seen in the window

The workflow opens a document, presses keys through the system and puts pictures of the screen into its log. They show
the title bar, the menu bar with all menus, the drawing, the palette (Ctrl+K) and Settings (Ctrl+,). Shortcuts read
`Ctrl+Shift+K`.

### What had to change

- **Links.** An address with `&` went through `cmd`, which cut it there and would have run the rest as a command.
- **Names of files.** Tabs and recent files showed the whole path, and a folder was said to lack rights.
- **The wheel.** One notch was not taken for a notch, so it zoomed and panned as a touchpad would.
- **Time.** Every local time was UTC, in an exported PDF too, as Windows has no zone files. Its own ICU answers now.
- **npm** was called with its arguments twice.
- **The MCP server** listens on TCP alone, as Windows has no Unix sockets here.
- **Test programs** crashed on their way out, 20 of 60 runs of `services`, after their tests had passed. They now end as
  the app does, and none of 68 runs crashed since.

### Only a person with a Windows computer can check

- Speed and smoothness on a real graphics card, and sharpness at 125 % and 150 %.
- Typing with an input method, and AltGr on keyboards that have it.
- The feel of a mouse wheel and of a precision touchpad, and pinching.
- Dragging files from Explorer, the file dialogs, the Recycle Bin and "Show in folder". They compile, and no test there
  moves the mouse in the real system.
- The built-in browser in its own window, and a real key in the Windows credential store.

## 5. Downloads

Done. Each run of the workflow leaves two files on its page (GitHub, Actions, "Native app on Windows", Artifacts). They
stay for 30 days, need a GitHub login, and nothing is released or signed.

| Artifact                  | Holds                  | Size  | Proof                                                                                                  |
| ------------------------- | ---------------------- | ----- | ------------------------------------------------------------------------------------------------------ |
| `pairdraw-native-linux`   | a `.deb`               | 51 MB | installed with `apt` on clean Ubuntu 24.04 and 26.04 machines, window check `CHECK ok`, Vulkan on both |
| `pairdraw-native-windows` | a `.zip`, no installer | 79 MB | unpacked and started with only Windows on the `PATH`, `CHECK ok`, Direct3D 12                          |

Both are optimized builds. The Linux one takes about 40 minutes and the Windows one up to an hour.
GitHub once lost the Linux machine during that build ("The hosted runner lost communication with the server"); the job
then has to be started again from the page of the run.

- **Linux.** The package needs the C library of Ubuntu 24.04 or newer, so it is built there and not on
  `ubuntu-latest`, which is 26.04. It opens `.fig`, `.jam` and `.pen` from the file manager. On a machine with another
  package system it cannot be installed.
- **Vulkan 1.4.** The first package drew on the processor on Ubuntu 26.04, without an error in sight: Skia was told the
  system's version while the window opens 1.3. The workflow now fails when the canvas is not on Vulkan.
- **Windows.** The `.zip` brings Microsoft's C++ runtime. It adds no start menu entry and opens no files by double-click.
  The built-in browser and page import need WebView2, which Windows 11 has.
- **Not signed.** SmartScreen will warn at the first start ("More info", "Run anyway"). Only a person can see that, and
  how the icon looks in Explorer and in the taskbar.

## 6. Tested, measured, repaired

`rust/parity/window` drives the packaged app from outside, with real mouse and keyboard events of the system, and reads
the screen, the accessibility tree and the app's MCP server. The workflow "Native app in its window" installs the
packages the main workflow built on a clean runner and runs what `plan.json` there names.

### The baseline, before any repair

Packages of commit `2aeccd8f`, optimized as shipped, five runs each
([run 52070997793](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52070997793)). **Both machines draw
with the processor, not with a graphics card. These numbers compare one build with the next; they are not the speed a
person sees.**

- Linux: GitHub runner, Ubuntu 24.04, AMD EPYC 7763, 4 processors, 16 GB, Mesa lavapipe and llvmpipe. The package is
  49,820 KB, installed 224,580 KB.
- Windows: GitHub runner, Server 2025 (10.0.26100), AMD EPYC 9V74, 4 processors, 16 GB, Microsoft Hyper-V Video
  10.0.26100.1150, Direct3D drawn by WARP. The package is 77,257 KB, unpacked 243,288 KB.

Start on Linux: first picture after 4,086 ms (worst 5,921), usable after 4,163 ms (worst 6,036). About 60 % of that is
Mesa's software driver compiling shaders with an empty cache.

| Median / worst                                             | Linux           | Windows         |
| ---------------------------------------------------------- | --------------- | --------------- |
| idle: processor, % of a core                               | 0.0 / 0.0       | 0.0 / 0.2       |
| idle: memory of its own, MB                                | 463 / 469       | 276 / 278       |
| idle: memory in use, MB                                    | 494 / 500       | 227 / 229       |
| small: first page visible after a start with it, ms        | 6,480 / 6,706   | 1,058 / 1,080   |
| small: memory of its own when open, MB                     | 540 / 541       | 318 / 319       |
| small: saved, ms                                           | 56.4 / 56.5     | 48.0 / 48.6     |
| small: first layer as PNG, ms                              | 135 / 137       | 196 / 418       |
| small: first layer as SVG, ms                              | 801 / 824       | 409 / 868       |
| small: first layer as PDF, ms                              | 738 / 915       | 1,833 / 2,081   |
| gold-preview: first page visible after a start with it, ms | 13,446 / 13,715 | 5,456 / 5,736   |
| gold-preview: memory of its own when open, MB              | 1,387 / 1,387   | 807 / 810       |
| gold-preview: saved, ms                                    | 178 / 184       | 183 / 185       |
| gold-preview: first layer as PNG, ms                       | 421 / 434       | 761 / 804       |
| gold-preview: first layer as SVG, ms                       | 892 / 906       | 210 / 299       |
| gold-preview: first layer as PDF, ms                       | 1,391 / 1,439   | 2,844 / 2,877   |
| material3: first page visible after a start with it, ms    | 27,318 / 27,585 | 18,918 / 19,577 |
| material3: memory of its own when open, MB                 | 7,265 / 7,294   | 4,352 / 4,358   |
| material3: saved, ms                                       | 2,138 / 2,213   | 2,516 / 3,689   |
| material3: first layer as PNG, ms                          | 408 / 456       | 764 / 1,253     |
| material3: first layer as SVG, ms                          | 1,024 / 1,122   | 572 / 2,087     |
| nuxtui: most memory in use, MB                             | 8,015 / 8,015   | 8,010 / 8,010   |

Linux, ms between two pictures (typing: from the key to the picture), median / worst run:

|                       | pictures a second | p50             | p95             | p99             | longest         |
| --------------------- | ----------------- | --------------- | --------------- | --------------- | --------------- |
| 100 layers, pan       | 31.3 / 31.0       | 32.0 / 32.0     | 34.9 / 37.1     | 38.0 / 40.2     | 38.0 / 40.2     |
| 100 layers, zoom      | 20.7 / 20.7       | 47.8 / 48.0     | 60.0 / 62.5     | 75.5 / 77.4     | 75.5 / 77.4     |
| 100 layers, drag      | 30.0 / 28.7       | 33.3 / 35.1     | 37.9 / 38.8     | 72.6 / 79.7     | 72.6 / 79.7     |
| 100 layers, resize    | 19.3 / 19.0       | 52.0 / 53.0     | 56.0 / 56.3     | 78.3 / 85.0     | 78.3 / 85.0     |
| 1,000 layers, pan     | 27.3 / 25.3       | 33.0 / 34.2     | 66.7 / 83.6     | 96.6 / 100      | 96.6 / 100      |
| 1,000 layers, zoom    | 20.7 / 20.3       | 47.6 / 48.0     | 57.1 / 58.0     | 79.4 / 91.8     | 79.4 / 91.8     |
| 1,000 layers, drag    | 21.3 / 19.3       | 45.8 / 51.1     | 50.9 / 54.3     | 79.3 / 83.6     | 79.3 / 83.6     |
| 1,000 layers, resize  | 14.3 / 13.7       | 63.9 / 67.2     | 69.9 / 71.1     | 312 / 329       | 312 / 329       |
| 1,000 layers, typing  | —                 | 24.0 / 24.1     | 25.4 / 25.6     | 28.3 / 28.9     | 45.8 / 138      |
| 10,000 layers, pan    | 0.0 / 0.0         | 15,204 / 15,378 | 15,204 / 15,378 | 15,204 / 15,378 | 15,204 / 15,378 |
| 10,000 layers, zoom   | 0.0 / 0.0         | 10,360 / 10,478 | 10,360 / 10,478 | 10,360 / 10,478 | 10,360 / 10,478 |
| 10,000 layers, drag   | 4.7 / 4.3         | 222 / 226       | 259 / 262       | 259 / 262       | 259 / 262       |
| 10,000 layers, resize | 4.3 / 4.3         | 221 / 232       | 231 / 242       | 231 / 242       | 231 / 242       |
| 10,000 layers, typing | —                 | 31.8 / 32.7     | 944 / 995       | 1,424 / 1,475   | 1,544 / 1,595   |
| 100 layers, typing    | —                 | 22.7 / 22.9     | 24.0 / 24.3     | 25.3 / 26.9     | 27.0 / 27.2     |

`material3.fig` as PDF takes longer than the 20 seconds the MCP server allows, on both systems. `nuxtui.fig` was stopped
at a limit of 8,000 MB after about 10 seconds, before a page was visible. In one of five runs with 100 and with 10,000
layers on Linux the app was still busy after 60 seconds.

### The last measurement: files

The packages of `ae178394`, which holds a document in less memory, and the web app 0.22.5 in Chrome on the same Linux
runner ([run 52447805933](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52447805933)). Linux: Ubuntu 24.04, Intel Xeon 6975P-C, 4 processors, drawn by Mesa on the
processor; `nuxtui.fig` on another runner, an AMD EPYC 9V45, also side by side. Windows: AMD EPYC 9V74, 4 processors,
drawn by WARP on the processor; the web app was not measured there. Median / worst of five, `nuxtui.fig` once. The worst
start of the native app is the first one, before the driver has its shaders. The sections below hold the earlier builds.

| Median / worst                       | Native, Linux | Web, Linux    | Native, Windows |
| ------------------------------------ | ------------- | ------------- | --------------- |
| start: usable, ms                    | 916 / 2,379   | 1,703 / 2,005 | 1,116 / 2,304   |
| idle: memory of its own, MB          | 394 / 404     | 335 / 338     | 254 / 255       |
| small: first page visible, ms        | 775 / 1,427   | 2,381 / 3,846 | 648 / 1,815     |
| small: memory of its own, MB         | 500 / 502     | 619 / 623     | 313 / 336       |
| small: saved, ms                     | 46 / 48       | 100 / 105     | 85 / 92         |
| small: first layer as PNG, ms        | 94 / 97       | 92 / 104      | 127 / 169       |
| small: first layer as SVG, ms        | 108 / 145     | 27 / 36       | 125 / 127       |
| small: first layer as PDF, ms        | 434 / 444     | 106 / 117     | 566 / 607       |
| gold-preview: first page visible, ms | 1,309 / 2,094 | 3,788 / 6,113 | 1,488 / 1,507   |
| gold-preview: memory of its own, MB  | 562 / 564     | 851 / 865     | 383 / 394       |
| gold-preview: saved, ms              | 204 / 219     | 440 / 443     | 280 / 285       |
| gold-preview: first layer as PNG, ms | 351 / 357     | 1,685 / 1,724 | 417 / 420       |
| gold-preview: first layer as SVG, ms | 140 / 142     | 132 / 140     | 155 / 157       |
| gold-preview: first layer as PDF, ms | 718 / 729     | 793 / 812     | 976 / 980       |
| material3: first page visible, ms    | 2,288 / 2,962 | 6,183 / 6,628 | 2,499 / 2,829 * |
| material3: memory of its own, MB     | 1,050 / 1,067 | 1,159 / 1,168 | 901 / 908       |
| material3: saved, ms                 | 2,362 / 2,385 | 3,163 / 3,240 | 3,798 / 3,937   |
| material3: first layer as PNG, ms    | 307 / 311     | 6,538 / 6,688 | 343 / 351       |
| material3: first layer as SVG, ms    | 207 / 217     | 306 / 334     | 222 / 262       |
| material3: first layer as PDF, ms    | 4,233 / 4,313 | 6,466 / 6,516 | 5,103 / 5,293   |
| nuxtui: first page visible, ms       | 27,023        | 36,358        | 36,624          |
| nuxtui: most memory in use, MB       | 3,304         | 5,014         | 3,048           |

\* Two of the five. In the other three the tool took the loading screen, which rested for a second, for the page.

`nuxtui.fig` peaks 34 % below the web app and opens in three quarters of its time. The build before, `992c6ba1`, took
5,482 MB where the web app took 4,819, and 46.4 s where it took 48.0
([run 52297278790](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52297278790)).

**Not reached on Linux:** an idle window holds 59 MB more than the web app; the first SVG and PDF of a small file take
longer. By the median all else in the table is as good or better, within a few percent.

### The last measurement: the time between pictures

The same packages, both systems on an AMD EPYC 9V74 with 4 processors and no graphics card
([run 52303192691](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52303192691)). The wheel turns every 8 ms, like a touchpad. Until now it turned every 32 ms for panning and every
48 ms for zooming, and an app that shows each turn once could not come below that: the pan and zoom rows of the tables
further down are not comparable with these.

| p50 / p95 / longest, ms | Native, Linux  | Web, Linux      | Native, Windows |
| ----------------------- | -------------- | --------------- | --------------- |
| 100 layers, pan         | 20 / 21 / 24   | 33 / 33 / 50    | 56 / 62 / 62    |
| 100 layers, zoom        | 21 / 24 / 33   | 17 / 50 / 50    | 57 / 63 / 96    |
| 100 layers, drag        | 23 / 26 / 33   | 17 / 33 / 67    | 69 / 74 / 77    |
| 100 layers, resize      | 27 / 30 / 38   | 17 / 33 / 33    | 78 / 82 / 84    |
| 100 layers, typing      | 21 / 23 / 32   | 34 / 42 / 49    | 7 / 7 / 11      |
| 1,000 layers, pan       | 22 / 25 / 27   | 33 / 35 / 67    | 59 / 65 / 66    |
| 1,000 layers, zoom      | 24 / 29 / 34   | 17 / 46 / 50    | 58 / 70 / 76    |
| 1,000 layers, drag      | 25 / 28 / 34   | 67 / 83 / 118   | 70 / 75 / 78    |
| 1,000 layers, resize    | 29 / 30 / 94   | 67 / 83 / 100   | 79 / 82 / 84    |
| 1,000 layers, typing    | 22 / 24 / 92   | 64 / 75 / 208   | 7 / 8 / 91      |
| 10,000 layers, pan      | 45 / 69 / 71   | 33 / 54 / 433   | 76 / 120 / 129  |
| 10,000 layers, zoom     | 55 / 106 / 118 | 17 / 67 / 167   | 82 / 143 / 145  |
| 10,000 layers, drag     | 61 / 68 / 73   | 483 / 533 / 533 | 73 / 76 / 80    |
| 10,000 layers, resize   | 44 / 58 / 624  | 483 / 517 / 517 | 79 / 82 / 83    |
| 10,000 layers, typing   | 26 / 41 / 609  | 328 / 616 / 677 | 12 / 87 / 689   |

**Not reached without a graphics card:** panning and zooming in 10,000 layers, 21 and 14 pictures a second beside the web
app's 27 and 31. The web app shows the picture it has, moved and stretched, and draws a sharp one when the hand rests
(`renderer/retained-backing.ts`). The native app draws every picture sharp. Doing as the web app does would show a
blurred page while zooming, which is for the owner to decide.

### After the repairs, beside the web app 0.22.5

Linux: the package of commit `cc32f53f` and the web app 0.22.5 in Chrome, one after the other on the same GitHub runner,
Ubuntu 24.04, Intel Xeon 6975P-C, 4 processors, 16 GB, both drawn by Mesa on the processor
([run 52192022754](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52192022754)). Median / worst of five, `nuxtui.fig` once. Both keep the driver's compiled shaders
from one start to the next, as on a person's computer; the worst start of the native app is the first one, without them.
"Own" memory of the web app is its page and its graphics process.

| Median / worst                       | Native        | Web app 0.22.5 |
| ------------------------------------ | ------------- | -------------- |
| start: usable, ms                    | 910 / 4,184   | 1,717 / 2,197  |
| idle: memory of its own, MB          | 515 / 516     | 332 / 335      |
| small: first page visible, ms        | 952 / 2,232   | 2,396 / 4,104  |
| small: memory of its own, MB         | 602 / 608     | 618 / 622      |
| small: saved, ms                     | 46 / 46       | 102 / 114      |
| small: first layer as PNG, ms        | 93 / 95       | 97 / 109       |
| small: first layer as SVG, ms        | 155 / 582     | 26 / 46        |
| small: first layer as PDF, ms        | 427 / 441     | 112 / 168      |
| gold-preview: first page visible, ms | 1,929 / 2,894 | 3,807 / 6,093  |
| gold-preview: memory of its own, MB  | 678 / 699     | 848 / 854      |
| gold-preview: saved, ms              | 203 / 214     | 428 / 449      |
| gold-preview: first layer as PNG, ms | 338 / 381     | 1,710 / 1,731  |
| gold-preview: first layer as SVG, ms | 187 / 190     | 142 / 155      |
| gold-preview: first layer as PDF, ms | 715 / 716     | 818 / 908      |
| material3: first page visible, ms    | 3,435 / 3,664 | 6,190 / 6,974  |
| material3: memory of its own, MB     | 1,350 / 1,372 | 1,164 / 1,168  |
| material3: saved, ms                 | 2,371 / 2,410 | 3,128 / 3,208  |
| material3: first layer as PNG, ms    | 308 / 317     | 6,539 / 6,622  |
| material3: first layer as SVG, ms    | 258 / 263     | 321 / 351      |
| material3: first layer as PDF, ms    | 4,211 / 4,231 | 6,422 / 6,451  |
| nuxtui: first page visible, ms       | 62,272        | 40,990         |
| nuxtui: most memory in use, MB       | 7,141         | 4,790          |

**Not reached:** `nuxtui.fig` (86 MB, 315,274 records) opens 1.5 times slower than in the web app and takes 7.1 GB
instead of 4.8 GB. On `dbd7e2d7`, before records were converted on several threads, it was 1.7 times
([run 52173993112](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52173993112)). What is left is spread evenly over the layers' values, which are held as JSON. The
memory of an idle window and the first SVG and PDF of a small file are also larger and slower on Linux.

The time between pictures, twice, on the two processors GitHub happened to give: `d1a6e26b` on a Xeon 6975P-C
([run 52156452085](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52156452085)) and `cc32f53f` on the older Xeon 8370C ([run 52192022754](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52192022754)).

| p50 / p95 / longest, ms | Native, 6975P    | Web, 6975P       | Native, 8370C   | Web, 8370C      |
| ----------------------- | ---------------- | ---------------- | --------------- | --------------- |
| 100 layers, pan         | 18.6 / 20.9 / 24 | 33 / 33 / 50     | 28 / 30 / 34    | 33 / 50 / 62    |
| 100 layers, zoom        | 19 / 35 / 97     | 17 / 50 / 50     | 27 / 31 / 41    | 17 / 33 / 50    |
| 100 layers, drag        | 25 / 28 / 63     | 17 / 33 / 66     | 37 / 40 / 48    | 17 / 33 / 84    |
| 100 layers, resize      | 42 / 44 / 52     | 17 / 33 / 33     | 59 / 65 / 72    | 17 / 33 / 33    |
| 100 layers, typing      | 22 / 24 / 26     | 34 / 42 / 46     | 30 / 33 / 38    | 41 / 49 / 74    |
| 1,000 layers, pan       | 19.5 / 23.5 / 26 | 33 / 33 / 67     | 29 / 34 / 36    | 33 / 50 / 83    |
| 1,000 layers, zoom      | 19.9 / 35.7 / 60 | 16.7 / 48 / 50   | 28 / 38 / 44    | 17 / 33 / 67    |
| 1,000 layers, drag      | 27.5 / 29.8 / 59 | 50 / 67 / 96     | 40 / 43 / 47    | 83 / 117 / 149  |
| 1,000 layers, resize    | 44 / 47 / 98     | 50 / 67 / 83     | 62 / 67 / 131   | 67 / 100 / 100  |
| 1,000 layers, typing    | 22.8 / 24 / 28   | 62 / 72 / 208    | 31 / 35 / 87    | 80 / 96 / 271   |
| 10,000 layers, pan      | 31.5 / 45 / 61   | 33 / 83 / 367    | 47 / 77 / 83    | 33 / 50 / 500   |
| 10,000 layers, zoom     | 22.6 / 86 / 101  | 16.7 / 117 / 133 | 38 / 100 / 123  | 33 / 50 / 183   |
| 10,000 layers, drag     | 51 / 55 / 92     | 383 / 417 / 417  | 69 / 74 / 77    | 567 / 690 / 690 |
| 10,000 layers, resize   | 76 / 83 / 552    | 383 / 433 / 433  | 103 / 110 / 710 | 550 / 600 / 600 |
| 10,000 layers, typing   | 26.5 / 31 / 461  | 257 / 491 / 533  | 35 / 85 / 686   | 464 / 875 / 936 |

**Not reached on the slower processor:** panning and zooming in 10,000 layers. On the 6975P panning is as fast as in the
web app, on the 8370C it is not. Zooming, dragging and resizing in a small document are behind the web app on both: each
picture of the whole window costs the processor more here. Neither has a graphics card; what a Mac's own graphics driver
does is below. Dragging, resizing and typing in 10,000 layers are 5 to 13 times faster than in the web app on both.

The longest pause while typing in 10,000 layers is the recovery copy, which the web app also writes from the thread of
the window.

### Windows after the repairs

The package of `dbd7e2d7`, same runner type as in the baseline, drawn by WARP on the processor
([run 52173993112](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52173993112)). Median / worst of five.

| File         | First page visible, ms | Own memory, MB | Saved, ms     | PNG, ms     | SVG, ms   | PDF, ms         |
| ------------ | ---------------------- | -------------- | ------------- | ----------- | --------- | --------------- |
| none (start) | 1,300 / 6,642          | 276 / 276      | —             | —           | —         | —               |
| small        | 1,615 / 1,784          | 350 / 352      | 58 / 60       | 277 / 285   | 270 / 353 | 1,434 / 1,500   |
| gold-preview | 6,051 / 6,148          | 452 / 460      | 206 / 208     | 967 / 1,072 | 379 / 588 | 2,479 / 3,490   |
| material3    | 7,641 / 7,857          | 1,169 / 1,198  | 2,926 / 2,966 | 789 / 809   | 572 / 745 | 14,087 / 15,588 |

`nuxtui.fig` opened in 64.4 s with 6,654 MB at its peak, once, with `cc32f53f` ([run 52192022754](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52192022754)). The web app was not measured on Windows. The times of pictures from this run are left out: the driver
was behind, so they say when the app handed a picture over and not when it was drawn.

**Windows without a graphics card.** This is about virtual machines and remote desktops; a Windows computer with a
graphics card was not measured. With `cc32f53f`, where the app waits for the driver
([run 52192022754](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52192022754)), WARP took 0.9 to 1.1 s
for each picture of the window, in a document of 100 layers as in one of 10,000. The "34 pictures a second" in the
message of `f3095bbc` were pictures handed over, not drawn. Mesa on the processor draws the same window in 30 to 60 ms.

The cause is the one large shader that femtovg draws the interface with: WARP works through all of it at every pixel and
looks a sampler up anew each time. Now each kind of draw has a small shader there (ADR-076). One thing at a time,
1600 x 1000 pixels, median of eight ([run 52215259567](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52215259567)):

| ms                                | One shader | One for each kind |
| --------------------------------- | ---------- | ----------------- |
| a plain fill                      | 754        | 14                |
| a gradient                        | 765        | 24                |
| an image                          | 716        | 36                |
| an image, turned and enlarged     | 722        | 58                |
| an image drawn a third as large   | 736        | 92                |
| 500 small round boxes             | 753        | 150               |

The whole app, on the same kind of runner: before with the package of `368058d1`, one run
([run 52205891540](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52205891540)), after with that of
`cfde9660`, median of five ([run 52225973873](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52225973873)).

| p50 / p95, ms | 100 layers, before | 100 layers  | 1,000 layers | 10,000 layers |
| ------------- | ------------------ | ----------- | ------------ | ------------- |
| pan           | 1,136              | 55 / 61     | 57 / 64      | 73 / 116      |
| zoom          | 1,125              | 55 / 61     | 57 / 65      | 80 / 114      |
| drag          | 1,018              | 78 / 81     | 78 / 82      | 81 / 87       |
| resize        | 1,077              | 124 / 132   | 124 / 129    | 130 / 135     |

That is 9 to 18 pictures a second: usable, not smooth. A window that starts is ready after 1.5 s, the first time after
3.3 s (6.6 s before).

### macOS

The package of `34499a74` on a GitHub runner, a virtual Apple M1 with 3 processors, 7.5 GB and Apple's own graphics
driver, macOS 15.8.3 ([run 52161188930](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52161188930)).
Median of five.

| File         | First page visible, ms | Own memory, MB | Saved, ms | PNG, ms | SVG, ms | PDF, ms |
| ------------ | ---------------------- | -------------- | --------- | ------- | ------- | ------- |
| none (start) | 1,017                  | 89             | —         | —       | —       | —       |
| small        | 1,636                  | 119            | 163       | 111     | 86      | 435     |
| gold-preview | 4,424 (first run)      | 159            | 338       | 455     | 125     | 777     |
| material3    | 6,242                  | 691            | 3,678     | 308     | 148     | 4,465   |

| p50 / p95, ms | 100 layers  | 10,000 layers            |
| ------------- | ----------- | ------------------------ |
| pan           | 16.8 / 35.2 | 17.2 / 37.5              |
| zoom          | 17.6 / 51.1 | 19.1 / 52.1              |
| drag          | 16.7 / 20.1 | 34.8 / 65.5              |
| resize        | 16.7 / 21.3 | 49.6 / 97.1, longest 837 |
| typing        | 25 / 40     | 34 / 426, longest 1,108  |

The last measurement of files, the package of `f3c4bc95` on the same kind of runner
([run 52320398772](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52320398772)). Median / worst of five.
The web app was not measured there.

| File         | First page visible, ms | Own memory, MB | Saved, ms     | PNG, ms   | SVG, ms   | PDF, ms       |
| ------------ | ---------------------- | -------------- | ------------- | --------- | --------- | ------------- |
| none (start) | 1,016 / 9,549          | 89 / 90        | —             | —         | —         | —             |
| small        | 1,636 / 1,940          | 193 / 204      | 143 / 237     | 94 / 110  | 76 / 80   | 486 / 608     |
| gold-preview | 2,795 / 4,578          | 235 / 265      | 359 / 442     | 422 / 449 | 97 / 106  | 736 / 886     |
| material3    | 3,951 / 4,975          | 740 / 797      | 3,679 / 4,446 | 340 / 433 | 189 / 194 | 4,837 / 5,253 |

The worst start is the first one on a fresh machine.

The time between pictures, with the wheel turning every 8 ms. On the left the package of `f3c4bc95` from the same run: a
change was shown with one picture instead of two, and the clock Slint draws to on a Mac stopped after each and missed a
refresh. On the right that of `d9c54294`, where it keeps running while changes follow one another
([run 52348219528](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52348219528)). Median of five; 100 layers on the right of four, since GitHub's screen recorder
saw nothing in the first round, as in an earlier run.

| p50 / p95 / longest, ms | `f3c4bc95`    | `d9c54294`    |
| ----------------------- | ------------- | ------------- |
| 100 layers, pan         | 18 / 39 / 50  | 17 / 24 / 46  |
| 100 layers, zoom        | 18 / 37 / 60  | 17 / 22 / 84  |
| 100 layers, drag        | 18 / 37 / 74  | 17 / 22 / 71  |
| 100 layers, resize      | 18 / 37 / 52  | 17 / 22 / 45  |
| 100 layers, typing      | 29 / 43 / 82  | 22 / 35 / 74  |
| 1,000 layers, pan       | 18 / 37 / 57  | 17 / 22 / 59  |
| 1,000 layers, zoom      | 18 / 36 / 52  | 17 / 22 / 51  |
| 1,000 layers, drag      | 18 / 36 / 73  | 17 / 22 / 79  |
| 1,000 layers, resize    | 18 / 38 / 96  | 17 / 22 / 101 |
| 1,000 layers, typing    | 29 / 40 / 116 | 29 / 40 / 104 |
| 10,000 layers, pan      | 33 / 42 / 72  | 18 / 48 / 103 |
| 10,000 layers, zoom     | 34 / 52 / 78  | 32 / 67 / 87  |
| 10,000 layers, drag     | 18 / 36 / 50  | 17 / 35 / 70  |
| 10,000 layers, resize   | 17 / 36 / 534 | 17 / 34 / 552 |
| 10,000 layers, typing   | 35 / 51 / 469 | 34 / 51 / 632 |

That is 57 to 58 pictures a second for dragging among 100 and 1,000 layers (43 to 44 on the left), and 39 for panning and
31 for zooming in 10,000.

### Found and repaired

One commit each, most with a test that failed before. The code is shared, so macOS gets them too unless a system is named.

- **Lost work and endings.** A save keeps a copy before it writes; file names as long as the system allows can be saved;
  a `.pen` that nests too deep is refused instead of ending the app, and deep documents get room; a second start hands
  its files to the app that runs; a missing graphics driver is said in plain words; a debug build no longer panics on an
  id's hash; a font on Windows no longer ends the app.
- **Wrong results.** Ids of token links and component properties are drawn at random as in the web app; a text with a
  character no font has gets the web app's size; fallback fonts are picked by Unicode's scripts; the key order of
  strokes and text lengths is kept; the CLI reads a document whose text holds half a character; an agent that names a
  document which is not there gets an error; a save as `.pen` says what the file could not hold; the
  design check tells what it fixed for its own document only; a `.pen` takes libraries from at most two folders above it
  and never through a link, as in the web app (an app started from Finder took them from the whole disk), and a
  library's own images are found beside it; the MCP server keeps the fonts a `.fig` carries when it saves.
- **Shown wrongly.** The zoom percentage follows the wheel; the stroke width shown is the one drawn; ticks, the width of
  menus and the height of errors on Home are right; the handles of text on a path stand around its lettering; the export
  card counts layers; a page that does not load says so; Linux and Windows start in the system's language.
- **Memory.** One typeface for each font file, shared by all threads, and one preview for each saved file; fonts go when
  their thread ends; the design check forgets pages that are gone; the renderer's caches keep the web app's limits; the
  app brings an allocator of its own (ADR-075) and gives free memory back two seconds after the last picture. A
  document and its checkpoints share their layers until one is changed; the headers of a `.fig`'s records are kept as text;
  a window without a document has no canvas. Opening `nuxtui.fig` without a window, on one Linux machine: 4,810 MB at the
  peak (6,273 before), 2,059 MB after it (2,439).
- **Speed.** One drawing for each picture instead of each input; laid-out texts are kept; `.fig` records are read when
  something asks for them and shared between the layers made from them, and turned into layers on several threads; a
  save reads the document once; a `.pen` of 20,000 layers is read in 4.0 s instead of 9.9 s; the images of a PDF are
  packed outside the sandbox; of the layer tree only the row that changed is drawn anew; Windows without a graphics card
  draws with a small shader for each kind of drawing (ADR-076), and since `9a922885` every driver on the processor. A
  canvas change draws the window once, not twice; the rows of the layer tree and the names over frames stay while a
  layer is dragged or resized. The patches of a file's layers are made on several threads.
- **Found by walking through the app** (2026-12-29, the packaged app on Linux). A question about lost work no longer
  closes by a click beside it; a recovery copy that cannot be written is told; a save asks when the file is not the one
  that was read; the built-in browser that does not open says so instead of ending the app. The files of the last session
  come back, also those 0.22.5 had open. The search on Home goes to what it found; several files open at once. Text an
  agent draws in a font not used before has its true size in the answer. Tabs, the selection bar and Settings fit a small
  window, and the wheel stops at dialogs.

### Broken on purpose

`stable.py` in the same folder. Linux: Ubuntu 24.04, the installed package of commit `d1a6e26b`
([run 52156452085](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52156452085)). Windows: Server 2025, the
package of `dbd7e2d7` ([run 52173993112](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52173993112)), the
damaged files with that of `d1a6e26b`.

- **Killed while saving.** 60 kills each on `gold-preview.fig` and on a file with 2,000 layers, on each system. The file
  was whole every time. On Linux it was 9 and 7 times the old version and 51 and 53 times the new one, on Windows 28 and
  34 times the old and 32 and 26 times the new. macOS ([52186552928](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52186552928), the package of `c372509f`): 29 times the old and 31 times the new one on both files. Kills left up to ten temporary files; the next save removes them.
- **Damaged files.** 133 cut, altered and hostile files. Linux opened 23 and refused 110 with words, the slowest answer
  after 2.3 s; Windows opened 21 and refused 112; macOS opened 23 and refused 110. No crash, and no file wrote outside its folder.
- **One start that died, cause unknown.** In the update test of `35b794ec` the app ended two seconds after its start in
  a bare Ubuntu 22.04, with "free(): corrupted unsorted chunks" from glibc
  ([run 52681239473](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52681239473)). It did not come back:
  400 starts in ten bare systems, 80 of them Ubuntu 22.04, passed on `f0e82638`
  ([run 52698805629](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52698805629)), and so did over 1,000 in
  containers of the same system elsewhere. Valgrind finds no wrong access and no race in the C and C++ code of a start.
  The search found another fault, repaired in `bc054044`: libraries of the system called the SQLite, FreeType and WebP
  in the program. A start does not come through there, so this is not known to be the cause. That test now prints the
  stacks of a start that fails; the line "Forty starts" in a commit message repeats it.
- **Two hours of editing on Linux.** Passed with the package of `cfde9660` ([run 52225973873](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52225973873)): 268
  rounds of opening, drawing, typing, copying, undoing, zooming, an agent's work, exporting, saving and closing. 36
  handles, 26 threads and 26.9 s a round all along; 794 MB in the second quarter, 800 MB in the last.
- **Two hours on Windows.** Passed in the same run, without a graphics card: 203 rounds of 35.5 s, 2,174 handles and 17 to
  21 threads all along; 689 MB in the second quarter, 706 MB in the last. An early run failed: the pictures of an
  animation piled up in the driver, and the app showed what had happened a minute before; repaired in `929543df`.
- **Two hours on macOS.** Passed with the package of `cfde9660` ([run 52231302871](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52231302871)): 601 rounds of 12 s, 21
  handles and 11 threads all along; 340 MB in the second quarter, 342 MB in the last. The first run failed
  ([52189622404](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52189622404), the package of `c372509f`): memory went from 377 to 449 MB, 0.24 MB more each round. What
  stayed was found by following every allocation: the problems of pages that were gone, a look of a file on Home for each
  save, and a typeface for each thread that draws.
