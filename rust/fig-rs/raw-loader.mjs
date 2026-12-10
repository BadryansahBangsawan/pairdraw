// Node loader for Vite-style `?raw` imports (the TS original imports `schema/fig.kiwi?raw`),
// used only when rust-anything records and gates this crate.
import { register } from 'node:module'
register('./raw-hooks.mjs', import.meta.url)
