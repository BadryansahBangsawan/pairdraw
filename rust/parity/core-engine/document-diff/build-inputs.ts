/**
 * Writes `inputs.jsonl` for the `diffDocuments` driver: two graphs from `.fig` fixtures (and one
 * graph with generated edits after its snapshot), plus page and depth options.
 *
 * Usage (Bun): bun rust/parity/core-engine/document-diff/build-inputs.ts > rust/parity/core-engine/document-diff/inputs.jsonl
 */
import { join } from 'node:path'

import { loadDocument } from '../../../../packages/cli/src/headless.ts'
import type { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import { setIdSession } from '../../../../packages/scene-graph/src/ids.ts'

const FIXTURES = ['slots.fig', 'variable-override-precedence.fig'] as const
const here = import.meta.dirname
const fixtureDir = join(here, '../../fixtures')

function line(case_: unknown): string {
  return JSON.stringify({ fn: 'runDocumentDiffScript', args: [JSON.stringify(case_)] })
}

function load(graph: SceneGraph): unknown {
  const nodes = [...graph.nodes.values()].map((node) => JSON.parse(JSON.stringify(node)))
  return { op: 'loadSnapshot', rootId: graph.rootId, nodes }
}

setIdSession(1)
const graphs = new Map<string, SceneGraph>()
for (const name of FIXTURES) graphs.set(name, await loadDocument(join(fixtureDir, name)))
const slots = graphs.get('slots.fig')
const other = graphs.get('variable-override-precedence.fig')
if (!slots || !other) throw new Error('fixtures did not load')

const out: string[] = []
const emit = (before: unknown[], after: unknown[], options?: Record<string, unknown>): void => {
  out.push(line(options === undefined ? [before, after] : [before, after, options]))
}

for (const name of FIXTURES) {
  const graph = graphs.get(name)
  if (!graph) continue
  emit([load(graph)], [load(graph)])
}

emit([load(slots)], [load(other)])
emit([load(other)], [load(slots)])
emit([load(slots)], [load(other)], { depth: 0 })
emit([load(slots)], [load(other)], { depth: 1 })
emit([load(slots)], [load(other)], { depth: 3 })
emit([load(other)], [load(slots)], { page: 'Page 1' })
emit([load(other)], [load(slots)], { page: 'Missing' })
emit([load(slots)], [load(other)], { depth: 2 })
emit([load(other)], [load(other)], { depth: 1 })

// Small graphs built by hand: a frame with a rectangle and a text, changed in every way the
// patch describes (update, add, move, remove), so both drivers stay on their common path.
const PAGE = '0:2'
const base = [
  { op: 'createNode', type: 'FRAME', parent: PAGE, overrides: { name: 'Card', x: 10, y: 20, width: 200, height: 120 } },
  { op: 'createNode', type: 'RECTANGLE', parent: PAGE, overrides: { name: 'Badge', x: 30, y: 40 } },
  { op: 'createNode', type: 'TEXT', parent: PAGE, overrides: { name: 'Note', text: 'hello', x: 50 } }
]
const card = '0:3'
const badge = '0:4'
const note = '0:5'
const changes: unknown[][] = [
  [],
  [{ op: 'updateNode', id: badge, changes: { x: 44 } }],
  [{ op: 'updateNode', id: badge, changes: { name: 'Price', width: 80 } }],
  [{ op: 'updateNode', id: note, changes: { text: 'bye' } }],
  [{ op: 'insertChildAt', id: badge, parent: card, index: 0 }],
  [{ op: 'insertChildAt', id: badge, parent: card, index: 0 }, { op: 'insertChildAt', id: badge, parent: PAGE, index: 0 }],
  [{ op: 'deleteNode', id: badge }],
  [{ op: 'createNode', type: 'ELLIPSE', parent: PAGE, overrides: { name: 'Dot', x: 5, y: 6 } }],
  [{ op: 'createNode', type: 'TEXT', parent: card, overrides: { name: 'Label', text: 'new' } }],
  [{ op: 'cloneTree', id: card, parent: PAGE }],
  [{ op: 'updateNode', id: card, changes: { width: 240, name: 'Sheet' } }, { op: 'deleteNode', id: note }],
  [{ op: 'insertChildAt', id: note, parent: card, index: 1 }, { op: 'insertChildAt', id: note, parent: card, index: 0 }],
  [{ op: 'updateNode', id: badge, changes: { name: 'Row\nOne' } }],
  [{ op: 'updateNode', id: badge, changes: { fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 } }] } }],
  [{ op: 'updateNode', id: card, changes: { cornerRadius: 8, itemSpacing: 4 } }],
  [{ op: 'createNode', type: 'GROUP', parent: card, overrides: { name: 'Inner' } }, { op: 'insertChildAt', id: note, parent: '0:6', index: 0 }],
  [{ op: 'createNode', type: 'FRAME', parent: PAGE, overrides: { name: 'Card' } }],
  [{ op: 'deleteNode', id: note }, { op: 'createNode', type: 'TEXT', parent: card, overrides: { name: 'Note', text: 'again' } }],
  [{ op: 'insertChildAt', id: card, parent: PAGE, index: 0 }, { op: 'insertChildAt', id: badge, parent: card, index: 2 }],
  // An added text with a lone surrogate, which the patch writes as Design JSX.
  [{ op: 'createNode', type: 'TEXT', parent: PAGE, overrides: { name: 'Odd', text: 'a\uD800b', x: 10 } }]
]
for (const change of changes) emit(base, [...base, ...change])

console.log(out.join('\n'))
