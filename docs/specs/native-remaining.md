# The native app: what is left before 1.0.0

Written on 2026-12-27, when all work on the native app moved from the owner's Mac to the cloud session. That session is
the lead now: it plans, builds, tests, reviews its own diffs, writes the docs and pushes. `rust/HANDOFF.md` says how the
code works, `rust/DECISIONS.md` why, `rust/RULES.md` what a port must hold, and `native-linux-windows.md` what was
measured. This page is the list of open work. Tick a box only with its proof, and keep the page true.

There is no deadline. The owner wants everything finished and stable first.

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

- [ ] `native/updater` merged. `rust/shared/app-update` passed its tests on the Mac and accepted the published 0.22.5
      package. `rust/desktop/tests/update.rs` has never run: treat the card, the controller and the menu entry as
      untested code.
- [ ] Desktop tests, flows and clippy pass on the three systems, and a workflow runs the tests of `app-update` too.
- [ ] Pictures of the card, light and dark: offered, downloading, installing, ready, failed.
- [ ] Check for Updates… stands below About in the macOS application menu and works from there. AppKit has to show it: a
      unit test only proves that the entry is added once.
- [ ] Installing on Windows and Linux. There the card only opens the page of the release today; the web-based app
      installs by itself.

### 2. A Mac app the owner can open

- [ ] A job builds "Pairdraw Native.app" for Apple silicon, optimized as shipped, and uploads it so that the executable
      bit and the signature survive. Build it with `PAIRDRAW_DATA_ID=engineer.badry.pairdraw.native`: without it the app
      opens the settings, drafts and keys of the installed Pairdraw. `bundle.sh` refuses such a build; keep that check.
- [ ] The memory of that build is found and brought down. If the only way costs speed in the finished app, measure the
      cost and ask.
- [ ] The owner has the list of `native-hand-check.md`, and every finding is repaired.

### 3. Large files and 10,000 layers

- [ ] `nuxtui.fig` opens under 8,000 MB; `material3.fig` exports to PDF within the 20 s of the MCP server.
- [ ] Opening, peak memory, pan and zoom are no slower and no bigger than in the web-based app 0.22.5 on the same runner.
- [ ] The comparisons with the web app stay exact, above all `core-editor-e9-rs` and `fig-patch-rs`.

Known from reading: every record is decoded whole at the start and copied up to four times (`Reader::open`, `whole`,
`Interpreter::new`, `SourceIndex::create`), and the blobs are JSON numbers of about 72 bytes per byte. The web app keeps
headers and decodes on demand (`packages/fig/src/document/read.ts`); `rust/site-viewer/src/fig.rs` does it already.

### 4. Moving from 0.22.5 to 1.0.0

An installed 0.22.5 reads `releases/latest/download/latest.json` and replaces itself. So 1.0.0 reaches people without
their choosing a new app, and nothing of theirs may be lost.

- [ ] **The owner's decision, not made yet.** ADR-015 starts the native app with empty settings and drafts; it was
      written for a move by hand. Offered: (1) take over settings, recent files, drafts and recovery copies,
      recommended; (2) settings and recent files only; (3) start empty. Ask before building, then amend ADR-015.
- [ ] On macOS both are readable. Settings: `localstorage.sqlite3` below `~/Library/WebKit/engineer.badry.pairdraw`, table
      `ItemTable`, UTF-16 values under the same keys as `rust/desktop/src/storage.rs`. Drafts: `IndexedDB.sqlite3` beside
      it; the `.fig` and the preview are whole files (`*.blob`, named in `BlobFiles`), name and time are in the
      serialized `meta` record. WebKitGTK may be the same. WebView2 stores both in its own format.
- [ ] The old data is only read, never changed or deleted. A failed takeover does not stop the app and can run again.
- [ ] The released app is "Pairdraw" with the identifier `engineer.badry.pairdraw` on every system. On macOS its program
      must be named `Pairdraw`, as in 0.22.5: the old updater starts the program again by its path (from reading its
      source; prove it).
- [ ] Tested on a clean machine per system: install the real 0.22.5, give it settings, files and an unsaved draft, update
      through a feed of the test's own, then check that one app is left, that it opens, and that everything is there.
      Also with an interrupted download and a full disk.

