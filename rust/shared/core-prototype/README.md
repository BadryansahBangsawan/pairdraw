# core-prototype

The play runtime of `packages/core/src/prototype/` (TS frozen at `003ed1ce49`), as a plain
library (ADR-026): the napi crate `rust/core-prototype-rs` is a thin bridge over it.

- `port/proto.rs`, `port/rt.rs`: the plain-value helpers the bridge exposes (easing, pointer
  paths, reaction equality, sessions, timeline steps), with the JavaScript semantics they rely on.
- `ops.rs`: `evaluateVariable` (`variables.ts`) and the helpers over JS values.
- `play.rs`: over the Rust scene graph: `framesOnPage`, `topFrameOf`, `startFrame`, the session
  functions (`startSession`, `shownFrame`, `restartSession`, `sessionDrawKey`, `step`,
  `transitionMs`, `animationFor`), `reactionAt`, `timeoutReactions`, `asInstanceEdit` (an id
  generator is lent in, ADR-024), scrolling (`scrollsInPlay`, `scrollRange`, `scrollAlong`,
  `clampScroll`, `scrollIntoView`, `scrollShiftX/Y`, `liftedChildIds`), hit testing
  (`playHitTest`, `pointerPath`, `hasPointerTriggers`, `pointerReactions`), inherited reactions
  (`effectiveReactions`, `reactionsWithInherited`, `componentLayer`, `componentLayerResolver`,
  `withoutInheritedCopies`).
- `subgraph.rs`: the slice of `io/subgraph.ts` play needs for private frame copies
  (`extractPageContext`, `findPageId`) over the public scene-graph API; `core-editor`'s copy is
  crate-private.
- `scene.rs`: `changeTarget`, `createPlayScene` and `PlayScene::change_to`, with
  `core_editor::e4::play::reflow` and `core_editor::layout::{State, compute_layout,
  compute_all_layouts}` and `Graph::on_node_events`.
- `smart_animate.rs`: `matchLayers` (`smart-animate/match.ts`) and `createSmartAnimation`
  (`smart-animate/animation.ts`): a posed copy of the destination frame with `seek(progress)`.
- `scenes.rs`: `createPlayScenes`: changed frame copies (LRU limit), variable values and modes
  applied to copies only, `run` (Change to with Smart animate, Scroll to, Set variable, Set
  variable mode, Conditional), `revert`, `resolve`, `resolveBranch`, `instanceTimeouts`, `forget`.
- `timeline.rs`: `planTimeline` and `frameAt` on a virtual clock built from After delay reactions
  and scripted clicks, plus `Timeline`, `TimelineSegment`, `TimelineFrame`, `TimelineError`.
- `snapshot.rs`: `snapshotPlayFrame` over a renderer seam (`SnapshotRenderer` / `SnapshotSurface`):
  the crate has no live Skia; the window supplies the surfaces and records the PNG bytes.
- `window.rs`: the play/preview window API: `PlayWindow::open`, `step_time`, `pointer_event`,
  `key_event`, `frame_to_draw`, `snapshot`, `overlays`, `shown_frame`, `close`.

Time and frames come in as arguments: nothing here reads a clock or requests a frame.

Checked by `sh rust/tools/check-shared.sh rust/shared/core-prototype`; behaviour by
`rust-anything diff|gate rust/core-prototype-rs` (with `--node-arg=--conditions=bun` and
`--node-arg=--import=$(sh rust/parity/node-tools.sh)`).
