/**
 * Parity driver root for slice E11 of the Rust Core engine (`MAP.md` row 2.1). The driver body is
 * `e11/run.ts`: the RPC commands (`packages/core/src/rpc/`), the resource cache
 * (`cache/resource.ts`), and the assembled editor (one script runs E1-E10 on one headless
 * `createEditor`). The Rust counterpart is `rust/core-editor-e11-rs` on
 * `rust/shared/core-editor` (`src/e11/`).
 *
 * The `.pen` reader and a fresh graph mint ids with the process-wide minter
 * (`packages/scene-graph/src/ids.ts`), so the driver must pin it before anything importing it is
 * loaded. This file appends the same statements `rust/parity/ids/hooks.mjs` appends — `reset`
 * starts the session and counter again — through a synchronous loader hook, so recording and gate
 * are deterministic without passing `rust/parity/ids/load.mjs` as an extra `--node-arg`. The body
 * is a dynamic import because a static one would be linked before this hook exists.
 */
import { registerHooks } from 'node:module'

const PATCHES: readonly (readonly [string, string])[] = [
  // The process-wide minter: `reset(session)` restarts it and every counter registered below.
  [
    '/packages/scene-graph/src/ids.ts',
    "\n;globalThis[Symbol.for('pairdraw.ids.reset')] = (session) => {" +
      ' idSession = session; nextLocalID = 1;' +
      " for (const restart of globalThis[Symbol.for('pairdraw.ids.restarts')] ?? []) restart() };\n"
  ],
  // `createComponentPropertyId` draws 8 random bytes; under the hook it counts instead:
  // `prop:0000000000000001`, `prop:0000000000000002`, ... from each reset.
  [
    '/packages/scene-graph/src/components/properties.ts',
    '\n;{ let propertyCount = 0;' +
      " const restarts = (globalThis[Symbol.for('pairdraw.ids.restarts')] ??= []);" +
      ' restarts.push(() => { propertyCount = 0 });' +
      " createComponentPropertyId = () => `prop:${(++propertyCount).toString(16).padStart(16, '0')}` };\n"
  ]
]

registerHooks({
  load(url, context, nextLoad) {
    const result = nextLoad(url, context)
    const patch = PATCHES.find(([suffix]) => url.endsWith(suffix))?.[1]
    if (patch === undefined || result.source === null || result.source === undefined) return result
    const source =
      typeof result.source === 'string'
        ? result.source
        : new TextDecoder().decode(result.source)
    return { ...result, source: source + patch }
  }
})

const run = (await import('./e11/run.ts')).runEditorE11Script

/** Runs `script` with every slice's operations and E11's on one fresh graph and editor. */
export function runEditorE11Script(script: string): Promise<string> {
  return run(script)
}
