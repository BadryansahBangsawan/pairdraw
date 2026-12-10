/**
 * Writes `core/inputs.jsonl` for the S1 driver: one `{"fn":"runGraphScript","args":[script]}`
 * per line, in this order:
 *
 * 1. the hand-written scripts (`hand.ts`) and the malformed scripts;
 * 2. generated scripts (`generate.ts`, seed `SEED`);
 * 3. one `loadSnapshot` script per `.fig`/`.pen` fixture, the node table `loadDocument` reads
 *    (`packages/cli/src/headless.ts`), followed by generated operations; a table larger than
 *    `SNAPSHOT_BYTES` keeps the root, every page and the first page's layers depth first until
 *    the limit, with child lists cut to the kept layers;
 * 4. a `loadSnapshot` of a hand script's final state, and the same state with its first node's id
 *    `undefined` (a node's own keys admit `undefined`, so only the snapshot's id check rejects it),
 *    then the final state of the hand script whose values are written with markers, loaded back;
 * 5. the converted test traces (`convert-traces.ts` output), all of them while the file stays
 *    under `MAX_BYTES`, else every k-th graph.
 *
 * A script whose driver output passes `MAX_OUTPUT` is left out (wide trees, where every
 * "before" image repeats a parent's growing child list), so the recording stays small.
 * Fixtures load with a fixed id session, since `.pen` readers mint ids with `generateId`.
 *
 * Usage (Bun): bun rust/parity/scene-graph/core/build-inputs.ts <converted traces .jsonl>
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { basename, join } from 'node:path'

import { loadDocument } from '../../../../packages/cli/src/headless.ts'
import type { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import { setIdSession } from '../../../../packages/scene-graph/src/ids.ts'
import { runGraphScript } from '../core.ts'
import { encode, isRecord } from './codec.ts'
import { generateScripts } from './generate.ts'
import { HAND_SCRIPTS, MALFORMED_SCRIPTS, MARKED_VALUES } from './hand.ts'

const SEED = 20261210
const GENERATED = 150
const GENERATED_LENGTH = 30
const SNAPSHOT_BYTES = 1_500_000
const MAX_BYTES = 40_000_000
const MAX_OUTPUT = 3_000_000
const FIXTURES = [
  'circle-text.fig',
  'design-system.fig',
  'gold-preview.fig',
  'slots.fig',
  'variable-override-precedence.fig',
  'pen-imports.pen',
  'pen-layout-defaults.pen',
  'pen-variables.pen',
  'pencil_button.pen',
  'pencil_simple.pen'
]

const here = import.meta.dirname
const fixtureDir = join(here, '../../fixtures')

function line(script: string): string {
  return JSON.stringify({ fn: 'runGraphScript', args: [script] })
}

/** Node table rows as the driver's JSON values. */
function rows(nodes: Iterable<unknown>): unknown[] {
  return [...nodes].map((node) => JSON.parse(encode(node)))
}

/** The graph's node table, cut to `SNAPSHOT_BYTES` as the file comment says. */
function snapshotTable(graph: SceneGraph): unknown[] {
  const all = rows(graph.nodes.values())
  if (JSON.stringify(all).length <= SNAPSHOT_BYTES) return all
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
  return rows(
    [...graph.nodes.values()]
      .filter((node) => keep.has(node.id))
      .map((node) => ({ ...node, childIds: node.childIds.filter((child) => keep.has(child)) }))
  )
}

const out: string[] = []
for (const script of HAND_SCRIPTS) out.push(line(JSON.stringify(script.ops)))
for (const script of MALFORMED_SCRIPTS) out.push(line(script))
const handCount = out.length

for (const ops of generateScripts(SEED, GENERATED, GENERATED_LENGTH)) out.push(line(JSON.stringify(ops)))
const generatedCount = out.length - handCount

const snapshotNotes: string[] = []
setIdSession(1)
for (const [i, name] of FIXTURES.entries()) {
  const graph = await loadDocument(join(fixtureDir, name))
  const nodes = snapshotTable(graph)
  const load = { op: 'loadSnapshot', rootId: graph.rootId, nodes }
  const [ops] = generateScripts(SEED + i + 1, 1, 12, [load])
  out.push(line(JSON.stringify(ops)))
  snapshotNotes.push(`${basename(name)}: ${nodes.length} of ${graph.nodes.size} nodes`)
}

// A hand script's final state, loaded back.
const finalState: unknown = JSON.parse(runGraphScript(JSON.stringify(HAND_SCRIPTS[3].ops)))
if (isRecord(finalState) && Array.isArray(finalState.nodes)) {
  const load = { op: 'loadSnapshot', rootId: finalState.rootId, nodes: finalState.nodes }
  const [ops] = generateScripts(SEED - 1, 1, 15, [load])
  out.push(line(JSON.stringify(ops)))
  const [first, ...rest] = finalState.nodes
  if (isRecord(first)) {
    const nodes = [{ ...first, id: { $undefined: true } }, ...rest]
    out.push(line(JSON.stringify([{ op: 'loadSnapshot', rootId: finalState.rootId, nodes }])))
  }
}

// A final state whose canonical text holds `$utf16`, `$object`, `$bigint` and the rest, loaded back,
// so both drivers must read the markers they write.
const marked = HAND_SCRIPTS.find((script) => script.name === MARKED_VALUES)
const markedState: unknown = marked ? JSON.parse(runGraphScript(JSON.stringify(marked.ops))) : null
if (isRecord(markedState) && Array.isArray(markedState.nodes)) {
  const load = { op: 'loadSnapshot', rootId: markedState.rootId, nodes: markedState.nodes }
  out.push(line(JSON.stringify([load, { op: 'getNode', id: '0:3' }])))
}

const traces = readFileSync(process.argv[2] ?? '', 'utf8')
  .split('\n')
  .filter((text) => text !== '')
  .map((text): unknown => JSON.parse(text))
  .flatMap((row) => (isRecord(row) ? [line(JSON.stringify(row.script))] : []))
const used = out.reduce((sum, text) => sum + text.length + 1, 0)
const traceBytes = traces.reduce((sum, text) => sum + text.length + 1, 0)
const step = Math.max(1, Math.ceil(traceBytes / Math.max(1, MAX_BYTES - used)))
const kept = traces.filter((_, i) => i % step === 0)
out.push(...kept)

const small = out.filter((text) => {
  const row: unknown = JSON.parse(text)
  const script = isRecord(row) && Array.isArray(row.args) ? row.args[0] : ''
  return typeof script === 'string' && runGraphScript(script).length <= MAX_OUTPUT
})
const text = `${small.join('\n')}\n`
writeFileSync(join(here, 'inputs.jsonl'), text)
console.log(
  JSON.stringify({
    lines: small.length,
    leftOutForOutputSize: out.length - small.length,
    bytes: text.length,
    hand: handCount,
    generated: generatedCount,
    snapshots: snapshotNotes,
    traces: `${kept.length} of ${traces.length} (every ${step})`
  })
)
