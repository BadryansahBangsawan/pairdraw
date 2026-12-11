/**
 * Parity driver root for slice E3 of the Rust Core engine (`MAP.md` row 2.1). The driver body is
 * `e3-body.ts`: history, pages, clipboard, paste, delete and duplicate, chained after every E1
 * operation. The Rust counterpart is `rust/core-editor-e3-rs` on `rust/shared/core-editor`
 * (`src/e3/`).
 *
 * Paste of a `.pen` document and of styled HTML mints ids with the process-wide minter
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
  // `createComponentPropertyId` draws 8 random bytes; under the hook it counts instead.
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

const { fontManager } = await import('../../../packages/core/src/text/font/manager.ts')
const run = (await import('./e3-body.ts')).runEditorE3Script

/**
 * One process runs every script of a recording or a gate draw, and the font manager keeps the
 * faces an earlier script loaded. A loaded face makes later text measure with real metrics where
 * a fresh process estimates, which one Rust port cannot reproduce both ways. The headless editor
 * loads no faces, so a run of this driver keeps it that way. Other drivers chain E3's operations
 * through `e3-body.ts` directly and are untouched: install around this driver's own runs only,
 * counting concurrent ones so the last finish restores.
 */
let pinned = 0
let savedLoadFont: typeof fontManager.loadFont | undefined

/** Runs `script` on the E1 operations with E3's after them. */
export async function runEditorE3Script(script: string): Promise<string> {
  if (pinned++ === 0) {
    savedLoadFont = fontManager.loadFont
    fontManager.loadFont = async () => null
  }
  try {
    return await run(script)
  } finally {
    if (--pinned === 0 && savedLoadFont) {
      fontManager.loadFont = savedLoadFont
      savedLoadFont = undefined
    }
  }
}
