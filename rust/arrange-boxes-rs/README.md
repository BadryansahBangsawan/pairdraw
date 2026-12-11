# arrange-boxes-rs

Rust port of `arrangeBoxes` from `packages/core/src/layout/arrange/boxes.ts` (the data-only unit
of `layout/arrange/`; `layers.ts`, `apply.ts` and `routes.ts` stay TS). elkjs 0.12.0 runs in
`rust/shared/js-sandbox` (QuickJS, ADR-019); the graph handed to ELK and everything read back from
it are built and computed here.

Parity driver: `rust/parity/core-engine/arrange.ts`, inputs
`rust/parity/core-engine/arrange/inputs.jsonl`. 175/175 cases match exactly, gate passed twice.

## API

`runArrangeBoxesScript(script: string) -> Promise<string>`:

- `script` is `{"input": ArrangeInput}` with `layout` (`spread`, `compact`, `pack`, `flow`, `tree`,
  `radial`, `network`), optional `direction` (`TB`, `BT`, `LR`, `RL`), optional `spacing`, `boxes`,
  `groups` and `edges`, the shapes of `ArrangeInput` in `boxes.ts`. Ids must be unique per member
  and per edge; the driver rejects anything else with `{"error":"invalid script"}`.
- Result: `{"ok":{"boxes":[[id,{x,y,width,height}]],"groups":[...],"edges":[[id,{startSide,endSide,points}]]}}`
  with insertion order preserved, or `{"error": message}` when elkjs fails.

To wire `arrange` into E5/E10, expose the same `Sandbox` API from `js-sandbox` and port
`layers.ts`/`apply.ts` on top of the Rust `arrange` (the `ArrangeInput`/`Arrangement` shapes are the
boundary); the sandbox is one per thread and costs about 130 ms to start, so create it once.

## Loop

```sh
sh rust/tools/build-slot.sh env TSX_TSCONFIG_PATH="$PWD/tsconfig.json" sh rust/ra.sh gate rust/arrange-boxes-rs \
  --node-arg="--import=$(sh rust/parity/node-tools.sh)"
```
