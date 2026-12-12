/**
 * Parity driver for `diffDocuments` (`packages/core/src/tools/analyze/diff/documents.ts`), the
 * CLI's `diff files` engine. The script is `[beforeOps, afterOps, options?]`; each list builds
 * one graph, `captureGraph` keeps it, and the diff of the two graphs is the result.
 */
import { diffDocuments, type DocumentDiffOptions } from '../../../packages/core/src/tools/analyze/diff/documents.ts'
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import { encode } from '../scene-graph/core/codec.ts'
import { runGraphScriptWith, type ExtraOps } from '../scene-graph/core.ts'
import { variableOps } from '../scene-graph/variables.ts'

function captureOps(capture: (graph: SceneGraph) => void): ExtraOps {
  return (name, op, run) => {
    if (name !== 'captureGraph') return variableOps(name, op, run)
    capture(run.graph)
    return encode(undefined)
  }
}

function build(ops: unknown[]): SceneGraph {
  let captured: SceneGraph | undefined
  const output = runGraphScriptWith(
    JSON.stringify([...ops, { op: 'captureGraph' }]),
    captureOps((graph) => {
      captured = graph
    })
  )
  if (!captured) throw new Error(`the graph was not captured: ${output}`)
  return captured
}

/** Runs `[beforeOps, afterOps, options?]` and returns the `DocumentDiff`. */
export function runDocumentDiffScript(script: string): string {
  let parsed: unknown
  try {
    parsed = JSON.parse(script)
  } catch {
    return encode({ error: 'invalid script' })
  }
  if (!Array.isArray(parsed) || !Array.isArray(parsed[0]) || !Array.isArray(parsed[1])) {
    return encode({ error: 'invalid script' })
  }
  const options = (parsed[2] ?? {}) as DocumentDiffOptions
  const before = build(parsed[0] as unknown[])
  const after = build(parsed[1] as unknown[])
  return encode(diffDocuments(before, after, options) as unknown)
}
