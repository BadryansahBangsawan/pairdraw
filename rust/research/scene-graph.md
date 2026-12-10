# SceneGraph port: evidence and design

## Question

How do we port `SceneGraph` (`packages/scene-graph/src/graph.ts`, a class) and the scene-graph code
that takes or is the graph, and prove the Rust behaves the same, when `rust-anything` bridges only
pure functions over data?

Sources: five research and spike lanes run on 2026-12-10 against the frozen reference
`003ed1ce49` (`packages/scene-graph/src` has no diff between it and `rust/rewrite`). Numbers below
come from scripts and greps those lanes ran; grep counts by name are marked as upper bounds.

## Verdict

1. **Verify the graph through a parity driver.** `rust/parity/scene-graph/driver.ts` exports one
   pure function, `runGraphScript(script)`: it builds a fresh `SceneGraph` with a counter id
   generator, runs a JSON list of ops, and returns each op's result or error, every event in
   delivery order and every node in map order with all its fields. Its Rust port
   (`rust/sg-driver-rs`) runs the same script on the Rust library `rust/shared/scene-graph`. The
   spike passed: `diff` 674/674, `Gate passed.`, `comparison: exact` (commit `8e7dacb302`).
2. **The tangle is in the types only.** The runtime import graph of `packages/scene-graph/src`
   (230 files, 521 edges) has no cycle; `graph.ts` is at its top (28 runtime imports, a 120-file
   closure, imported at runtime only by `index.ts`). Adding type-only imports makes one
   101-file strongly connected component. So the graph can be ported in dependency order, in
   slices (below), not as one 20k-line piece.
3. **About 15,000 TS lines remain** in the tangled piece (17,294 in all of `src`) after the 209
   exports already gated in 35 crates. `analyze`'s 20,204 counts code lines (25,905 raw, 185 files).
4. **The Rust graph owns all its state** and changes only through commands; events become a
   journal the caller drains (ADR-027, proposed).
5. **Nodes are typed**, with explicit field presence, and driver scripts are typed to match
   (ADR-028, proposed).
6. **Code several units need lives in plain crates under `rust/shared/`**, checked by
   `rust/tools/check-shared.sh`, because gate's static checks do not read them (ADR-026).

## The spike (`rust/sg-driver-rs`)

History: the spike's files were deleted on 2026-12-10 once S1 passed; S1's driver is
`rust/parity/scene-graph/core.ts` with `rust/shared/sg-script` and `sg-core-rs`.

- Ops: `addPage`, `createNode` (FRAME, RECTANGLE, GROUP, ELLIPSE, LINE), `updateNode`,
  `reparentNode`, `insertChildAt`, `deleteNode`, `getChildren`, `getAbsolutePosition`,
  `getAbsoluteBounds`, `isDescendant`. Paths outside them return an explicit `Unported` error that
  no recorded case reaches.
- Inputs: 43 hand-written scripts, 160 random op sequences, 60 reparent-heavy scripts with rotated
  and flipped containers (`rust/parity/scene-graph/gen_inputs.py`, fixed seed), plus record's own
  generated and perturbed inputs. Error paths recorded: unknown parent, `CanvasLayoutError` on a
  page, deleting a page, moves into a descendant, the root or a missing parent.
- Library: 1,634 lines (`js`, `node`, `matrix`, `graph`); driver `port.rs` 249 lines.
- Bridging: `bridge . rust/parity/scene-graph/driver.ts` is refused (`rust/` belongs to no unit).
  Bridging the folder as its own root works:
  `sh rust/ra.sh bridge rust/parity/scene-graph driver.ts --kind napi --end-state scaffold --name sg-driver-rs --out rust/sg-driver-rs`.
  `bridge` writes `root` as an absolute path; it was changed to `../parity/scene-graph` and
  `diff` and gate still pass.
- The recording is 19 MB for 674 cases (full-node `before` events). Larger slices will pass
  50 MB and use `cases.jsonl.gz` (ADR-023).

### What gate reads of a shared crate

