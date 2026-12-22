/**
 * Parity driver root for slice E9 of the Rust Core engine (`MAP.md` row 2.1). The driver body is
 * `e9-body.ts`: the document IO the headless TS editor runs for `.fig`, `.pen`, HTML and draw.io,
 * chained after every E1 operation. The Rust counterpart is `rust/core-editor-e9-rs` on
 * `rust/shared/core-editor` (`src/e9/`).
 *
 * The `.pen` reader, the HTML reader and a fresh graph mint ids with the process-wide minter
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
  ],
  // `randomHex` draws random bytes (style source ids); under the hook it counts instead:
  // `000000000001`, `000000000002`, ... big-endian, from each reset.
  [
    '/packages/scene-graph/src/random.ts',
    '\n;{ let randomCount = 0;' +
      " const restarts = (globalThis[Symbol.for('pairdraw.ids.restarts')] ??= []);" +
      ' restarts.push(() => { randomCount = 0 });' +
      ' randomHex = (bytes = 16) => {' +
      " if (!Number.isInteger(bytes) || bytes < 0) throw new RangeError('bytes must be a non-negative integer');" +
      ' randomCount += 1;' +
      ' return randomCount.toString(16).padStart(bytes * 2, "0").slice(-bytes * 2)' +
      ' } };\n'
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

const run = (await import('./e9-body.ts')).runEditorE9Script

/** Runs `script` with every E9 operation on one fresh graph and editor. */
export function runEditorE9Script(script: string): Promise<string> {
  return run(script)
}
