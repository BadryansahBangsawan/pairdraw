# Flow files

One YAML file per interaction flow under `rust/parity/flows/<area>/<name>.yaml` (`research/ui-parity.md` §4, ADR-061). The same file drives the TS app through the Playwright interpreter in `ts/` (reference recordings under `recordings/<area>/<name>/`) and the native Rust app through its in-process interpreter. The Zod 4 schema is `ts/schema.ts`; unknown fields are rejected so a typo in a flow cannot pass silently.

## Top level

| Field | Type | Default | Meaning |
|---|---|---|---|
| `id` | string, `<area>/<name>` | required | Flow id; also the recording folder (`recordings/<id>/`) |
| `description` | string | — | One line for humans |
| `fixture` | `empty` or a file under `rust/parity/fixtures` | `empty` | Start from a fresh document or open this fixture before the steps |
| `id_session` | integer 0..2^31-1 | `7` | Fixed id session (`packages/scene-graph/src/ids.ts:10-35`) so both sides mint the same ids |
| `chrome` | boolean | `false` | `false` boots `/?test&no-chrome&no-rulers` (canvas only); `true` keeps the app chrome for `menu` steps |
| `viewport` | object | see below | Window size, device scale and starting view |
| `steps` | list | required | The steps below, in order |

`viewport` fields:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `width`, `height` | positive integers | `1280`, `800` | Window size in CSS px (Playwright viewport) |
| `scale` | positive number | `2` | Device scale factor (`research/ui-parity.md` trap 4) |
| `pan` | `[x, y]` | `[0, 0]` | Starting viewport pan (`store.state.panX`, `panY`) |
| `zoom` | positive number | `1` | Starting viewport zoom |

## Steps

Each list item is an object with exactly one step key:

| Step | Shape | Meaning |
|---|---|---|
| `key` | `key: secondary-shift-z` | Press and release one key, spelled as GPUI Kit spells it (see Keys) |
| `pointer` | `pointer: { click: [x, y] }`, `{ doubleClick: [x, y] }`, `{ drag: [[x1, y1], [x2, y2]] }`, `{ move: [x, y] }`, `{ wheel: { at: [x, y], dy: -100 } }` | Mouse action in **scene coordinates**, mapped through the current viewport (`panX + x * zoom`) |
| `command` | `command: align-left` | Run an `EditorCommandId` directly, as the menu does |
| `menu` | `menu: [Edit, Duplicate]` | Click the app menu by label path, as `openAppMenu` does (needs `chrome: true`) |
| `field` | `field: { region: Design, label: W, value: 120 }` | Set a panel field found by role/label in the named region |
| `click` | `click: { role: button, label: "Add fill" }` | Click a control by ARIA role and accessible label (optional `nth`, 0-based). A control without an accessible name is found by its whole visible text: `text` in place of `label` |
| `scrub` | `scrub: { role: spinbutton, label: "Width", dx: 50 }` | Press the middle of a control, move `dx` px sideways in one move, release |
| `type` | `type: "Hello"` | Type text into whatever has keyboard focus |
| `save` | `save: { as: out.pen }` | Save the document under `files/<as>` |
| `reopen` | `reopen: out.pen` | Open a file written earlier by `save`/`export` |
| `export` | `export: { format: png, scale: 2 }` | Export the selection or page; optional `as` names the file |
| `wait` | `wait: autosave`, `wait: render`, `wait: settle` or `wait: 250` | Wait for autosave (3 s), a rendered frame, the app's navigation settlement (`waitForSettlement`, else two frames), or milliseconds |
| `expect` | `expect: doc` or `expect: [doc, canvas, file]` | Write a checkpoint of each named kind |
| `web`, `native` | `web: [steps]`, `native: [steps]` | Steps only the web app or only the native app plays, for a place the owner had the native app changed (ADR-066). They do not nest, and the checkpoints stay outside them, so that both sides still write the same ones |

Pointer options:

- `mods` (on `click`, `doubleClick`, `drag`, `wheel`): keys held during the action, from `shift`, `alt`, `ctrl`, `secondary`, `space`. `space` held during a `drag` is the space-drag pan. Ctrl+wheel (`mods: [ctrl]`) is pinch zoom.
- `button` (on `click`): `left` (default), `middle`, `right`.
- `steps` (on `drag`): intermediate mouse moves, default 10.

