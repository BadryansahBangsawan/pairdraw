/**
 * Parity driver for `resolveFontReadiness` (`packages/core/src/text/prepare.ts`) as the headless
 * CLI runs it for `pairdraw fonts <file>` (`packages/cli/src/commands/fonts.ts`): no online font
 * provider, no web font fetch, no host or installed fonts, so a face is drawn from the bundled
 * fonts or not at all. The Rust counterpart is `rust/core-font-readiness-rs` on
 * `rust/shared/core-font-readiness`.
 *
 * Every S1 operation of `../scene-graph/core.ts` builds the graph, plus:
 * - `fontReadiness`: `await resolveFontReadiness(graph, rootIds)` with `rootIds` a list of ids
 *   (absent is the empty list), encoded with `codec.ts`.
 *
 * The font manager is one per process and keeps what it loaded. In this environment that only
 * reaches a face the bundle has some other style of, or a CSS generic family; the Rust port
 * refuses those as `Unported` and no recorded script reaches them (`build-inputs.ts`).
 */
import * as v from 'valibot'

import { fontManager } from '../../../packages/core/src/text/font/manager.ts'
import { resolveFontReadiness } from '../../../packages/core/src/text/prepare.ts'
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import { encode, isRecord } from '../scene-graph/core/codec.ts'
import { runGraphScriptWith, textList } from '../scene-graph/core.ts'

fontManager.setOnlineFontProviders({})
fontManager.setWebFontFetch(null)

interface GrabbedRun {
  graph: SceneGraph
  results: string[]
  runOne(op: unknown, rethrow: boolean): void
  output(): string
}

const scriptSchema = v.pipe(v.string(), v.parseJson(), v.array(v.unknown()))

function errorText(error: unknown): string {
  return error instanceof Error ? `${error.name}: ${error.message}` : String(error)
}

/**
 * Runs `script` with every S1 operation and `fontReadiness` on a fresh graph. The S1 operations
 * run as `runGraphScriptWith` runs them; `fontReadiness` is awaited in its place.
 */
export async function runFontReadinessScript(script: string): Promise<string> {
  const parsed = v.safeParse(scriptSchema, script)
  if (!parsed.success) return '{"error":"script is not a JSON list"}'
  let grabbed: GrabbedRun | null = null
  runGraphScriptWith('[{"op":"__grab"}]', (name, _op, run) => {
    if (name !== '__grab') return undefined
    grabbed = run as unknown as GrabbedRun
    return 'null'
  })
  if (!grabbed) return '{"error":"failed to initialize script run"}'
  const run: GrabbedRun = grabbed
  // The grab op's own result is not the script's.
  run.results.splice(0)
  for (const item of parsed.output) {
    if (isRecord(item) && item.op === 'fontReadiness') {
      try {
        const rootIds = textList(item, 'rootIds')
        run.results.push(`{"ok":${encode(await resolveFontReadiness(run.graph, rootIds))}}`)
      } catch (error) {
        run.results.push(`{"error":${JSON.stringify(errorText(error))}}`)
      }
    } else run.runOne(item, false)
  }
  return run.output()
}
