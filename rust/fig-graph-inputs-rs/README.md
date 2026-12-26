# fig-graph-inputs-rs

The port of `fig-graph-rs` (its `port.rs`, included by path) on the 1,589 hand-written scripts in `inputs.jsonl`.
Their results are too large to share one `cases.jsonl` with the other recording.

## Functions

- `runFigScript` (`graph.ts:145`)

## Loop

```sh
rust-anything record .   # record what the TS code does
rust-anything build .    # build the napi-rs module
rust-anything diff .     # run the recorded cases against Rust
rust-anything shadow .   # run both in the app, log mismatches
rust-anything gate .     # fmt, clippy, tests, unsafe, API, diff
```
