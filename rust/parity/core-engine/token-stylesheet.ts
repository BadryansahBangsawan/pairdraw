/**
 * Parity driver for the `tokens` RPC command (`packages/core/src/rpc/variables-command.ts`) in
 * its `css` and `tailwind` formats: `exportTokenStylesheet` over dom-css's `tokenStylesheet`,
 * checked by the headless CSS object model, as `pairdraw tokens <file>` runs it. The Rust
 * counterpart is `rust/core-token-stylesheet-rs` on `rust/shared/core-token-stylesheet`.
 *
 * Every S1 operation of `../scene-graph/core.ts` and every S3 variable operation of
 * `../scene-graph/variables.ts` builds the graph, plus:
 * - `tokens`: `await tokensCommand.execute(graph, { format, collection, type })`, each member
 *   read from the op as optional text, encoded with `codec.ts`.
 */
import * as v from 'valibot'

import { tokensCommand } from '../../../packages/core/src/rpc/variables-command.ts'
import { tokenValidator } from '../../../packages/dom-css/src/tokens/cssom-validator.ts'
import { cssExpressionProblem } from '../../../packages/dom-css/src/tokens/expression.ts'
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import { encode, isRecord } from '../scene-graph/core/codec.ts'
import { optionalText, runGraphScriptWith } from '../scene-graph/core.ts'
import { variableOps } from '../scene-graph/variables.ts'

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
 * Runs `script` with the S1 and S3 operations and `tokens` on a fresh graph. The S1 and S3
 * operations run as `runGraphScriptWith` runs them; `tokens` is awaited in its place.
 */
export async function runTokenStylesheetScript(script: string): Promise<string> {
  const parsed = v.safeParse(scriptSchema, script)
  if (!parsed.success) return '{"error":"script is not a JSON list"}'
  let grabbed: GrabbedRun | null = null
  runGraphScriptWith('[{"op":"__grab"}]', (name, op, run) => {
    if (name !== '__grab') return variableOps(name, op, run)
    grabbed = run as unknown as GrabbedRun
    return 'null'
  })
  if (!grabbed) return '{"error":"failed to initialize script run"}'
  const run: GrabbedRun = grabbed
  // The grab op's own result is not the script's.
  run.results.splice(0)
  for (const item of parsed.output) {
    if (isRecord(item) && item.op === 'tokens') {
      try {
        const args = {
          format: optionalText(item, 'format'),
          collection: optionalText(item, 'collection'),
          type: optionalText(item, 'type')
        }
        run.results.push(`{"ok":${encode(await tokensCommand.execute(run.graph, args))}}`)
      } catch (error) {
        run.results.push(`{"error":${JSON.stringify(errorText(error))}}`)
      }
    } else if (isRecord(item) && item.op === 'validatorDeclaration') {
      try {
        const result = tokenValidator.declaration(optionalText(item, 'name') ?? '', optionalText(item, 'value') ?? '')
        run.results.push(`{"ok":${encode(result)}}`)
      } catch (error) {
        run.results.push(`{"error":${JSON.stringify(errorText(error))}}`)
      }
    } else if (isRecord(item) && item.op === 'validatorCondition') {
      try {
        const result = tokenValidator.condition(optionalText(item, 'condition') ?? '')
        run.results.push(`{"ok":${encode(result)}}`)
      } catch (error) {
        run.results.push(`{"error":${JSON.stringify(errorText(error))}}`)
      }
    } else if (isRecord(item) && item.op === 'cssExpressionProblem') {
      try {
        const tokens = Array.isArray(item.tokens) ? new Set(item.tokens as string[]) : new Set<string>()
        const support = 'support' in item ? () => Boolean(item.support) : undefined
        const result = cssExpressionProblem(
          optionalText(item, 'css') ?? '',
          (optionalText(item, 'unit') ?? 'number') as never,
          tokens,
          tokenValidator,
          support
        )
        run.results.push(`{"ok":${encode(result)}}`)
      } catch (error) {
        run.results.push(`{"error":${JSON.stringify(errorText(error))}}`)
      }
    } else run.runOne(item, false)
  }
  return run.output()
}
