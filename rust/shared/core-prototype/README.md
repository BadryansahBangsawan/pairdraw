# core-prototype

The play runtime of `packages/core/src/prototype/` (TS frozen at `003ed1ce49`), as a plain
library (ADR-026): the napi crate `rust/core-prototype-rs` is a thin bridge over it.

- `port/proto.rs`, `port/rt.rs`: the plain-value helpers the bridge exposes (easing, pointer
  paths, reaction equality, sessions, timeline steps), with the JavaScript semantics they rely on.
- `ops.rs`: `evaluateVariable` (`variables.ts`) and the helpers over JS values.
- `play.rs`: over the Rust scene graph: `framesOnPage`, `topFrameOf`, `startFrame`, the session
  functions (`startSession`, `shownFrame`, `restartSession`, `sessionDrawKey`, `step`,
  `transitionMs`, `animationFor`), scrolling (`scrollsInPlay`, `scrollRange`, `scrollAlong`,
  `clampScroll`, `scrollIntoView`, `scrollShiftX/Y`, `liftedChildIds`), hit testing (`playHitTest`,
  `pointerPath`, `hasPointerTriggers`, `pointerReactions`), inherited reactions
  (`effectiveReactions`, `reactionsWithInherited`, `componentLayer`, `componentLayerResolver`,
  `withoutInheritedCopies`).

Checked by `sh rust/tools/check-shared.sh rust/shared/core-prototype`.
