# The native app: what is left before 1.0.0

Written on 2026-12-27, when all work on the native app moved from the owner's Mac to the cloud session. That session is
the lead now: it plans, builds, tests, reviews its own diffs, writes the docs and pushes. `rust/HANDOFF.md` says how the
code works, `rust/DECISIONS.md` why, `rust/RULES.md` what a port must hold, and `native-linux-windows.md` what was
measured. This page is the list of open work. Tick a box only with its proof, and keep the page true.

There is no deadline. The owner wants everything finished and stable first.

The commits since 2026-12-28 got new numbers on 2026-12-29, when the owner had the author's name corrected in them;
their content is the same. This page and `native-linux-windows.md` give the new numbers, runs before that show the old.

## Rules that stay

- **Push only to `BadryansahBangsawan/pairdraw`.** Never to `open-pencil/open-pencil`, never with force.
- **Never loosen a verdict:** no tolerance, waiver, accepted difference, skipped test, longer wait or retry without the
  owner's yes for that case.
- **No release, no `v*` tag, no publishing** without the owner's explicit yes. Merging everything into `main` is
  approved, but at the end, together with the release, as a plain merge that keeps the history. A push to `main`
  publishes pairdraw.dev, whose pages describe the native app.
- **No feature is removed** beyond ADR-066 without the owner.
- Signing keys and passwords stay where they are: in the repository's secrets and on the owner's Mac. Never print, log
  or commit one.
- Commits: conventional, one change each, no mention of tools or models.
- Work on `native/linux-windows`. When a stage is green on macOS, Linux and Windows, fast-forward `rust/rewrite` to it.

## Where things stand

- `rust/rewrite` holds the merge of macOS, Linux and Windows. On its commit `3914808167` the Mac passed 276 desktop tests
  and 53 of 53 flows; nine comparisons with the web app were exact over 9,036 cases. The MCP host had 155 passes and two
  known differences (`export_image/rand_5` and `rand_10`, off by 3 where 2 is allowed).
- `native/updater` holds the updater, and this page.
- The Mac cannot build the app any more: rustc took 21.5 GB for `pairdraw-desktop-ui`, and macOS killed it.

## The work, in this order

### 1. The updater

- [x] `native/updater` merged. `rust/shared/app-update` passed its tests on the Mac and accepted the published 0.22.5
      package. `rust/desktop/tests/update.rs` has never run: treat the card, the controller and the menu entry as
      untested code.
      **Proof:** `update.rs` runs with the desktop tests on the three systems: macOS [52125634902](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52125634902),
      Linux and Windows [52125634952](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52125634952).
- [x] Desktop tests, flows and clippy pass on the three systems, and a workflow runs the tests of `app-update` too.
      **Proof:** both runs, commit `574d00dd`; on macOS only `rand_5` and `rand_10` differ. `native-update.yml` tests
      `app-update`: [52103109199](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52103109199).
- [x] Pictures of the card, light and dark: offered, downloading, installing, ready, failed.
      **Proof:** `tests/update.rs` draws the five states in both themes; the pictures of run
      [52103109199](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52103109199) were looked at.
- [x] Check for Updates… stands below About in the macOS application menu and works from there. AppKit has to show it: a
      unit test only proves that the entry is added once.
      **Proof:** run [52125634939](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52125634939) asked the system for the open menu of the packed app
      (`rust/parity/window/mac.py`): About Pairdraw, then Check for Updates…
- [x] Installing on Windows and Linux. There the card only opened the page of the release; the web-based app installs by
      itself.
      **Proof:** `native-update.yml` installs the released 0.22.4 and lets the updater replace it by the released 0.22.5 on
      Windows (setup and MSI), Linux (`.deb`, `.rpm`) and macOS:
      [52161188976](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52161188976).

### 2. A Mac app the owner can open

- [x] A job builds "Pairdraw Native.app" for Apple silicon, optimized as shipped, and uploads it so that the executable
      bit and the signature survive. Build it with `PAIRDRAW_DATA_ID=engineer.badry.pairdraw.native`: without it the app
      opens the settings, drafts and keys of the installed Pairdraw. `bundle.sh` refuses such a build; keep that check.
      **Proof:** job "download (macos)", artifact `pairdraw-native-macos`: signature valid after unpacking,
      window check `CHECK ok` ([52115733250](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52115733250), [52125634902](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52125634902)).
- [x] The memory of that build is found and brought down. If the only way costs speed in the finished app, measure the
      cost and ask.
      **Proof:** the interface is split into nine crates; the largest rustc takes 1.8 GB on the Mac runner
      (21.5 GB before) and 3.5 GB on Linux. Nothing of the finished app changed for it.
- [ ] The owner has the list of `native-hand-check.md`, and every finding is repaired.

### 3. Large files and 10,000 layers

- [x] `nuxtui.fig` opens under 8,000 MB; `material3.fig` exports to PDF within the 20 s of the MCP server.
      **Proof:** 7,039 MB at its peak (one run); the first layer as PDF in 5.5 s (median of five) on GitHub's Linux
      ([52156452085](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52156452085)).
- [x] Opening, peak memory, pan and zoom are no slower and no bigger than in the web-based app 0.22.5 on the same runner.
      **On Linux, the only system where both were measured:** every file opens faster, and the peak of
      `nuxtui.fig` is below the web app's (3,304 MB, web 5,014). Not reached: an idle window (394 MB, web 335), panning and zooming in 10,000 layers without a
      graphics card (45 and 55 ms, web 33 and 17). **Accepted** by the owner, see "The owner decides".
- [x] The comparisons with the web app stay exact, above all `core-editor-e9-rs` and `fig-patch-rs`.
      **Proof:** every recorded comparison replayed on macOS after the rewrite of how layers are held
      ([52436764041](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52436764041), `ae178394`): only the 8 of `design-jsx-graph-rs` differ, which are not wrong (part 6).

Known from reading: every record is decoded whole at the start and copied up to four times (`Reader::open`, `whole`,
`Interpreter::new`, `SourceIndex::create`), and the blobs are JSON numbers of about 72 bytes per byte. The web app keeps
headers and decodes on demand (`packages/fig/src/document/read.ts`); `rust/site-viewer/src/fig.rs` does it already.

### 4. Moving from 0.22.5 to 1.0.0

An installed 0.22.5 reads `releases/latest/download/latest.json` and replaces itself. So 1.0.0 reaches people without
their choosing a new app, and nothing of theirs may be lost.