`mods` spelling is the same GPUI Kit vocabulary as keys: `secondary` is ⌘ on macOS and Ctrl elsewhere.

## Keys (GPUI Kit spelling)

Modifiers come first, joined with `-`: `secondary` (⌘ on macOS, Ctrl on Windows/Linux), `ctrl`, `shift`, `alt`. The key is the last segment:

- letters and digits as they are: `a`, `z`, `0`, `1`
- named keys: `space`, `escape`, `enter`, `tab`, `backspace`, `delete`, `up`, `down`, `left`, `right`, `home`, `end`, `pageup`, `pagedown`
- punctuation names, matched by physical key: `equal`, `minus`, `plus` (shift+equal), `comma`, `period`, `slash`, `backslash`, `bracketleft`, `bracketright`, `semicolon`, `quote`, `grave`

Examples: `f` (Frame tool), `secondary-z` (undo), `secondary-shift-z` (redo), `shift-1` (zoom to fit), `shift-2` (zoom to selection), `secondary-equal` (zoom in, ⌘= / ⌘+), `secondary-minus` (zoom out).

## Checkpoints

`expect` writes to `recordings/<id>/`. The ordinal `N` counts checkpoints of that kind in the flow, from 1.

| Kind | File | Content |
|---|---|---|
| `doc` | `doc-N.json` | Canonical document dump (`ts/dump.ts`, below) |
| `canvas` | `canvas-N.png` | The renderer's CPU raster of the visible canvas at the flow's device scale: `renderRegionToImage` over the scene bounds from the canvas element's size, pan and zoom and the page colour, with chrome, rulers and overlays off |
| `file` | `files/` | Files written by `save`/`export` (which write `files/<name>` as they run); the comparer checks the same names exist and compares content: `.png` under ADR-040, `.pen` as JSON, other files byte for byte |

## Canonical document dump

`ts/dump.ts` exports `canonicalDump(raw)`; both sides feed it the same raw pieces and get the same bytes:

```ts
interface RawDocument {
  page: { id: string; name: string; type?: string }
  tree: TreeEntry[]        // `pairdraw tree --json`: { id, name, type, x, y, width, height, children? }
  nodes: NodeDetail[]      // `pairdraw node --json --id <id>` for every tree id (plus the page when available)
  selection?: string[]     // selected node ids (live app only)
}
```

Normalisation, applied recursively to every value:

1. **Ids remapped in creation order.** Every id in `page`, `tree`, `nodes` and `selection` is replaced by `n1`, `n2`, ... in creation order: the page first, then every `session:local` id sorted by its local creation counter (ties by session, then id), then ids without a counter (`.pen` names) in tree document order, then any remaining node and selection ids in string order. Tree pre-order is not creation order: a node can be created before its parent or moved under a later node. The session part of a `session:local` id is not part of the creation order, because a loader mints a random session per process. References under an `id`, `parentId` or `nodeId` key are rewritten with the same map. The page id is part of the map; a node's `parent.id` whose `parent.type` is `PAGE` or `CANVAS` maps to the canonical page id (`n1`), because a CLI loading a `.pen` file in a fresh process mints a new page session, so `pages --json` and `node --json` name the page differently while meaning the same page.
2. **Floats rounded to 1e-4.** Finite numbers become `Math.round(v * 1e4) / 1e4`; `-0` becomes `0`.
3. **Keys sorted.** Object keys are sorted by UTF-16 code unit at every level. `undefined` values are omitted.
4. **Timestamps removed.** Keys named `createdAt`, `created_at`, `updatedAt`, `updated_at`, `modifiedAt`, `modified_at`, `exportedAt`, `exported_at`, `savedAt`, `saved_at`, `lastModified`, `lastModifiedAt`, `timestamp` are dropped at every level.

The canonical object is `{ page: { id, name }, tree, nodes, selection }` with `nodes` sorted by canonical id and `selection` sorted by canonical id. `canonicalDump` returns `JSON.stringify(value, null, 2) + '\n'`.

`pairdraw tree --json` and `node --json` (TS at `003ed1ce49` and the Rust CLI in `rust/app`) must give byte-identical canonical dumps on the same file; `ts/check-dump.ts` proves it on fixtures (`env -u CI bun rust/parity/flows/ts/check-dump.ts`).

