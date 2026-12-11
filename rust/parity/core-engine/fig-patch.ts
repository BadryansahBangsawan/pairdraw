/**
 * Parity driver root for `.fig` patched write (slice E9i): registers the original archive like
 * `parseFigFileMainThread`, edits real `.fig` fixtures and synthetic archives, saves through
 * `exportFigFile` (archive reuse, `renameFigArchive`, `writePatchedFigFile`, `writeFigFile`),
 * and tests `packages/fig/src/record-patch/**` and `encodeFigFilePayload`.
 */
import { registerHooks } from 'node:module'

const PATCHES: readonly (readonly [string, string])[] = [
  [
    '/packages/scene-graph/src/ids.ts',
    "\n;globalThis[Symbol.for('pairdraw.ids.reset')] = (session) => {" +
      ' idSession = session; nextLocalID = 1;' +
      " for (const restart of globalThis[Symbol.for('pairdraw.ids.restarts')] ?? []) restart() };\n"
  ],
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

const run = (await import('./fig-patch-body.ts')).runFigPatchScript

/** Runs `script` with the `.fig` patched-write operations. */
export function runFigPatchScript(script: string): Promise<string> {
  return run(script)
}