- [x] Settings, recent files, drafts and recovery copies move over (ADR-077, the owner's choice of 2026-12-28).
      **Proof:** 0.22.5 as released updates itself to 1.0.0 and all four are there: .app, .deb, .msi and .exe
      ([52447713309](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52447713309), `9e0e1ada`).
- [x] On macOS both are readable. Settings: `localstorage.sqlite3` below `~/Library/WebKit/engineer.badry.pairdraw`, table
      `ItemTable`, UTF-16 values under the same keys as `rust/desktop/src/storage.rs`. Drafts: `IndexedDB.sqlite3` beside
      it; the `.fig` and the preview are whole files (`*.blob`, named in `BlobFiles`), name and time are in the
      serialized `meta` record. WebKitGTK may be the same. WebView2 stores both in its own format.
      **Proof:** `rust/shared/webview-storage` reads what 0.22.5 wrote on each system as 0.22.5 itself reads it
      ([52447713279](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52447713279)).
- [x] The old data is only read, never changed or deleted. A failed takeover does not stop the app and can run again.
      **Proof:** `rust/desktop/tests/takeover.rs` and `rust/shared/takeover`: killed on the way, a full disk, damaged data.
- [x] The released app is "Pairdraw" with the identifier `engineer.badry.pairdraw` on every system. On macOS its program
      is named `Pairdraw`, as in 0.22.5. The old updater reads the program's name from the new `Info.plist` there, but on
      Linux it starts the old path again, `/usr/bin/Pairdraw` (from its source; `native-takeover-update.yml` proves it).
- [x] Tested on a clean machine per system: install the real 0.22.5, give it settings, files and an unsaved draft, update
      through a feed of the test's own, then check that one app is left, that it opens, and that everything is there.
      Also with an interrupted download and a full disk.
      **Proof:** the same run, on every system; one app is left and it runs. On five Linux distributions the package also
      installs over 0.22.5 with and without recommended packages, and opens a document. In the run's first attempt two
      jobs ended before 1.0.0 was there: a server of openSUSE did not answer, and once 0.22.5 on Windows never connected to
      its own MCP server. **It cannot show** the release key, GitHub's own redirects, the buttons of the old update window
      and Apple's notarization.

### 5. The release path

- [x] `build.yml` and `tools/release` build the native app instead of the web-based one: macOS on both chips, Windows and
      Linux with the kinds of package 0.22.5 has, and the same `latest.json`.
      **Proof:** the rehearsal [52173993134](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52173993134) runs the same steps without publishing. It made the 33 files of the
      release 0.22.5, by the same names, and a `latest.json` with the same 18 entries and addresses. Apple's notarization
      and the real key can only show at a release.
- [x] A release build gets `PAIRDRAW_UPDATE_ENDPOINT` and `PAIRDRAW_UPDATE_PUBLIC_KEY`. The key is the repository variable
      `UPDATER_PUBLIC_KEY`, not `desktop/updater.key.pub`: that file is an upstream key that nothing uses.
      **Proof:** `tools/release/release-packages/tests/native/{updater,program}.test.ts`: a build without the feed or with
      the upstream key stops.
- [x] The trusted comment of each signature names the version, as `version:1.0.0`. The native updater refuses a package
      without it. The macOS package holds one `.app` and no `._` files.
      **Proof:** the same run checks every signature with `minisign` and its version (`assemble.ts`), and lists the macOS
      archives of both chips ("Check the macOS app").
- [x] A pre-release never becomes `releases/latest`; the tool passes `--latest=false` today.
      **Proof:** `tests/native/draft.test.ts` beside it.
- [x] Version numbers are one: 0.22.5 stands in about 25 places, the native app says 0.1.0. The owner chose
      **1.0.0-beta.1**, downloaded by hand, then **1.0.0**.
      **Proof:** `bun run check:version` in the gate; `bun run version:set 1.0.0-beta.1` changes them all, and the packages
      of all three systems carry the pre-release.
- [x] Recommended for the beta: keep its own name and data, so that it can stand beside 0.22.5. Then settle what happens
      to that data when 1.0.0 replaces it.
      The beta is built with its own name and data. **Decided:** 1.0.0 offers to import that data (ADR-077).
- [x] The npm package `@pairdraw/mcp` 0.22.5 offers 177 tools under old names, the native app 40.
      **Decided:** the server is inside the app, and the npm package's servers retire (ADR-033 stands). **Proof:** every package holds
      `pairdraw-mcp`. From the packaged .app (both chips), .deb and AppImage (x64 and ARM), .msi and .zip it answers and
      reaches the app; in the .rpm, the .exe setup and the packages for Windows on ARM it was only looked for (rehearsal
      [52436764020](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52436764020), `ae178394`). All 1,029 recorded MCP cases match on the three systems.
      **Decided** (2026-12-29): the package is still published, only for `pairdraw-connect`, which was in it (ADR-033,
      amendment). **Proof:** `packages/mcp/tests/package.test.ts`; the packed package, installed with npm, starts the
      companion, and its two old names say on stderr where the server is and exit 1.

### 6. Known gaps

Some may be closed on `native/linux-windows` already; check before you start.

- [x] The key for distributing off macOS: Ctrl+Alt+V is taken twice.
      **Decided:** Ctrl+Alt+V stays "paste properties". Distributing down has no key of its own off macOS (the owner's choice of 2026-12-29); its menu entry and button work.
- [x] A library component dragged to the canvas.
      **Proof:** `rust/desktop/tests/u9.rs`.
- [x] Shift while dragging a padding or a gap.
      **Proof:** `rust/desktop/tests/canvas_input.rs`; the step is the big nudge of the settings.
- [x] A message when a page fails to load in the built-in browser.
      **Proof:** `cargo test --lib browser` in `rust/desktop`.
- [x] CLI: `tokens --import` and `--project`, "Unported" answers of `/rpc`, and help that still lists `eval`, `agent` and
      `models`.
      **Proof:** `rust/app/tests/{tokens,help}.rs`; `rust/shared/core-rpc` answers the read commands as the web app does,
      1,919 of 1,919. Three commands answer `{}` there as in the web app.
- [x] `/rpc` gives real answers to `font-status`, `query` and `tokens` (the owner's choice of 2026-12-28).
      **Proof:** `rust/shared/core-rpc/tests/replay.rs` compares them with what the web app's commands give once awaited, and
      `rust/desktop/tests/mcp.rs` asks for them in the app. Half an emoji becomes U+FFFD, where the web app writes `\ud83d`.
- [x] The export card calls every top layer a frame.
      **Proof:** it counts layers where not every file is a frame; `tests/side_panels.rs`.
- [x] `SKILL.md` and `scene-graph.md` against the code.
      `scene-graph.md` is right. `SKILL.md` is rewritten, not merged. **Decided:** the recorded answers of `read_skill` may be
      renewed for its text, and no other recording. **Proof:** done in `377884ba`; the MCP tests pass on the three systems.
- [x] Caches without a limit.
      **Proof:** the renderer's caches have the web app's limits, decoded images 512 MB (`renderer/src/cache.rs`).
- [x] A connector whose box and bends stay the same is not saved.
      **Proof:** `rust/desktop/tests/save_parts.rs` finds the route of every connector in the saved file.
- [x] The known differences are repaired where the native app is wrong (the owner's choice of 2026-12-28): 8 of
      `design-jsx-graph-rs`, 2 of `core-design-tokens-css-rs`, and the pictures of `circle-text.fig` over MCP.
      The 2 are repaired (678 of 678). The 8 are not wrong: the recorder's own codec sorts the keys of a colour when it
      hands over the graph (`a, b, g, r`), and a colour without a helper is printed in that order; no colour in the web app
      has it, and printing it would change exports that are right. The pictures
      were a fault and are repaired: exports are drawn at CanvasKit's precision (ADR-073), and the MCP tests pass on macOS
      for the first time ([52436764005](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52436764005)).
- [x] The memory of a large document: the way records and layers are held is rewritten.
      **Proof:** `nuxtui.fig` peaks at 3,304 MB where the web app takes 5,014 on the same runner, and opens in 27.0 s
      where it takes 36.4; 3,048 MB on Windows (`ae178394`, one run each,
      [52447805933](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52447805933)).
- [x] `text-7.2`: one text layer of the audit differs by at most 34 levels. Its file is not in the repository, so it
      cannot be looked at from here. **Parked** by the owner on 2026-12-29.
- [x] A draw.io label with half a character (`surro.drawio`) sat 3 pixels too high.
      **Proof:** any text with a character no font has kept its old height, not only that label; offline also one of a
      script whose font did not come. `measures_a_text_with_a_character_no_font_has` in `rust/shared/core-font-host`.
- [x] Big `.pen` files read slower than in the web app.
      **Proof:** 20,000 layers on one Linux machine, `info`: 9.9 s before, 4.0 s now, 3.8 s of it on the processor;
      the web app takes 3.7 s of processor time, on several cores. `pen-graph` 1,703, `pen-write` 217, `pen-ops` 393: the same.
- [x] A false `syncedAt` in the MCP host.
      **Proof:** only the transcript tests pin the clock (`EditorSessionHost`); no program of the app does.
- [x] The script tables in `prepare.rs`.
      **Proof:** `rust/shared/core-font-host/src/scripts.rs` holds the ranges of Unicode 17.
- [x] The handles of text on a path, which used the box of the layer.
      **Proof:** `rust/shared/scene-graph/src/text_path.rs`; `canvas-input-rs` 699 of 699.
- [x] The gates of the sister crates of everything changed since 2026-12-24.
      **Proof:** `f3c4bc95`: every shared crate passes on the three systems ([52303192652](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52303192652)); every recorded
      comparison is replayed on macOS ([52303192754](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52303192754)), and only the known differences are left: 8 of
      `design-jsx-graph-rs` and 2 of `core-design-tokens-css-rs`, which the owner decides on.
- [x] The branch `docs/cloud-sisa` compared with what landed, before it is dropped.
      **Proof:** compared file by file; nothing of it is missing here.
- [x] The web-based app's other open branches are not part of this; leave them.
      **Left** as they are.

### 7. Stable

- [x] The app is killed while it saves, again and again: no file is lost or half written.
      **Proof:** 120 kills on two files on each system, the file whole every time: Linux [52156452085](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52156452085),
      Windows [52173993112](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52173993112), macOS [52186552928](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52186552928).
- [x] Damaged, cut and hostile files give an answer, never a crash.
      **Proof:** 133 files on each system, no crash and nothing written outside the folder: Linux and Windows
      [52156452085](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52156452085), macOS [52173993112](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52173993112).
- [x] Two hours of editing by script: memory and handles do not grow without end. The package of `cfde9660`: Linux and
      Windows in [run 52225973873](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52225973873), macOS in [run 52231302871](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52231302871).
- [x] The whole suite five times in a row on each system without one failure. Tests that sleep for a double-click get a
      clock of their own (`app.input.at`, as in `tests/last.rs`).
      **Proof:** `82e05340`, every job five turns: Linux and Windows [52258809440](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52258809440), macOS
      [52258809536](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52258809536). Only the known differences of the MCP transcripts differ, in every turn the same: six pictures
      of `circle-text.fig` on Linux and Windows, `rand_5` and `rand_10` on macOS. A push whose message has the line
      `Five turns` does it again. Once more on `d9c54294`, with the same result: Linux and Windows
      [52339190987](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52339190987), macOS [52339190922](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52339190922).
- [x] The numbers of `native-linux-windows.md` measured again at the end, also on macOS.
      **Proof:** files on Linux and Windows [52297278790](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52297278790), their pictures [52303192691](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52303192691);
      files on macOS [52320398772](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52320398772), its pictures [52348219528](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52348219528). A Windows computer with a
      graphics card was never measured.

### 8. Release

- [ ] Everything above is ticked or parked by the owner, with the reason here.
- [ ] The owner says yes to 1.0.0-beta.1 again. The yes of 2026-12-30 was taken back on 2026-12-31: no tag and no release, not
      even a beta, before section A of part 9 is done.
      Done under the first yes: Site disabled, and `main` moved to `5991e3ef` without a run of Site.
- [x] No crash when a system dialog opens while an agent's label moves (macOS), found by the owner before the tag was set.
      **Proof:** `check-dialog.mjs` opens the real dialog of macOS by menu and by Command+O while a label moves. The app of
      `a7aed2f6` crashes [52803803984](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52803803984), the repaired one stays [52814746206](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52814746206). `df99ae86` passes on macOS
      [52814746168](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52814746168), on Linux and Windows [52814746328](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52814746328), and in the rehearsal with all six
      packages [52814746197](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52814746197).
- [ ] macOS no longer asks about "unexpectedly quit while reopening windows" after crashes. The app now tells macOS to leave its windows
      alone, and macOS logs that it does. The question never came on GitHub's Mac, not even with the old app after five crashes
      [52814830253](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52814830253), so only the owner's Mac can show this.
- [ ] 1.0.0-beta.1 is tagged, built and published, after that yes.
- [ ] The owner says yes to 1.0.0.
- The steps, who does each, and the way back: [`native-release.md`](native-release.md).

### 9. What the owner found on a real Mac (2026-12-31)

Tried by the owner on Apple silicon with the builds of `8edc381a` and `a5c820cd`; the app is the same at `5991e3ef`. First every
finding is tried again in the packaged app on macOS, Linux and Windows, then repaired with a test that fails on the old code,
then tried again on the three. "Not here" is a result with its proof. A box is ticked when no system is open in the table;
its proof is the row there and the runs above the table.

**A. Holds the release**

- [x] **A1** An agent's `render` can end the app: JSX that calls itself without end, or some hundred nested frames; `while(true)` holds the window for a minute. The agent gets a message, the window keeps moving.
- [x] **A2** The first `render` of a session fetches the list of web fonts on the window's thread; a network that never answers holds the window for 30 s.
- [ ] **A3** After undoing a new page, or deleting the page in use, every call of an agent fails with "Page not found". Repaired and proven as first asked; open since 2027-01-01: an agent may not delete the only page either.
- [x] **A4** A long text holds the window at every save, with the square of its length.
- [x] **A5** Calls while a large file loads reach the empty tab that stands in for it; the work is lost without a message and an empty draft stays.
- [x] **A6** Found by the probes: the built-in browser ends the app on macOS as soon as an address is sent.
- [x] **A7** Found by the probes: on macOS the canvas stays empty after a start with a file, until a click.
- [x] **A8** Found by the probes: an agent's call reads the system's store of keys on the window's thread.
- [x] **A9** Found in the code: `image_ai` of an agent makes its picture on the window's thread, which can hold the window for as long as the service takes.
- [x] **A10** Found in the code: calls to the built-in browser wait on the window's thread.
- [x] **A11** Found in the code: a design nested past about 1,200 levels, opened or pasted by a person, ends the app on macOS, whose first thread had 8 MB of stack.

**B. Wrong results**

- [x] **B1** Undo of one agent takes back the step of another.
- [x] **B2** `defineVars`, `defineMode`, `designVar` and `designMode` do nothing in `render`; the examples of the documentation fail.
- [x] **B3** `page list` shows the internal page, and `page switch` to it breaks every later call.
- [x] **B4** `get_code` refuses `depth`, `ids` and `max_bytes`, and `lint` refuses `suggestions`, which their schemas offer.
- [x] **B5** Misleading messages: `render` without a document, `image_ai` vectorize without a key.
- [x] **B6** Redo of Outline Stroke makes new ids, so a later redo misses its layer.
- [x] **B7** An instance does not follow when a component is moved into its main component.
- [x] **B8** `set_image_fill` with an http or https address always fails.
- [x] **B9** `image_data` passes the limit of 4096 pixels.
- [x] **B10** A Layers panel closed in 0.22.5 is open after the takeover.
- [x] **B11** Rich text from a web page is pasted as plain text; 0.22.5 makes layers.
- [ ] **B12** Wrong input of an agent is answered with ok: `reparent_node` into itself, a size of 1e308, `component create` with a deleted id, `export_image` with a negative scale.
- [x] **B13** Found while repairing B12: a number that is not whole, or a list or text over its length, is accepted from an agent; 0.22.5 refuses it.
- [x] **B14** Found while repairing B11: HTML nested past about 60 elements is still pasted as plain text; 0.22.5 makes layers.
- [x] **B15** Found by the probe of B11: on Windows the hidden page that reads a pasted web page takes the keyboard, and the next keys do not reach the window.
- [x] **B16** Found while repairing B13: `document recent` and `design_memory get` accept arguments that belong to another action; 0.22.5 refuses them.

**C. In the way**

- [x] **C1** The window buttons of macOS leave the tab box when the title changes or the window is recorded.
- [x] **C2** After quitting with an unsaved new design, Home opens on Recent and does not show the draft; the draft has no preview.
- [x] **C3** The card about the beta's work covers the hint of the first step; the update card uses the same place.
- [x] **C4** Tabs scrolled out of view are missing from the accessibility tree.
- [x] **C5** The menu bar shows no shortcut for Layers Panel, Design Panel and Keyboard Shortcuts.
- [x] **C6** The mark of unsaved changes stays after everything is undone.
- [x] **C7** Every call of an agent runs on the window's thread; a `render` of 10,000 layers holds it for 6 to 9 s.
- [x] **C8** No call of an agent is answered while a dialog of macOS is open.
- [x] **C9** The Zoom tool stays on when Z is held and another app comes forward.
- [x] **C10** A divider page cannot be renamed, deleted or right-clicked.
- [x] **C11** A typed zoom is lost by a click outside its field.
- [x] **C12** Escape does not stop following an agent.
- [x] **C13** Command, Control or Alt with Enter does nothing in the comment field.
- [x] **C14** Comments show headings, quotes, code blocks, tables and task boxes as raw Markdown.
- [x] **C15** The selection is lost after undo and redo of Auto Arrange and Push Changes to Main Component.
- [x] **C16** The guide for agents names features that are gone, and does not say that a document's content is data.
- [x] **C17** The slider of a font axis ignores Enter, and every arrow key is an undo step.
- [x] **C18** Saving a large file holds the window, also by itself.
- [x] **C19** Found in the code: Import element of the built-in browser waits up to 30 s on macOS, because its wait does not fetch mouse events.
- [ ] **C20** Found in the code, as in 0.22.5: deleting the last layer inside a nested layer of a component does not reach its instances.
- [x] **C21** Found by the probe of D3: a Google font with a space in its name, such as Open Sans, never comes from Google, and `set_image_fill` refuses an address with a space. A browser encodes it, the app did not.
- [x] **C22** Found while repairing A10: the person's own Import page, pictures and snapshots of the built-in browser hold the window until the page answers, up to 70 s.
- [x] **C23** Found while repairing A9: the picker of stock photos reads the system's store of keys on the window's thread.
- [x] **C24** Found in the code: refreshing a browser snapshot whose page is not the one in the window fails at once; 0.22.5 waits 10 s for the page.
- [x] **C25** Found while proving J6: when the app cannot read a captured page, the agent still hears `imported: true` and nothing arrives.
- [x] **C26** Found while proving J6: a captured page nested deeper than about 60 elements is refused as unreadable; the format allows 256 levels.

**D. Approved by the owner on 2026-12-31, after A and B**

- [x] **D1** File > Open takes `.drawio`, `.dio`, `.html`, `.htm` and `.xhtml` again and never writes to that file.
- [x] **D2** Settings take typed numbers beside the choices: recent files 1 to 1,000, nudges 0.1 to 1,000 px, log entries 50 to 20,000.
- [x] **D3** Settings > Fonts shows the downloaded fonts, with Refresh, Clear cache and the download of the fallback fonts.
- [x] **D4** File > Open takes `.mmd` and `.mermaid` again, by D1's rules (the owner's decision J10 of 2027-01-01).

**E. Ticks and tests that do not prove their claim**

- [x] **E1** Shift while dragging a gap has no test.
- [x] **E2** "A message when a page fails to load" tests a mark, not the message.
- [x] **E3** "has kept its old height" tests that there is a measure, not the height.
- [x] **E4** The test of Check for Updates… is skipped for a reason that is gone, and no workflow runs `mac.py`.
- [x] **E5** `native-parity.yml` is red for 8 cases of `design-jsx-graph-rs`, which would hide a ninth.
- [x] **E6** `stable.py` allows 5 % and 40 MB a part, and 60 s and 4,000 MB, without a decision of the owner.
- [x] **E7** Missing kinds of tests: a real dialog with a moving label, undo of two agents, the documentation's JSX from end to end, the time of a long text.

**F. Never tried on the owner's Mac:** context menu, command palette, export card, Variables window, built-in browser, paste from
other apps. Tried on Linux and Windows with the rest.

Runs before the repairs, on the packages of [52814746328](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52814746328) and [52814746168](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52814746168): agent calls
[52929962823](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52929962823), A1 and C7 [52931181713](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52931181713). The interface
and the parts never tried on a Mac: [52944937526](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52944937526). They are red because the findings happen. Times are how
long the window's thread did not answer.

Runs after the first repairs, on the packages of `c61abd21`: Linux and Windows [52980558484](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52980558484), macOS [52982150587](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52982150587). A11
before its repair: [52981363032](https://github.com/badryansahbangsawan/pairdraw/actions/runs/52981363032). "Open" stands where nothing was tried yet.
Runs on the packages of `214c51c0`: [53008858905](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53008858905) (A2, A11, C1, C4, D1, D2, D3), [53010411610](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53010411610) (A9, A10, B14), [53011683218](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53011683218) (B11, C6, paste), [53012909980](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53012909980) (B15).
Runs on the packages of `0785e6b4`: [53041526296](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53041526296) (A1, A8, A10, B3, B11, B13, B15, C7, C18, C19, C21, D3), [53046191961](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53046191961) (A5), [53063216170](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53063216170) (D4, before its repair).

Run on the packages of `4ac82e37` and, for macOS, `29b7f85c`: [53055881340](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53055881340) (D4; A5, B5 and D1 once more).
The findings made while repairing, B16, C16 and C22 to C26: on the packages of `0785e6b4`, before their repairs, [53085720349](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53085720349); on those of `a46d85cb`, after them, [53085745330](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53085745330). C23 on Linux alone: [53087000316](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53087000316) and [53087028892](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53087028892).
A5 is red in 53041526296: its probe called before the file had reached the running app and took the true answer, that no document is open, for a finding. It goes by the order of the answers now.

The tests of E1 to E5 ran on `214c51c0`: macOS [53001301610](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53001301610), Linux and Windows [53001301770](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53001301770), E3 [53001301766](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53001301766), E5 [53001301614](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53001301614).

E6, two hours of editing with the limits the owner set (2 % and 20 MB a part), in the last quarter against the second: macOS 292 to 295 MB, Linux 706 to 709, Windows 523 to 526; handles and the time of a round stay. Killed 120 times while saving, each file stays whole; of 133 damaged files each opens or is refused with words, within 2,000 MB: Linux and Windows [53068459683](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53068459683), macOS [53072339827](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53072339827), on the packages of `3702b2fa`.

E7: the dialogs of the system while the label of an agent moves, on the packages of every run, on Linux and Windows [53083105368](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53083105368), on macOS [53070909281](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53070909281). Undo of two agents, the examples of the authoring reference and the time of a long text are tests of `rust/desktop`, in the same runs and in [53070909298](https://github.com/badryansahbangsawan/pairdraw/actions/runs/53070909298).

The probe of A9 orders `generate` and `remove_background`; `vectorize` goes to an address outside and is tested in `rust/desktop/tests/agent_calls.rs`. The probe of D1 starts the app with the file. Opening it through the dialog of File > Open is tested in `rust/desktop/tests/imported.rs`, with a dialog of the test.

A1 and A5 are red in the runs after the first repairs because each repair left something: a render that is refused for its nested auto layout leaves 129 of
its layers behind, and a render that waited for a file to load is made twice.

What happened in the app before the repairs (_before_) and after them (_after_):

| Item | macOS                                                                                                                                                                                                                                                     | Linux                                                                                                                                                                                                                | Windows                                                                                                                                                                                                                     |
| ---- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A1   | before: dies (endless function; 10,000 deep; 1,212 nested frames); `while(true)` 61 s<br>after: a message each time, `while(true)` ends after 11 s; 129 layers of a refused render stay<br>after the second repair: a message each time and nothing stays | before: lives with a message; `while(true)` 61 s<br>after: a message each time, `while(true)` ends after 11 s; 129 layers of a refused render stay<br>after the second repair: a message each time and nothing stays | before: dies at 4,625 nested frames; `while(true)` 61 s<br>after: a message each time, `while(true)` ends after 11 s; 129 layers of a refused render stay<br>after the second repair: a message each time and nothing stays |
| A2   | before: stands still 30.2 s<br>after: 0.05 s                                                                                                                                                                                                              | before: 30.7 s<br>after: 0.02 s                                                                                                                                                                                      | before: 30.3 s<br>after: 0.07 s                                                                                                                                                                                             |
| A3   | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| A4   | before: 2.2, 9.7 and 24.2 s for 25, 50 and 100 thousand characters<br>after: 0.35, 0.7 and 1.9 s                                                                                                                                                          | before: 0.6, 1.7 and 5.6 s<br>after: 0.3, 0.5 and 1.0 s                                                                                                                                                              | before: 1.4, 4.3 and 15.1 s<br>after: 0.35, 0.7 and 1.5 s                                                                                                                                                                   |
| A5   | before: happens<br>after: calls wait and land in the file, but twice<br>after the second repair: each call waits or hears that the file loads, nothing is lost or left                                                                                    | before: happens<br>after: calls wait and land in the file, but twice<br>after the second repair: each call waits or hears that the file loads, nothing is lost or left                                               | before: happens<br>after: calls wait and land in the file, but twice<br>after the second repair: each call waits or hears that the file loads, nothing is lost or left                                                      |
| A6   | before: aborts<br>after: not here                                                                                                                                                                                                                         | not here                                                                                                                                                                                                             | not here                                                                                                                                                                                                                    |
| A7   | before: empty in 6 of 6 starts on GitHub's Mac<br>after: not here                                                                                                                                                                                         | not here                                                                                                                                                                                                             | not here                                                                                                                                                                                                                    |
| A8   | after: 0.01 s while the keychain is locked for 15 s                                                                                                                                                                                                       | before: up to 20 s with a stuck keyring<br>after: 0.02 s while the store is silent for 15 s                                                                                                                          | nothing locks the store there; `agent_calls` holds one and passes                                                                                                                                                           |
| A9   | after: 0.06 s, another agent waited 1.0 s once                                                                                                                                                                                                            | after: 0.05 s while the service is silent                                                                                                                                                                            | after: 0.17 s                                                                                                                                                                                                               |
| A10  | before: other agents wait 8 s for a busy page<br>after: 0.09 s                                                                                                                                                                                            | before: others wait 7.9 s for a busy page<br>after: 0.05 s                                                                                                                                                           | before: other agents wait 7.9 s<br>after: 0.08 s                                                                                                                                                                            |
| A11  | before: dies with a file of 1,500 levels<br>after: not here                                                                                                                                                                                               | not here                                                                                                                                                                                                             | not here                                                                                                                                                                                                                    |
| B1   | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| B2   | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| B3   | before: happens<br>after: switching to it is refused; still listed (owner)<br>after the second repair: not listed                                                                                                                                         | before: happens<br>after: switching to it is refused; still listed (owner)<br>after the second repair: not listed                                                                                                    | before: happens<br>after: switching to it is refused; still listed (owner)<br>after the second repair: not listed                                                                                                           |
| B4   | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| B5   | before: both happen<br>after: not here                                                                                                                                                                                                                    | before: only `render`<br>after: not here                                                                                                                                                                             | before: only `render`<br>after: not here                                                                                                                                                                                    |
| B6   | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| B7   | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| B8   | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| B9   | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| B10  | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| B11  | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| B12  | before: happens<br>after: the scale is refused, the others wait for the owner                                                                                                                                                                             | before: happens<br>after: the scale is refused, the others wait for the owner                                                                                                                                        | before: happens<br>after: the scale is refused, the others wait for the owner                                                                                                                                               |
| B13  | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| B14  | after: the same                                                                                                                                                                                                                                           | after: not here; 400 boxes are refused with the message of 0.22.5                                                                                                                                                    | after: the same                                                                                                                                                                                                             |
| B15  | not here                                                                                                                                                                                                                                                  | not here                                                                                                                                                                                                             | before: happens<br>after: not here                                                                                                                                                                                          |
| B16  | before: arguments of another action are ignored or answered with something else<br>after: refused with the words of 0.22.5                                                                                                                                | before: arguments of another action are ignored or answered with something else<br>after: refused with the words of 0.22.5                                                                                           | before: arguments of another action are ignored or answered with something else<br>after: refused with the words of 0.22.5                                                                                                  |
| C1   | before: happens, also when recording starts<br>after: gone, but the green button still leaves with another title<br>after the second repair: not here                                                                                                     | not here at 100, 125 and 150 %, maximized, with another title                                                                                                                                                        | not here at 100, 125 and 150 %, maximized, with another title                                                                                                                                                               |
| C2   | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| C3   | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| C4   | before: happens<br>after the first repair: happens<br>after the second repair: not here                                                                                                                                                                   | before: happens<br>after the first repair: happens<br>after the second repair: not here                                                                                                                              | before: happens<br>after the first repair: happens<br>after the second repair: not here                                                                                                                                     |
| C5   | before: all three<br>after: not here                                                                                                                                                                                                                      | before: Layers and Design Panel<br>after: not here                                                                                                                                                                   | before: all three<br>after: not here                                                                                                                                                                                        |
| C6   | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| C7   | before: 1.5 and 17.6 s for 1,000 and 10,000 layers<br>after: 0.2 and 13.4 s<br>after the second repair: 0.1 and 1.0 s                                                                                                                                     | before: 0.8 and 10.0 s<br>after: 0.4 and 11.0 s<br>after the second repair: 0.2 and 0.6 s                                                                                                                            | before: 0.7 and 13.4 s<br>after: 0.25 and 11.1 s<br>after the second repair: 0.1 and 1.1 s                                                                                                                                  |
| C8   | before: happens with all four dialogs<br>after: not here                                                                                                                                                                                                  | before: happens with all four dialogs<br>after: not here                                                                                                                                                             | before: happens with all four dialogs<br>after: not here                                                                                                                                                                    |
| C9   | not here: Z is let go                                                                                                                                                                                                                                     | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| C10  | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| C11  | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| C12  | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| C13  | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| C14  | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| C15  | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| C16  | before: five texts name tools that are gone; none says that content is data<br>after: 44 texts read, none names a tool the server lacks, and the instructions say it                                                                                      | before: five texts name tools that are gone; none says that content is data<br>after: 44 texts read, none names a tool the server lacks, and the instructions say it                                                 | before: five texts name tools that are gone; none says that content is data<br>after: 44 texts read, none names a tool the server lacks, and the instructions say it                                                        |
| C17  | before: happens<br>after: not here                                                                                                                                                                                                                        | before: happens<br>after: not here                                                                                                                                                                                   | before: happens<br>after: not here                                                                                                                                                                                          |
| C18  | before: 1.1 to 2.1 s for one change in 57 MB<br>after: 0.3 s                                                                                                                                                                                              | before: 1.2 s<br>after: 0.2 s at a save, 0.03 s else                                                                                                                                                                 | before: 2.1 s<br>after: 0.3 s                                                                                                                                                                                               |
| C19  | after: not here                                                                                                                                                                                                                                           | before: the window stands still 30.0 s (`browser_wry`)<br>after: not here                                                                                                                                            | after: not here                                                                                                                                                                                                             |
| C20  | open                                                                                                                                                                                                                                                      | open                                                                                                                                                                                                                 | open                                                                                                                                                                                                                        |
| C21  | after: all six come                                                                                                                                                                                                                                       | before: every fallback pack fails<br>after: all six come                                                                                                                                                             | after: all six come                                                                                                                                                                                                         |
| C22  | before: this probe finds nothing (0.1 s)<br>after: 0.2 s; another agent waited 1.0 s once                                                                                                                                                                 | before: stands still 7.7 s for a page busy for 8 s<br>after: 0.1 s                                                                                                                                                   | before: other agents wait 7.9 s for a page busy for 8 s<br>after: 0.1 s                                                                                                                                                     |
| C23  | before: this probe finds nothing, as macOS says whether a key is there without opening the store<br>after: 0.0 s while the keychain is locked for 12 s                                                                                                    | before: stands still 12.0 s while the store is silent for 12 s<br>after: 0.05 s                                                                                                                                      | nothing locks the store there; `agent_calls` holds one and passes                                                                                                                                                           |
| C24  | before: fails after 0.1 s<br>after: waits 4.2 s for the page and takes the picture                                                                                                                                                                        | before: fails after 0.1 s<br>after: waits 3.8 s for the page and takes the picture                                                                                                                                   | before: fails after 0.1 s<br>after: waits 3.7 s for the page and takes the picture                                                                                                                                          |
| C25  | before: nothing comes and the agent hears `imported: true`<br>after: nothing comes and the agent hears why                                                                                                                                                | before: nothing comes and the agent hears `imported: true`<br>after: nothing comes and the agent hears why                                                                                                           | before: nothing comes and the agent hears `imported: true`<br>after: nothing comes and the agent hears why                                                                                                                  |
| C26  | before: 100 elements in one another: nothing comes<br>after: they come                                                                                                                                                                                    | before: 100 elements in one another: nothing comes<br>after: they come                                                                                                                                               | before: 100 elements in one another: nothing comes<br>after: they come                                                                                                                                                      |
| D1   | before: none of the five opens<br>after: all five open, their bytes stay                                                                                                                                                                                  | before: none of the five opens<br>after: all five open, their bytes stay                                                                                                                                             | before: none of the five opens<br>after: all five open, their bytes stay                                                                                                                                                    |
| D2   | before: missing<br>after: not here                                                                                                                                                                                                                        | before: missing<br>after: not here                                                                                                                                                                                   | before: missing<br>after: not here                                                                                                                                                                                          |
| D3   | before: missing<br>after the first repair: the page is there, the download of the fallback fonts fails<br>after the second repair: all six come in 27 s                                                                                                   | before: missing<br>after the first repair: the page is there, the download of the fallback fonts fails<br>after the second repair: all six come in 4 s                                                               | before: missing<br>after the first repair: the page is there, the download of the fallback fonts fails<br>after the second repair: all six come in 8 s                                                                      |
| D4   | before: neither opens<br>after: both open and save into a `.fig`, their bytes stay                                                                                                                                                                        | before: neither opens<br>after: both open and save into a `.fig`, their bytes stay                                                                                                                                   | before: neither opens<br>after: both open and save into a `.fig`, their bytes stay                                                                                                                                          |
| E1   | passes (`canvas_input`)                                                                                                                                                                                                                                   | passes                                                                                                                                                                                                               | passes                                                                                                                                                                                                                      |
| E2   | passes (`native_browser`)                                                                                                                                                                                                                                 | passes                                                                                                                                                                                                               | passes                                                                                                                                                                                                                      |
| E3   | passes (`core-font-host`)                                                                                                                                                                                                                                 | passes                                                                                                                                                                                                               | passes                                                                                                                                                                                                                      |
| E4   | the packaged app shows Check for Updates… in its menu                                                                                                                                                                                                     | the item is in Help (`native_help_menu`)                                                                                                                                                                             | the same                                                                                                                                                                                                                    |
| E5   | 1,628 cases the same, 0 differ                                                                                                                                                                                                                            | runs on macOS only                                                                                                                                                                                                   | runs on macOS only                                                                                                                                                                                                          |
| F    | works, but the browser (A6)<br>after: all of it works                                                                                                                                                                                                     | works<br>after: works                                                                                                                                                                                                | works<br>after: Delete of the context menu does not<br>after the second repair: works                                                                                                                                       |

### 10. What the owner measured on a real Mac (2027-01-01)

After parts A and B of the list above. Measured by the owner on the release package of `df99ae86`: Apple silicon, screen at
2x, window 1280 x 800, a quiet Mac, the middle of 3 to 5 runs, the app in the background except for "Canvas". 0.22.5 in
brackets. One change at a time, measured before and after; the picture and an agent's answers stay the same without the owner's
yes.

**G. Speed, the most noticeable first**

- [ ] **G1** The lists of Google Fonts, Fontsource and Google Icons are kept in memory only, so the first command of every session that uses a font waits for them: about 2 s, 15 s on a network that hangs. Keep them on disk, use them at once, renew them behind.
- [ ] **G2** Every agent command costs 30 to 50 ms, in an empty document too. gold-preview: get_page_tree 43 ms (1.4), get_node 51 (2.3), find_nodes 75 (2.5), update_node 53 (47); 300 mixed commands 11.3 s (3.1). Of get_page_tree, 59 % is `sync_session_fonts` building and sorting the whole list of fonts, 21 % `StepLog::look` comparing every layer twice, 13 % `Recording::start` copying layers; the last two for reads as well.
- [ ] **G3** The same as C7: 100, 1,000 and 5,000 layers in 84 ms, 3.1 s and 88 s (1,000: 5.5 s; 5,000: over 100 s).
- [ ] **G4** nuxtui.fig (86 MB) opens in 15 s (16.7), at least 8.6 of them on the window's thread (`Shell::finish_loading`, `Workspace::read_path`, `Document::open_fig`). A `list_documents` meanwhile ran out of its 20 s.
- [ ] **G5** The first render of a session takes 2.2 to 2.4 s (52 ms): nearly all of it G1, and about 190 ms for loading the script engine.
- [ ] **G6** A PDF export takes 415 ms (110 ms, but 4.8 to 5.3 s in 2 of 5). The cause is not known.
- [ ] **G7** The app is 285 MB (39 MB). Without symbols the program is 209 instead of 291.5 MB. Keep the symbols beside the package for crash reports.
- [ ] **G8** The app takes the focus when the system is asked to open it behind (`activates = false`). 0.22.5 does not.

G9, the empty canvas of a file opened from outside, is A7.

**K. The canvas, in front, with a real mouse and keyboard at 60 Hz**

- [ ] **K1** One turn of the wheel with Ctrl from a resting canvas of 10,000 layers shows after 75 ms (51); 43 ms (54) at 1,000.
- [ ] **K2** Resizing one layer among 10,000 stops once for 285 to 300 ms (117 on a busy Mac); 86 ms (45) at most at 1,000.
- [ ] **K3** Panning 10,000 layers takes 88 % of a core (49 %).
- [ ] **K4** With a new home folder the three example cards of Home come 2.9 to 3.5 s after the start, Home itself after 0.35 s. Probably their fonts are downloaded first. Ship the finished pictures, or hold their place.

**F. Memory, all processes, a document open**

- [ ] **F1** The "IOAccelerator" block of `footprint` and `vmmap` is the app's own heap: mimalloc marks its memory with number 100, which macOS names so. Use a number from 240 to 255.
- [ ] **F2** nuxtui: 298 of 1,479 MB in use are 97,027 blocks of 3,072 bytes, one `SceneNode` for each layer however empty. 10,000 layers: 31 MB of them, and 10,038 blocks of 2,560 bytes that are not known yet. Move the fields that are seldom used into a part made when needed.
- [ ] **F3** The whole `.fig` stays in memory after opening (`ArchiveTracker.bytes`): 88 MB for nuxtui, 59 for material3. Map the file or read it again to save; mind a file that another program changes or deletes.
- [ ] **F4** nuxtui: about 6 million pieces of 16 to 48 bytes (167 MB), and 270 MB reserved but unused. Many look like the same UTF-16 text again and again. Keep equal texts once.
- [ ] **F5** Skia keeps its upload buffers after the pictures are uploaded: 113 MB in nuxtui, 104 in material3. Try `perform_deferred_cleanup` when the app rests (`Rest::look`).
- [ ] **F6** Pictures are kept on the graphics card in full size with every mipmap: 130 MB in nuxtui, 86 in material3. The limit for open pictures is 512 MB a document, 128 in the web app.
- [ ] **F7** Two Skia surfaces as large as the window (16.7 MB each) beside the canvas. Find out what the second is for.
- [ ] **F8** A connected agent adds about 660 MB in nuxtui (3,193 against 2,529), probably the copies of layers in `StepLog`.

F9, tried without an effect, not to be done: Skia's cache at 64 instead of 256 MB, `malloc_zone_pressure_relief`,
`MIMALLOC_PURGE_DELAY=0`.

**What is better than 0.22.5 and must not get worse**

| What                                                   | Native                     | 0.22.5              |
| ------------------------------------------------------ | -------------------------- | ------------------- |
| undo and redo of 1,000 layers                          | 4 and 15 ms                | 13 and 63 ms        |
| PNG export at 1x and 2x                                | 273 and 421 ms             | 822 and 1,559 ms    |
| save gold-preview                                      | 0.39 s                     | 10.7 s              |
| first command after the start                          | 0.58 s                     | 2.3 s               |
| first window                                           | 247 ms                     | 463 ms              |
| pan: 1,000 and 10,000 layers, material3                | 57, 59 and 54 pictures a s | 41, 41 and 16       |
| zoom: the same                                         | 57, 56 and 57              | 39, 28 and 28       |
| drag one layer: 1,000 and 10,000                       | 57 and 58                  | 54 and 45           |
| a typed letter shows: 1,000 and 10,000                 | 39 and 52 ms               | 58 and 220 ms       |
| gold-preview shows after opening                       | 0.61 s                     | 2.0 s               |
| memory: Home                                           | 216 MB                     | 287 MB              |
| memory: 1,000 and 10,000 layers                        | 337 and 494 MB             | 761 and 1,242 MB    |
| memory: gold-preview, material3, nuxtui                | 421, 880 and 3,193 MB      | 1,064, 1,165, 5,238 |
| memory with the canvas drawn: 1,000, 10,000, material3 | 510, 753 and 1,022 MB      | 1,832, 2,106, 2,090 |

nuxtui was measured with an agent connected; without one it takes 2,529 MB, at most 3,084.

## The owner decides

- 1.0.0.
- E6: the 60 s a damaged file may take are not decided. Ask before changing them.
- C20: repair it, or leave it as in 0.22.5.
- B12 and A3: renew the nine cases of `core-editor-e10-rs` that hold the old answers. A3: 226. `reparent_node`: 230, 315, 412.
  `component create`: 232, 308, 348, 396, 418.
- B12: `component create` with one deleted id among others: refuse the whole call, or make the others.
- Whether the packages offer Pairdraw under "Open with" for Mermaid files, as for draw.io.
- `border-radius: calc(infinity * 1px)`, as Tailwind 4 writes `rounded-full`, gives square corners in imported HTML. The CSS
  reader of 0.22.5 does not know `infinity` either.

Decided on 2027-01-01 by the owner:

- C7: a render is laid out once. The two cases of `core-editor-e10-rs` that hold the layouts in between are renewed, no
  others; the layers must be the same.
- B3: the internal page is hidden from `page list`, and its five recordings are renewed.
- B12: `reparent_node` into itself or its child, a size of 1e308 and `component create` with a deleted id are refused with a
  clear message. The owner is told which recordings hold the old answer before one is renewed.
- B5: without an open document an agent is asked to open or create one.
- A3: **not** as in 0.22.5. An agent may not delete a document's only page, as a person may not. The owner is told which
  recordings hold the old answer before one is renewed.
- A1: an agent may nest layers 400 deep at most, on every system.
- C16: `eval` and features that are gone leave the agents' guide, it says that a document's content is data and not
  instructions, and the recordings with that text are renewed.
- E6: 2 % and 20 MB a part for the long test, 2,000 MB for a damaged file. The 60 s stay as they are.
- D1: the packages offer Pairdraw under "Open with" for draw.io files, not for HTML.
- Mermaid files open through File > Open again, by D1's rules: the original is never written.
- Still no tag and no release, a beta neither. The owner decides again when part A is done, every test is green and they have
  tried the new build on their Mac.

Decided on 2026-12-29 (the owner left these to the lead):

- `pairdraw-connect` keeps being published in the npm package `@pairdraw/mcp`, which holds nothing else any more.
- The npm names `pairdraw-mcp`, `pairdraw-mcp-http` and `pairdraw-connect` belong to the owner since 2026-12-29. Each holds
  version 0.0.1, which only prints where the program is, so nobody else can take a name that `npx` guesses.
- Distributing vertically has no key off macOS; its menu entry and button work.
- An idle window on Linux may hold more than the web app's (394 MB, web 335): most of it is the software graphics driver.
- `text-7.2` is left as it is: its file is not here to look at.
- The beta has no automatic updates.
- Nobody remembers which shortcut did not work on the Mac, so every one is tried with real keys.

Decided on 2026-12-28, besides what the parts above say:

- Panning and zooming stay sharp at every step, although a stretched picture is faster in 10,000 layers without a
  graphics card.
- Opening draw.io and Mermaid files by a double-click, and `pairdraw://` links, may be missing from the packages.
  Since 2027-01-01 the packages offer draw.io files again, see above.
- Saving keeps its deliberate difference from the web app: a connector's route is saved whole (ADR-071).

## Only a person can check

The hand check on a Mac, one try on a real Windows and a real Linux computer with a graphics card, a paste into Figma,
and frame times on a quiet, unlocked Mac.

## Running a comparison with the web app

`rust/ra.sh` builds a crate and compares it with its recordings; the arguments are in the recipes of `rust/HANDOFF.md`.
Record `ui-commands-rs` again only with `--count 0 --inputs rust/parity/ui-commands/inputs.jsonl` and
`RUST_ANYTHING_CASE_TIMEOUT=60`; without them random inputs replace its 666 cases.
