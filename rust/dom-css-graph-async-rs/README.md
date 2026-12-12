# dom-css-graph-async-rs

Rust port of the async DOM→SceneGraph exports in `graph-async.ts`
(`designDocumentToSceneGraph`, `htmlToSceneGraph`, `tailwindHTMLToSceneGraph`), bridged with
napi-rs. One fresh graph per script; ids come from a deterministic `2:n` counter.

## Functions

- `runDomCssGraphAsyncScript` (`graph-async.ts`)

## Loop

```sh
sh rust/tools/build-slot.sh sh rust/ra.sh record rust/dom-css-graph-async-rs --inputs=rust/parity/dom-css/graph-async-inputs.jsonl --count=0 --node-arg=--conditions=bun --node-arg="--import=$(sh rust/parity/node-tools.sh)"
sh rust/tools/build-slot.sh sh rust/ra.sh build rust/dom-css-graph-async-rs
sh rust/tools/build-slot.sh sh rust/ra.sh diff rust/dom-css-graph-async-rs
sh rust/tools/build-slot.sh sh rust/ra.sh gate rust/dom-css-graph-async-rs --node-arg=--conditions=bun --node-arg="--import=$(sh rust/parity/node-tools.sh)"
```
