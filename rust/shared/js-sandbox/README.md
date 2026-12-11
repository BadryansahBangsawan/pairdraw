# js-sandbox

The one internal QuickJS engine (ADR-019), for ELK and later design JSX and Tailwind. QuickJS
through `rquickjs` (`=0.15.0`, QuickJS-NG); the C toolchain `cc` builds it, so this crate needs a
working C compiler.

## API

```rust
use js_sandbox::{Limits, Sandbox};
use std::time::Duration;

let sandbox = Sandbox::new(Limits::default())?;            // ~130 ms: compile and evaluate the bundle
let json = sandbox.elk_layout(graph_json, Some(Duration::from_secs(60)))?;
```

- `Sandbox::new(limits)` starts one runtime and loads `vendor/elk/elk.bundled.js.txt` (elkjs
  0.12.0 byte for byte, pinned by ADR-019). Keep the `Sandbox` and call `elk_layout` again; one
  sandbox per thread is the shape callers use.
- `elk_layout(graph_json, timeout)` lays the JSON graph out with elkjs and returns the layout
  graph as JSON text. The JS entry point is `__elk_layout(text)`, which always resolves with a
  JSON string: `{"ok": <graph>}` or `{"error": <message>}`. Non-finite numbers (ELK can produce
  `NaN`/`Infinity`, which `JSON.stringify` would turn into `null`) are marked as
  `{"$number":"NaN"}` so the host can tell them from a real `null`.
- `Limits { memory_bytes, stack_bytes }`: QuickJS's allocator fails above `memory_bytes`
  (512 MiB by default), and the interrupt handler stops the interpreter when the call's
  `Timeout` passes. There is no filesystem, network, script loader, `eval` of user input, or
  process spawn; the only input is the graph text.
- `SandboxError`: `Engine(message)`, `Timeout`, `OutOfMemory`, `Layout(message)`.

## Numbers match V8

`Math.sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `log`, `log10`, `pow` and `hypot` are
replaced by [`ferrigura-jsmath`]'s `node` module, which computes Node 24/V8 13.6's values bit for
bit; the probe in the lane report checked 20,000 varied inputs per function against Node 26.13.0
and every one matched. Without this, ELK's radial and stress layouts drift in the last bit from the
recorded TS results. `Math.random` is left alone (ELK's only use is the SPOrE importer's
unseeded nudge, which `arrangeBoxes` avoids with its own duplicate-centre move).

## The vendored bundle

`vendor/elk/` holds `elk.bundled.js.txt` (the exact `elkjs@0.12.0/lib/elk.bundled.js` bytes) and
its EPL-2.0 license. `refresh-elk.sh` re-copies both from the installed package and refuses a
version other than 0.12.0. The `.txt` suffix and its reason are explained in
`vendor/elk/README.md`, and `src/harness.rs` keeps the sandbox's own JavaScript as Rust strings so
the crate holds no `.js` source file at all.

[`ferrigura-jsmath`]: https://crates.io/crates/ferrigura-jsmath
