/**
 * Parity driver for `addFlowchart` (`packages/core/src/io/formats/mermaid/layers.ts`): a parsed
 * Mermaid flowchart added to a fresh SceneGraph as FigJam layers, arranged by `core-arrange`.
 * The Rust counterpart is `rust/mermaid-layers-rs` on `rust/shared/core-mermaid-layers`.
 *
 * The script is a JSON list of operations:
 * - `addFlowchart {text, parent?, placement?}`: `parseFlowchart(text)`, then
 *   `addFlowchart(graph, parent, chart, placement)`; `parent` is the first page by default and
 *   `placement` is `{topLeft:{x,y}}` or `{center:{x,y}}`. The result is
 *   `{ids, layers, connectors}` with both maps as `$map` pairs in insertion order.
 *
 * The final output is the S1 runner's (`results`, `events`, `state`, `nodes`), so the layer tree,
 * every field the builders wrote and the events they emitted compare one for one. Ids come from
 * the graph's fixed id session, so the driver runs under `rust/parity/ids/load.mjs` not at all is
 * needed: the runner's graph starts at `0:1` on both sides.
 */
import { parseFlowchart } from '../../../packages/mermaid/src/flowchart/parse.ts'
import { addFlowchart } from '../../../packages/core/src/io/formats/mermaid/layers.ts'
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'

import { fontManager } from '../../../packages/core/src/text/font/manager.ts'
import { encode, isRecord } from '../scene-graph/core/codec.ts'
import {
  type ExtraOps,
  InvalidOpError,
  type Op,
  runGraphScriptWith,
  text
} from '../scene-graph/core.ts'

interface GrabbedRun {
  graph: SceneGraph
  results: string[]
  runOne(op: unknown, rethrow: boolean): void
  output(): string
}

type Placement = { topLeft: { x: number; y: number } } | { center: { x: number; y: number } }

function point(value: unknown, key: string): { x: number; y: number } {
  if (!isRecord(value) || typeof value.x !== 'number' || typeof value.y !== 'number') {
    throw new InvalidOpError(`"${key}" must be {x, y}`)
  }
  return { x: value.x, y: value.y }
}

function placementOf(op: Op): Placement | undefined {
  const raw = op.placement
  if (raw === undefined) return undefined
  if (!isRecord(raw)) throw new InvalidOpError('"placement" must be an object')
  if (raw.topLeft !== undefined) return { topLeft: point(raw.topLeft, 'placement.topLeft') }
  if (raw.center !== undefined) return { center: point(raw.center, 'placement.center') }
  throw new InvalidOpError('"placement" must be {topLeft} or {center}')
}

// The headless driver has no font host: readiness resolves without loading a face, so text is
// laid out on the estimate path without glyph metrics, as the editor drivers lay theirs out.
fontManager.setOnlineFontProviders({})
fontManager.loadFont = async () => null

const mermaidOps: ExtraOps = (name) => (name === '__grab' ? 'null' : null)

/**
 * Runs `script` on a fresh graph; every `addFlowchart` op goes through the real async builder.
 */
export async function runMermaidLayers(script: string): Promise<string> {
  let grabbed: GrabbedRun | null = null
  runGraphScriptWith('[{"op":"__grab"}]', (name, op, run) => {
    if (name === '__grab' && grabbed === null) {
      grabbed = run as unknown as GrabbedRun
      return 'null'
    }
    return mermaidOps(name, op, run)
  })
  let items: unknown
  try {
    items = JSON.parse(script)
  } catch {
    return runGraphScriptWith(script, mermaidOps)
  }
  if (!Array.isArray(items)) return runGraphScriptWith(script, mermaidOps)
  if (!grabbed) return '{"error":"failed to initialize script run"}'
  const run: GrabbedRun = grabbed
  run.results.splice(0)
  for (const item of items) {
    if (!isRecord(item) || item.op !== 'addFlowchart') {
      run.runOne(item, false)
      continue
    }
    try {
      const op = item as Op
      const source = text(op, 'text')
      const parent =
        typeof op.parent === 'string' ? op.parent : (run.graph.getPages()[0]?.id ?? '')
      if (!parent || !run.graph.getNode(parent)) {
        run.results.push(`{"ok":${encode({ error: `Parent ${parent} not found` })}}`)
        continue
      }
      const chart = parseFlowchart(source)
      const result = await addFlowchart(run.graph, parent, chart, placementOf(op))
      run.results.push(
        `{"ok":${encode({
          ids: result.ids,
          layers: result.layers,
          connectors: result.connectors
        })}}`
      )
    } catch (error) {
      run.results.push(
        `{"error":${JSON.stringify(error instanceof Error ? error.message : String(error))}}`
      )
    }
  }
  return run.output()
}
