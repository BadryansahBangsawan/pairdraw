/**
 * Parity driver for `computeOverlaps` (`packages/core/src/tools/analyze/overlaps/`), the overlap
 * analysis `analyze overlaps` and the `analyze_overlaps` RPC command run on a document's graph.
 * The Rust counterpart is `rust/core-overlaps-graph-rs` on `rust/shared/core-overlaps-graph`.
 *
 * Every S1 operation of `../scene-graph/core.ts` builds the graph, plus:
 * - `computeOverlaps`: `computeOverlaps(graph, args)` with `args` read from the op's own members
 *   `scope`, `category`, `severity`, `page`, `page_id`, `type` (strings), `min_area`,
 *   `min_ratio`, `limit` (numbers) and `include_hidden`, `include_locked`, `include_absolute`
 *   (booleans), each left out when the op lacks it. A member of another type fails the op with
 *   `InvalidOp`. The result is the function's, encoded with `codec.ts`.
 */
import { computeOverlaps } from '../../../packages/core/src/tools/analyze/overlaps/index.ts'
import type { AnalyzeOverlapsArgs } from '../../../packages/core/src/tools/analyze/overlaps/index.ts'
import { encode } from '../scene-graph/core/codec.ts'
import {
  optionalBool,
  optionalNum,
  optionalText,
  runGraphScriptWith,
  type ExtraOps,
  type Op
} from '../scene-graph/core.ts'

const TEXT_ARGS = ['scope', 'category', 'severity', 'page', 'page_id', 'type'] as const
const NUMBER_ARGS = ['min_area', 'min_ratio', 'limit'] as const
const BOOLEAN_ARGS = ['include_hidden', 'include_locked', 'include_absolute'] as const

function overlapArgs(op: Op): AnalyzeOverlapsArgs {
  const args: Record<string, unknown> = {}
  for (const key of TEXT_ARGS) {
    const value = optionalText(op, key)
    if (value !== undefined) args[key] = value
  }
  for (const key of NUMBER_ARGS) {
    const value = optionalNum(op, key)
    if (value !== undefined) args[key] = value
  }
  for (const key of BOOLEAN_ARGS) {
    const value = optionalBool(op, key)
    if (value !== undefined) args[key] = value
  }
  return args as AnalyzeOverlapsArgs
}

const overlapOps: ExtraOps = (name, op, run) => {
  if (name !== 'computeOverlaps') return undefined
  return encode(computeOverlaps(run.graph, overlapArgs(op)))
}

/** Runs `script` with every S1 operation and `computeOverlaps`, on a fresh graph. */
export function runOverlapsScript(script: string): string {
  return runGraphScriptWith(script, overlapOps)
}
