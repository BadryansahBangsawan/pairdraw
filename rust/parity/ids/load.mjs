// Gives the TS original's process-wide id minter (`packages/scene-graph/src/ids.ts`) a reset, for
// parity drivers whose code calls `generateId()` directly (the `.pen` reader mints variable, mode
// and replacement-layer ids with it, ADR-024). Node only; pass it after the TS loader:
//
//     --node-arg="--import=$(sh rust/parity/node-tools.sh)" --node-arg="--import=$PWD/rust/parity/ids/load.mjs"
//
// `ids.ts` is not edited: `hooks.mjs` appends one statement to its transpiled source that stores
// `reset(session)` under `Symbol.for('pairdraw.ids.reset')` on `globalThis`. `reset` sets the
// session and starts the local counter at 1 again, so a driver that calls it at the start of each
// script mints `<session>:1`, `<session>:2`, ... whatever ran before. The same reset restarts
// `createComponentPropertyId` (`components/properties.ts`, 8 random bytes), which under the hook
// counts: `prop:0000000000000001`, ... (the reader's slots take one). Without this hook (bun, or
// node without it) the symbol is absent and both stay random per process. Pass
// `--node-arg=--conditions=bun` too, so workspace imports reach these `src` modules, not `dist`.
import { register } from 'node:module'
register('./hooks.mjs', import.meta.url)
