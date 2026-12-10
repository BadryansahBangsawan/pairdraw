# Spec: the Rust SceneGraph (milestone 1, row 1.6)

- **Goal:** `rust/shared/scene-graph` holds a Rust `Graph` that behaves like `packages/scene-graph`'s
  `SceneGraph` and the ~15,000 lines of scene-graph code that take it, proven case by case.
- **Proof:** parity drivers (ADR-027). A TS driver runs a JSON op script on a fresh graph and
  returns every result, the events in delivery order and the full final state; its Rust port runs
  the same script on the Rust graph. Each driver crate must show `diff` N/N and pass gate; the
  library passes `rust/tools/check-shared.sh` (ADR-026). Every driver crate is re-diffed after
  every library change.
- **Shape:** the graph owns all state, changes through commands, and reports events through a
  journal the caller drains (ADR-028). Nodes are typed; scripts are checked against the TS types
  on both sides (ADR-029).
- **Driver contract:** nodes and event payloads are encoded canonically (typed objects sorted by
  UTF-16 code units, ordered patches, records in JS order); a field the TS types reject fails the
  op with the checker's error (`InvalidField: <path>: ...`) on both sides; both codecs revive the
  same marker forms and leave every other marker-shaped value a plain object.
- **Order:** S1 core (no variables) → S2 hit test, S3 variables (S1 scripts rerun with variables)
  and S5 feature modules in parallel → S4 instances → S6 variations/scaling, S7 checkpoint,
  transfer, undo. The fig, pen, dom-css and design-jsx exports each slice unblocks follow it
  (`rust/research/scene-graph.md`, Slices).
- **Inputs:** hand-written cases with every error path, a fixed-seed generator, the scene-graph
  test traces that replay identically, and the fixtures loaded as state.
- **Not in it:** core (milestone 2), the TS code itself (nothing under `packages/` changes),
  behaviour on values the TS types forbid.
- **Done:** every slice's driver gated, the library checked, the listed exports of the other
  packages ported as driver ops, `MAP.md` row 1.6 marked done.
