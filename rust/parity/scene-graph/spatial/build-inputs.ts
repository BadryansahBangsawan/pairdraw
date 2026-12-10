/**
 * Writes `spatial/inputs.jsonl` for the S2 driver: one `{"fn":"runSpatialScript","args":[script]}`
 * per line, in this order:
 *
 * 1. the hand-written scripts (`hand.ts`);
 * 2. generated scripts (`generate.ts`, seed `SEED`);
 * 3. one `loadSnapshot` script per fixture with spatial queries on top, the node table cut as
 *    `core/build-inputs.ts` cuts it (`SNAPSHOT_BYTES`);
 * 4. the converted test traces (`convert-traces.ts` output).
 *
 * A script whose driver output passes `MAX_OUTPUT` is left out, so the recording stays small.
 *
 * Usage (Bun): bun rust/parity/scene-graph/spatial/build-inputs.ts <converted traces .jsonl>
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { loadDocument } from '../../../../packages/cli/src/headless.ts'
import type { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import { setIdSession } from '../../../../packages/scene-graph/src/ids.ts'
import type { SceneNode } from '../../../../packages/scene-graph/src/types.ts'
import { encode, isRecord } from '../core/codec.ts'
import { runSpatialScript } from '../spatial.ts'
import { generateScripts, snapshotQueries } from './generate.ts'
import { HAND_SCRIPTS } from './hand.ts'

const SEED = 20261211
const GENERATED = 160
const SIZE = 12
const QUERIES = 30
const SNAPSHOT_BYTES = 600_000
const MAX_OUTPUT = 2_000_000
const FIXTURES = [
  'circle-text.fig',
  'design-system.fig',
  'gold-preview.fig',
  'slots.fig',
  'pen-imports.pen',
  'pen-layout-defaults.pen',
  'pencil_button.pen',
  'pencil_simple.pen'
]

const here = import.meta.dirname
const fixtureDir = join(here, '../../fixtures')

function line(ops: unknown, text = JSON.stringify(ops)): string {
  return JSON.stringify({ fn: 'runSpatialScript', args: [text] })
}

/** The graph's node table as driver values, cut to `SNAPSHOT_BYTES` depth first. */
function snapshotTable(graph: SceneGraph): SceneNode[] {
  const all = [...graph.nodes.values()]
  if (JSON.stringify(all.map((n) => encode(n))).length <= SNAPSHOT_BYTES) return all
  const keep = new Set<string>([graph.rootId])
  const pages = graph.getPages(true).map((page) => page.id)
  for (const page of pages) keep.add(page)
  let size = 0
  const stack = [...(graph.getNode(pages[0] ?? '')?.childIds ?? [])].reverse()
  while (stack.length > 0) {
    const id = stack.pop()
    const node = id === undefined ? undefined : graph.getNode(id)
    if (!node) continue
    size += encode(node).length
    if (size > SNAPSHOT_BYTES) break
    keep.add(node.id)
    stack.push(...[...node.childIds].reverse())
  }
  return all
    .filter((node) => keep.has(node.id))
    .map((node) => ({ ...node, childIds: node.childIds.filter((child) => keep.has(child)) }))
}

const out: string[] = []
for (const script of HAND_SCRIPTS) out.push(line(script.ops, script.text))
for (const ops of generateScripts(SEED, GENERATED, SIZE, QUERIES)) out.push(line(ops))

setIdSession(1)
for (const [i, name] of FIXTURES.entries()) {
  const graph = await loadDocument(join(fixtureDir, name))
  const table = snapshotTable(graph)
  const nodes = table.map((node) => JSON.parse(encode(node)))
  const load = { op: 'loadSnapshot', rootId: graph.rootId, nodes }
  const ids = table.filter((n) => n.type !== 'CANVAS' && n.id !== graph.rootId).map((n) => n.id)
  const pages = table.filter((n) => n.type === 'CANVAS').map((n) => n.id)
  if (ids.length === 0 || pages.length === 0) continue
  out.push(line(snapshotQueries(SEED + i + 1, [load], ids, pages, 40)))
}

const traces = readFileSync(process.argv[2] ?? '', 'utf8')
  .split('\n')
  .filter((text) => text !== '')
  .map((text): unknown => JSON.parse(text))
  .flatMap((row) => (isRecord(row) ? [line(row.script)] : []))
out.push(...traces)

const small = out.filter((text) => {
  const row: unknown = JSON.parse(text)
  const script = isRecord(row) && Array.isArray(row.args) ? row.args[0] : ''
  return typeof script === 'string' && runSpatialScript(script).length <= MAX_OUTPUT
})
const text = `${small.join('\n')}\n`
writeFileSync(join(here, 'inputs.jsonl'), text)
console.log(JSON.stringify({ lines: small.length, leftOut: out.length - small.length, bytes: text.length, traces: traces.length }))