### 5. The release path

- [ ] `build.yml` and `tools/release` build the native app instead of the web-based one: macOS on both chips, Windows and
      Linux with the kinds of package 0.22.5 has, and the same `latest.json`.
- [ ] A release build gets `PAIRDRAW_UPDATE_ENDPOINT` and `PAIRDRAW_UPDATE_PUBLIC_KEY`. The key is the repository variable
      `UPDATER_PUBLIC_KEY`, not `desktop/updater.key.pub`: that file is an upstream key that nothing uses.
- [ ] The trusted comment of each signature names the version, as `version:1.0.0`. The native updater refuses a package
      without it. The macOS package holds one `.app` and no `._` files.
- [ ] A pre-release never becomes `releases/latest`; the tool passes `--latest=false` today.
- [ ] Version numbers are one: 0.22.5 stands in about 25 places, the native app says 0.1.0. The owner chose
      **1.0.0-beta.1**, downloaded by hand, then **1.0.0**. `bundle.sh` takes only digits and dots so far.
- [ ] Recommended for the beta: keep its own name and data, so that it can stand beside 0.22.5. Then settle what happens
      to that data when 1.0.0 replaces it.
- [ ] The npm package `@pairdraw/mcp` 0.22.5 offers 177 tools under old names, the native app 40.

### 6. Known gaps

Some may be closed on `native/linux-windows` already; check before you start.

- [ ] The key for distributing off macOS: Ctrl+Alt+V is taken twice.
- [ ] A library component dragged to the canvas.
- [ ] Shift while dragging a padding or a gap.
- [ ] A message when a page fails to load in the built-in browser.
- [ ] CLI: `tokens --import` and `--project`, "Unported" answers of `/rpc`, and help that still lists `eval`, `agent` and
      `models`.
- [ ] The export card calls every top layer a frame.
- [ ] `SKILL.md` and `scene-graph.md` against the code.
- [ ] Caches without a limit.
- [ ] A connector whose box and bends stay the same is not saved.
- [ ] `text-7.2`, `surro.drawio`, big `.pen` files slower than in the web app, a false `syncedAt` in the MCP host, the
      script tables in `prepare.rs`, and the handles of text on a path, which use the box of the layer.
- [ ] The gates of the sister crates of everything changed since 2026-12-24.
- [ ] The branch `docs/cloud-sisa` compared with what landed, before it is dropped.
- [ ] The web-based app's other open branches are not part of this; leave them.

### 7. Stable

- [ ] The app is killed while it saves, again and again: no file is lost or half written.
- [ ] Damaged, cut and hostile files give an answer, never a crash.
- [ ] Two hours of editing by script: memory and handles do not grow without end.
- [ ] The whole suite five times in a row on each system without one failure. Tests that sleep for a double-click get a
      clock of their own (`app.input.at`, as in `tests/last.rs`).
- [ ] The numbers of `native-linux-windows.md` measured again at the end, also on macOS.

### 8. Release

- [ ] Everything above is ticked or parked by the owner, with the reason here.
- [ ] The owner says yes to 1.0.0-beta.1, later to 1.0.0; the merge into `main` goes with it.

## The owner decides

- What moves over from 0.22.5 (part 4).
- The known differences: 8 of `design-jsx-graph-rs`, 2 of `core-design-tokens-css-rs`, and the Mac's `rand_5` and
  `rand_10`. Accepting them was recommended; it is not granted.
- Which shortcut did not work when they tried the app. They reported one without naming it.
- Whether saving may keep its deliberate difference from the web app (`rust/DECISIONS.md`).

## Only a person can check

The hand check on a Mac, one try on a real Windows and a real Linux computer with a graphics card, a paste into Figma,
and frame times on a quiet, unlocked Mac.

## Running a comparison with the web app

`rust/ra.sh` builds a crate and compares it with its recordings; the arguments are in the recipes of `rust/HANDOFF.md`.
Record `ui-commands-rs` again only with `--count 0 --inputs rust/parity/ui-commands/inputs.jsonl` and
`RUST_ANYTHING_CASE_TIMEOUT=60`; without them random inputs replace its 666 cases.
