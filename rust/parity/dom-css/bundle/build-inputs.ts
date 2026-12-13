/**
 * Writes the recording inputs of `dom-css-bundle-rs` (`rust/parity/dom-css/bundle.ts`) as JSON
 * lines: hand cases per branch (fragment/standalone, inline/external, `</style` escaping, asset
 * path encoding, the declines), fixed-seed trees from `project/generate.ts`, and the fixture
 * documents' pages.
 *
 *     bun rust/parity/dom-css/bundle/build-inputs.ts
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { loadDocument } from '../../../../packages/cli/src/headless.ts'
import type { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import { setIdSession } from '../../../../packages/scene-graph/src/ids.ts'
import type { SceneNode } from '../../../../packages/scene-graph/src/types.ts'

import { encode } from '../../scene-graph/core/codec.ts'
import { runBundleScript } from '../bundle.ts'
import { generateBundleScripts, supported } from '../project/generate.ts'

const rows: string[] = []
const script = (ops: unknown[]) =>
  rows.push(JSON.stringify({ fn: 'runBundleScript', args: [JSON.stringify(ops)] }))

const PAGE = '0:2'
const frame = (id: number, overrides: Record<string, unknown> = {}, parent = PAGE, type = 'FRAME') => ({
  op: 'createNode',
  type,
  parent,
  overrides
})
const project = (nodeIds: string[], options: Record<string, unknown> = {}) => ({
  op: 'sceneNodesToDesignDocument',
  nodeIds,
  tokens: false,
  vectorElement: true,
  ...options
})
const bundle = (options: Record<string, unknown> = {}) => ({ op: 'exportHTMLBundle', ...options })

const RED = { r: 1, g: 0, b: 0, a: 1 }
const textNode = (overrides: Record<string, unknown> = {}) => ({
  op: 'createNode',
  type: 'TEXT',
  parent: PAGE,
  overrides: { x: 0, y: 0, width: 120, height: 20, text: 'Hi', fontSize: 16, ...overrides }
})

// ---- fragment -------------------------------------------------------------------------------
script([frame(3, { width: 10, height: 10 }), project(['0:3']), bundle()])
script([frame(3, { width: 10, height: 10 }), project(['0:3']), bundle({ assets: 'external' })])
script([frame(3, { width: 10, height: 10 }), project(['0:3']), bundle({ assetBasePath: 'Card #1.assets', assets: 'external' })])
script([frame(3, { width: 10, height: 10 }), project(['0:3']), bundle({ style: 'tailwind' })])
script([frame(3, { width: 10, height: 10 }), project(['0:3']), bundle({ style: 'tailwind', assets: 'external' })])
script([project([]), bundle()])
// ---- standalone -----------------------------------------------------------------------------
script([frame(3, { x: 10, y: 20, width: 30, height: 40 }), project(['0:3']), bundle({ html: 'standalone' })])
script([project([]), bundle({ html: 'standalone' })])
script([
  frame(3, { x: 90, y: 50, width: 20, height: 10 }),
  frame(4, { x: -10, y: -20, width: 30, height: 40 }),
  project(['0:3', '0:4']),
  bundle({ html: 'standalone' })
])
script([
  frame(3, { x: 5, y: 5, width: 100, height: 100, layoutMode: 'NONE' }),
  { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { x: 3, y: 4, width: 10, height: 20, fills: [{ type: 'SOLID', visible: true, opacity: 1, color: RED }] } },
  project(['0:3']),
  bundle({ html: 'standalone' })
])
script([frame(3, { x: 0, y: 0, width: 10, height: 10 }), project(['0:3'], { includeLayerNames: true }), bundle({ html: 'standalone' })])
script([frame(3, { x: 0, y: 0, width: 10, height: 10 }), project(['0:3'], { includeSourceIds: false }), bundle({ html: 'standalone' })])
// ---- style escaping and asset URL encoding --------------------------------------------------
script([textNode({ fontFamily: 'A</style>B' }), project(['0:3']), bundle({ html: 'standalone' })])
script([textNode({ fontFamily: 'C</STYLE>D' }), project(['0:3']), bundle({ html: 'standalone' })])
script([textNode({ fontFamily: 'E</style' }), project(['0:3']), bundle({ html: 'standalone' })])
script([textNode({ text: '<b>&</b>' }), project(['0:3']), bundle({ html: 'standalone' })])
script([frame(3, { x: 0, y: 0, width: 10, height: 10 }), project(['0:3']), bundle({ html: 'standalone', assets: 'external', assetBasePath: 'Card #1.assets' })])
script([frame(3, { x: 0, y: 0, width: 10, height: 10 }), project(['0:3']), bundle({ html: 'standalone', assets: 'external', assetBasePath: 'a b/c+d.assets' })])
script([frame(3, { x: 0, y: 0, width: 10, height: 10 }), project(['0:3']), bundle({ html: 'standalone', assets: 'external', assetBasePath: "q'(1) #x.assets" })])
script([frame(3, { x: 0, y: 0, width: 10, height: 10 }), project(['0:3']), bundle({ html: 'standalone', assets: 'external', assetBasePath: 'ünï.assets' })])
// ---- vectors in the page --------------------------------------------------------------------
script([
  { op: 'createNode', type: 'STAR', parent: PAGE, overrides: { x: 4, y: 6, width: 40, height: 30, pointCount: 5, starInnerRadius: 0.5, fills: [{ type: 'SOLID', visible: true, opacity: 1, color: RED }] } },
  project(['0:3']),
  bundle({ html: 'standalone' })
])
// ---- unknown values read as the default, as `??` does ---------------------------------------
script([frame(3, { width: 10, height: 10 }), project(['0:3']), bundle({ html: 'page', style: 'other', assets: 'other' })])
// ---- declines and errors --------------------------------------------------------------------
script([frame(3, { width: 10, height: 10 }), project(['0:3']), bundle({ html: 'standalone', style: 'tailwind' })])
script([frame(3, { width: 10, height: 10 }), project(['0:3']), bundle({ fonts: 'assets' })])
script([frame(3, { width: 10, height: 10 }), project(['0:3']), bundle({ loadTailwindStylesheet: true })])
script([frame(3, { width: 10, height: 10 }), { op: 'sceneNodesToDesignDocument', nodeIds: ['0:3'] }, bundle()])
script([frame(3, { width: 10, height: 10 }), project(['0:3']), { op: 'notABundle' }])
script([frame(3, { width: 10, height: 10 }), project(['0:3'], { tokens: true }), bundle()])
script([frame(3, { width: 10, height: 10 }), bundle()])

// ---- fixed-seed random trees ----------------------------------------------------------------
const SEED = 20261213
const GENERATED = 120
const SIZE = 16
for (const ops of generateBundleScripts(SEED, GENERATED, SIZE)) script(ops)

// ---- fixture pages --------------------------------------------------------------------------
const SNAPSHOT_BYTES = 300_000
const MAX_OUTPUT = 400_000
const MAX_PAGE_CHILDREN = 6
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

/** The graph's node table as driver values, cut to `SNAPSHOT_BYTES` depth first. */
function snapshotTable(graph: SceneGraph): SceneNode[] {
  const all = [...graph.nodes.values()]
  const keep = new Set<string>([graph.rootId])
  let size = 0
  const pages = graph.getPages(true).map((page) => page.id)
  for (const page of pages) keep.add(page)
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

function deeplySupported(graph: SceneGraph, node: SceneNode): boolean {
  if (!supported(node)) return false
  return node.childIds.every((id) => {
    const child = graph.getNode(id)
    return child === undefined || deeplySupported(graph, child)
  })
}

setIdSession(1)
for (const [index, name] of FIXTURES.entries()) {
  const graph = await loadDocument(join(fixtureDir, name))
  const table = snapshotTable(graph)
  const kept = new Set(table.map((node) => node.id))
  const nodes = table.map((node) => JSON.parse(encode(node)))
  const load = { op: 'loadSnapshot', rootId: graph.rootId, nodes }
  const page = table.find((node) => node.type === 'CANVAS')
  if (!page) continue
  const roots = page.childIds
    .filter((id) => kept.has(id))
    .map((id) => graph.getNode(id))
    .filter((node): node is SceneNode => node !== undefined)
    .filter((node) => deeplySupported(graph, node))
  const nodeIds = roots.slice(0, MAX_PAGE_CHILDREN).map((node) => node.id)
  if (nodeIds.length === 0) continue
  const options = index % 2 === 0 ? { html: 'standalone' } : {}
  script([load, project(nodeIds), bundle(options)])
  const whole = page.childIds.every((id) => {
    const child = graph.getNode(id)
    return child === undefined || deeplySupported(graph, child)
  })
  if (whole) script([load, project([page.id]), bundle({ html: 'standalone', assets: 'external' })])
}

script([
  frame(3, { x: 0, y: 0, width: 10, height: 10, fills: [{ type: 'SOLID', visible: true, opacity: 1, color: { r: 1, g: 0, b: 0, a: 1 } }] }),
  project(['0:3']),
  bundle({ html: 'standalone', style: 'tailwind' })
])
script([frame(3, { x: 0, y: 0, width: 10, height: 10 }), project(['0:3']), bundle({ html: 'standalone', style: 'tailwind', assets: 'external' })])
script([frame(3, { x: 0, y: 0, width: 10, height: 10 }), project(['0:3']), bundle({ html: 'standalone', fonts: 'fixture' })])
script([frame(3, { x: 0, y: 0, width: 10, height: 10 }), project(['0:3']), bundle({ html: 'standalone', loadTailwindStylesheet: true, style: 'tailwind' })])
script([frame(3, { x: 0, y: 0, width: 10, height: 10 }), project(['0:3']), bundle({ html: 'fragment' })])

const out: string[] = []
for (const row of rows) {
  const parsed: unknown = JSON.parse(row)
  const scriptText =
    parsed && typeof parsed === 'object' && 'args' in parsed && Array.isArray(parsed.args)
      ? parsed.args[0]
      : ''
  if (typeof scriptText !== 'string') continue
  let result = ''
  try {
    result = await runBundleScript(scriptText)
  } catch {
    // A script the driver itself refuses fails identically on both sides.
  }
  if (result.length <= MAX_OUTPUT) out.push(row)
}
const text = `${out.join('\n')}\n`
writeFileSync(join(here, 'inputs.jsonl'), text)
console.log(JSON.stringify({ lines: out.length, leftOut: rows.length - out.length, bytes: text.length }))