The spike planted faults in `rust/shared/scene-graph` (a recorded output as a constant, an
`unimplemented!`, an `.unwrap()` on a path every `updateNode` case reaches, a clippy warning);
gate still passed.

| Gate check | Reads the shared crate? |
|---|---|
| fmt, clippy, cargo test, unsafe | no: the bridged crate only |
| ported, literals, panics | no: `port.rs` only |
| size | no: it counts `port.rs` against the whole TS import closure (224 vs 108,197 lines) |
| runtime | yes, "read like the port"; a path dependency with a `build.rs` is refused |
| behavior, held-out | yes, by running it |
| error cases | vacuous: the driver turns every throw into a result, so "fails on purpose nowhere" |

`rust/tools/check-shared.sh` covers the first three rows for every crate in `rust/shared/`
(fmt, clippy with warnings as errors, a lib clippy pass denying `unwrap`, `expect`, `panic`,
`todo`, `unimplemented`, and the crate's tests); a planted `unwrap()` fails it. Literals and size
of shared crates stay a review item. Error paths are covered by recorded error results in the
driver output, which `diff` compares.

## The interface today (`graph.ts`)

- 97 methods and getters plus 16 public mutable fields. About 60 methods are one-line forwards
  into `Variables.*`, `Instances.*` and `HitTest.*`. By name (upper bounds): `getNode` in 544
  files, `updateNode` 178, `getChildren` 130.
- Exported functions taking a `SceneGraph` or `SceneNode`:

  | Package | Total | Take `SceneGraph` (change it / read only) | Callback parameters |
  |---|---|---|---|
  | scene-graph | 373 | 252 (80 / 172) | 20 |
  | fig | 65 | 29 (13 / 16) | 2 |
  | pen | 30 | 12 (5 / 7) | 2 |
  | dom-css | 45 | 32 (14 / 18) | 1 |
  | design-jsx | 72 | 51 (20 / 31) | 3 |

- Callbacks and reentrancy: none of the 5 `observeNodeChanges` users or 9 `onNodeEvents` users
  changes the graph while being notified; the one deferred change (component sync) already runs in
  a microtask (`core/src/.../component-sync.ts:122-133`). Listeners read the `isApplying*` scope
  flags during delivery. Not audited: listeners of the editor events the core re-sends.
- Scopes are depth counters (`graph.ts:84-91`, `:582-589`) and nest in real code (derived layout
  around a layout write, `routing.ts:255`). Inside `withLayoutMutations`, `node:updated` events are
  held and published once when the outermost call ends (`graph.ts:672-694`, `:803`).

## Hidden state the Rust graph must own

- Ids: the graph uses `importedIdGenerator ?? idGenerator` and retries until free
  (`graph.ts:468-479`), so the number of generator calls depends on graph contents. The module
  `generateId` (`ids.ts:14-34`) has a random session from `crypto` and a counter that cannot be
  reset; `new SceneGraph()` without a generator appears at 18 source sites. pen
  (`variables.ts:253-303`, `instances.ts:90`), `fig/src/document/materialize.ts:324` and the
  prototype reaction code call `generateId()` directly.
- Other entropy and time: `randomHex` in `comments/threads.ts:13`, `components/properties.ts:254`,
  `design-memory/model.ts:131`, `shaders/model.ts:66,87`; `crypto.randomUUID()` in
  `transfer/plan.ts:39`; `new Date().toISOString()` in `comments/threads.ts:18`.
- Caches and indexes: `absPosCache` (cleared only on layout keys, `graph.ts:764-766`, and by 10
  caller files), `instanceIndex`, `connectorIds`, `pendingSourceMarks`, scope depths, layout-write
  buffer, `positionPreviewVersion`. A deleted node's position still comes back from the stale
  cache; the spike reproduces that.
- Module-level tables keyed by object identity: `WeakMap`s keyed by the graph in
  `instances/copies.ts:129,160`, `instances/index.ts:232`, `statuses/workflow.ts:104`,
  `guides.ts:12`; keyed by node in `variables/paints.ts:28` (`appliedColors`); by object in
  `copy.ts:114`; module counters in `group-bounds.ts:144` and `design-memory/model.ts:46`. Core has
  16 more files with `WeakMap<SceneGraph, …>`.
- Identity that tests observe: shared frozen empty values (`empty-values.ts:15-16`),
  `SharedOverrideMap` throwing on write (`instances/overrides.ts:83-88`), design memory comparing by
  reference (`design-memory/document.ts:58`).

## The data model

- `SceneNode` has 176 fields, all required: 40 `| null`, 1 `| undefined`, 28 arrays, 6 keyed
  records. `types.ts` has 78 interfaces, 72 aliases and 141 optional fields in nested types. Node
  data also holds `Uint8Array` (`textPicture`, `commandsBlob`) and `Map`s (`instanceOverrides`).
- Three field states are observable: a value, a key present with `undefined`, an absent key.
  `updateNode` strips `undefined` (`graph.ts:726`); `createNode` spreads overrides over the defaults
  and keeps it (`node-defaults.ts:277`); `restoreNodeProperties` assigns `undefined` and then deletes
  the absent keys (`graph.ts:761`, `:784`, `:791`); the default `booleanOperation` is a present
  `undefined` (`node-defaults.ts:275`).
- Records with integer-like keys follow JS order (integers first), so a plain insertion-ordered
  map is not enough. Node map order matters (`IndexMap` with `shift_remove`; a replaced id keeps
  its slot). Node field order reached no output the lane found (the library hash sorts keys).
- `applyNodeChanges` writes `null` into four text caches without putting them in the
  `node:updated` payload (`graph.ts:769`) and records `editedFields` in change order before
  normalising (`graph.ts:771`).
- NaN and ±Infinity can be stored through `createNode` and non-geometry `updateNode` fields;
  -0 occurs (an insert index of -0 in the spike).
- None of the 98 gated `port.rs` files defines `SceneNode`, `Fill`, `Effect`, `Variable` or
  `Color`; 88 work on `serde_json::Value` and about ten declare their own JS-value enum. All
  `wire.rs` files are identical and already carry `$undefined`, `$num`, `$bytes`, `$map`,
  `$bigint` markers.

## Slices

Measured on runtime imports, per file (S1 and S5 are upper bounds: no function-level call graph).

| # | Slice | Remaining TS lines | Needs first | Driver ops it adds |
|---|---|---|---|---|
| S1 | Graph core: `graph.ts` and the files its non-namespace imports reach (instance index, scopes, events, ids) | 4,862 | — | tree, create/update/restore/preview, reparent/insert/delete, source marks, scopes as nested op lists, events and the change observer |
| S2 | Hit test and spatial reads: `hit-test*`, `snap`, `group-bounds`, `guides`, then `comments/` | 1,067 | S1 | read-only queries |
| S3 | Variables and bound paints, `token-sources/` | 2,564 | S1 | the 34 variable members and 64 helper exports; S1 scripts rerun with variables |
| S4 | Instances, components, slots | 2,560 | S1, S3 | instance create/sync/swap/detach, overrides |
| S5 | Feature modules on the core: color, behaviours, resize, connectors, figjam, scaling, layout, variations, css, polygon, statuses, design memory, shared styles, icons | 2,873 | S1 | their graph-taking exports as `fn` ops |
| S6 | Variations and scaling parts that use instances | 345 | S4 | |
| S7 | Checkpoint, transfer, undo, mutation impact | 1,233 | S3, S4 | |

- S1 gates alone only with scripts that create no variables: three core paths call bound-paint
  hooks (`graph.ts:790`, `:887`, `:915`) that return early without variable collections
  (`variables/paints.ts:370`, `:314-327`; read from the code, not run). S3 reruns the S1 scripts
  with variables present. `findInstanceAncestor` (`instances/index.ts:424`) moves with S3.
- Test call volume puts instances and variables early: tests call `createNode` 764 times,
  `updateNode` 317, `createInstance` 135, `syncInstances` 97, `createVariable` 95.
- SceneGraph-taking exports of the other packages that each slice unblocks (by file, upper bound):

  | Package | Total | After S1 | After S3 | After S4 |
  |---|---|---|---|---|
  | fig | 29 | 6 | 0 | 23 |
  | pen | 12 | 6 | 1 | 5 |
  | dom-css | 32 | 6 | 1 | 25 |
  | design-jsx | 51 | 16 | 0 | 35 |

## Where driver scripts come from

1. Hand-written scripts per op, with every error path.
2. Generated op sequences from a fixed-seed generator in the repo, plus `record`'s own generated and
   perturbed inputs.
3. **Traces of the scene-graph test suite only.** A Bun preload logs each graph's top-level calls,
   and a replayer reruns them on a fresh graph with the recorded ids, comparing every call result
   and a final snapshot hash (`rust/parity/scene-graph/trace/`; usage below). Measured:

   | Traced run | Graphs | Top-level calls | Replayable | Final state identical on replay |
   |---|---|---|---|---|
   | scene-graph tests (1,806 pass) | 822 | 46.9k | 693 (84.3%; 129 need a function argument) | 589 of 693 (85.0%); 99.8% of call results |
   | core/editor tests | 1,494 | 114.6k | 12.1% | 38.5% |
   | core/tools tests | 797 | 59.3k | 9.5% | 10.6% |
   | core/io tests | 1,697 | 3.38M | not replayed (1.5 GB trace) | — |
   | `.pen` fixture imports | 5 | 95 to 3.5k | 100% | 0% |
   | `.fig` fixture imports | 5 | 17 to 71k | 0% (observers) | — |

   Core traces fail because 86-99.6% of core's graph calls happen inside helpers (`coordinate.ts`,
   `group-bounds.ts`, `component-sync.ts`): a trace records how a helper works, not which helper
   was called. Imports fail because readers write node fields in place
   (`packages/pen/src/nodes.ts:317`, `:372-373`), which no method call shows. So traces seed the
   scene-graph slices only: the 589 graphs that replay identically, about 40k calls.