## Running the recordings

`sh rust/parity/flows/record.sh [flow-id ...] [--out DIR] [--port PORT] [--mcp-port PORT] [--reuse]`
records the named flows (all when none) through the Playwright interpreter. It picks the first free app
port from 1420 and an unused MCP port, starts `bun run dev --config rust/parity/flows/ts/vite.config.ts`
(Playwright's web server) and writes into `recordings/<area>/<name>/`.

`ts/vite.config.ts` is the app's Vite config with the watcher ignoring `rust/**`: the recordings run in
the shared worktree while other lanes write Rust files, and the app config watches the whole repository,
so a lane's Rust write would reload the open page mid-flow.

A fresh Vite dev server transforms the app's modules on demand, which takes minutes on a loaded machine
and can exceed the 60 s editor boot wait. For repeated recordings, keep one server running, load the app
once until it is ready (warm its module cache), then record against it:

```sh
PAIRDRAW_DEV_ORIGIN=http://localhost:1420 PAIRDRAW_DEV_MCP_PORT=7630 PORTLESS_URL='' PAIRDRAW_DEV_AGENTS=0 \
  node_modules/.bin/vite --config rust/parity/flows/ts/vite.config.ts --port 1420 --strictPort &
# open http://localhost:1420/?test&no-chrome&no-rulers once and wait for [data-test-id="canvas-element"][data-ready="1"]
sh rust/parity/flows/record.sh --port 1420 --reuse
```

`--reuse` (or `PAIRDRAW_FLOWS_REUSE_SERVER=1`) makes Playwright use the running server instead of starting
one. Recordings are deterministic: two runs on the same tree give byte-identical `doc-N.json` and
`canvas-N.png` files.

## Rust interpreter

`sh rust/parity/flows/run-rust.sh [flow-id ...] [--out DIR] [--recordings DIR] [--flows DIR]` builds
`rust/parity/flows/rs` through the build slot and runs the flows in process on `i-slint-backend-testing`
against `rust/desktop`'s headless window (`open_headless`), writing to
`rust/target/lanes/u0r-scratch/flows-out/<id>/` by default. It prints one line per flow: `pass`, or
`fail: <first differing checkpoint> at step N (...): <detail>`. Exit status is 1 when any flow fails.

- Flow YAML is deserialized by `serde-saphyr` 3.1.0 (YAML 1.2) into typed structs with
  `deny_unknown_fields`; `Flow::validate` applies the TS schema's value rules. `ts/parse-flow.ts`
  prints the TS parser's output for the steps-equality test.
- Keys are GPUI Kit spellings translated to Slint key events (modifiers pressed first and released
  last; `secondary` is Meta on macOS and Control elsewhere); pointer steps map scene coordinates
  through `App.viewport.canvas_to_screen`, rounded to whole logical pixels as the TS interpreter does.
  `wheel` steps go through `pairdraw_desktop::scroll_headless` with Slint's negated delta sign.
- `doc-N.json` comes from `core_editor::e11::rpc` `tree`/`node` on the open graph plus
  `editor.state.selected_ids`, through the same canonical dump as `ts/dump.ts` (byte-identical on the
  5 fixtures, checked with `pairdraw-flows-rs --dump <fixture>`).
- `canvas-N.png` comes from `CanvasRender::raster_viewport_png` at the flow's device scale (the
  viewport's pan and zoom scaled by `viewport.scale`).
- `click` and `field` find elements by Slint accessible label (and role for `click`, region descendants
  for `field`); `type` dispatches key events per character; `wait` advances the mock clock
  (`render`/`settle` 16 ms, `autosave` 3500 ms, a number that many ms). `save` writes `.pen`/`.fig`
  through `core_editor::e9::write_document_bytes`; `reopen` opens the saved file in a fresh headless
  session. `command`, `menu` and `export` run the app's own commands.
- Before a key step the focus goes home (`shell::keys::focus_home`), as it does in the app when the focused
  control disappears.
- A `click`, `scrub` or `field` target that the Design panel has scrolled out of view is scrolled to its middle
  first, as Playwright does; `nth` counts over the whole panel.
- The interpreter runs its flows on one thread: the headless window belongs to the thread that made it.
