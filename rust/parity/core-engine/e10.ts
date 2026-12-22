/**
 * Parity driver root for slice E10 of the Rust Core engine (`MAP.md` row 2.1); the body is
 * `e10-body.ts`. The tools call `generateId()` (`packages/scene-graph/src/ids.ts`) for the
 * reaction ids `set_reactions` writes, so the driver pins that minter before anything importing
 * it is loaded, as the E9 driver does: this file appends the same reset statement
 * `rust/parity/ids/hooks.mjs` appends, and each script starts it again at session 0, counter 1,
 * so a recording mints `0:1`, `0:2`, ... whatever ran before. The body is a dynamic import
 * because a static one would be linked before this hook exists.
 */
import './e10/record-preload.mjs'
import { registerHooks } from 'node:module'

registerHooks({
  load(url, context, nextLoad) {
    const result = nextLoad(url, context)
    if (result.source === null || result.source === undefined) return result
    const source =
      typeof result.source === 'string'
        ? result.source
        : new TextDecoder().decode(result.source)
    if (url.endsWith('/packages/scene-graph/src/ids.ts')) {
      return {
        ...result,
        source:
          source +
          "\n;globalThis[Symbol.for('pairdraw.ids.reset')] = (session) => {" +
          ' idSession = session; nextLocalID = 1 };\n'
      }
    }
    // A cooperative render yields once a layer takes longer than a 48 ms frame budget, measured
    // with the wall clock; the headless driver never yields, so recording and gate stay
    // deterministic whatever the machine load.
    if (url.endsWith('/packages/design-jsx/src/cooperative.ts')) {
      return {
        ...result,
        source: source.replace('let lastYieldAt = scheduler.now()', 'let lastYieldAt = Infinity')
      }
    }
    return result
  }
})

const run = (await import('./e10-body.ts')).runEditorE10Script

/** Runs `script` with every E10 operation on one fresh graph and editor. */
export function runEditorE10Script(script: string): Promise<string> {
  return run(script)
}