4. **Fixtures enter as state, not as a replayed import.** A `loadSnapshot` op seeds the graph from
   the TS-imported node table of each `rust/parity/fixtures` file; generated scripts then run on
   top. The importers themselves are verified as `fn` ops when their packages' SceneGraph exports
   are ported.

Trace usage (from the worktree root; `TRACE_SCOPES=1` records scope methods as nested op lists,
`TRACE_RESULT_MODE=hash` keeps traces small):

    TRACE_ROOT="$PWD" TRACE_OUT=<dir> TRACE_SCOPES=1 bun test --preload ./tests/helpers/mcp/discovery-isolation.ts \
      --preload ./tests/helpers/fonts/offline.ts --preload ./rust/parity/scene-graph/trace/trace-preload.ts packages/scene-graph/tests
    bun rust/parity/scene-graph/trace/analyze.ts <dir>
    TRACE_NOPATCH=1 TRACE_ROOT="$PWD" bun rust/parity/scene-graph/trace/replay.ts <dir>

## What the driver cannot see, and how each is handled

| Gap | Handling |
|---|---|
| ~140 direct node field writes outside graph methods (`node.x =`, `Object.assign(node, …)`; core 57, pen 23, dom-css 22, fig 17, scene-graph 15; rough grep) | The driver compares final state, not only events. A helper that writes directly becomes an `fn` op of its slice. In Rust the borrow rules force every write through a command. |
| Whole-table replacement in core (`graph.nodes =`, `graph.variables =`, `graph.instanceIndex =`, 9 files) | A `replaceTables` command; covered when the loaders that use it are ported (milestone 2). |
| Callback arguments (`closest` predicate, `updateVariable` mutator, 20 scene-graph exports) | A fixed set of named callbacks the script picks by name. |
| Object identity (shared empty values, `SharedOverrideMap`, copy lineage, `appliedColors` by node) | Identity tables become `Graph` fields keyed by id and appear in the snapshot. Tests that assert identity itself (18) are left out of traces: Rust cannot and need not reproduce that. |
| `waitOutsideEdit` is async | begin/end markers in the script. |
| Error text that is V8's own | copied by hand; recorded as results, so `diff` compares it. |
