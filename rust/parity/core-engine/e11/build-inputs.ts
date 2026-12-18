/**
 * Writes `e11/inputs.jsonl` for the E11 driver (`../e11.ts`): hand scripts for the RPC commands
 * and the resource cache, hand scripts for cross-slice orders, and seeded mixed scripts that run
 * the operations of every slice on one editor with `e11State` after each step.
 *
 * The mixed scripts start from one rich document (`BASE`) and draw their steps from the ops the
 * slice drivers' own recorded inputs hold (`editor`, `e1b`, `e2`-`e8`, `e10`, and
 * `rust/core-editor-e9-rs/inputs.jsonl`): a slice first, then an op name, then one recorded
 * instance. Ids in those ops name the layers of their own documents; on `BASE` the same ids name
 * other layers or none, which both sides must answer alike. Each script holds one plugin API:
 * `toolsCreate` (and no `figma*` op) or `figmaCreate` (and no `tool*` op), as the TS driver keeps
 * the two in separate maps. Guide ops and style creation, which both mint counted UUIDs, do not
 * meet in one script: the Rust slices count them apart (`e5.uuids`, `e7.uuids`).
 *
 * Run: `node --import <tsx> rust/parity/core-engine/e11/build-inputs.ts [count] [seed]`.
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const root = join(here, '..')
const FN = 'runEditorE11Script'

type Op = Record<string, unknown>

function mulberry32(seed: number): () => number {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

const count = Number(process.argv[2] ?? 900)
const random = mulberry32(Number(process.argv[3] ?? 20261211))
const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]

// ── the base document ──

const solid = (r: number, g: number, b: number, a = 1) => ({
  type: 'SOLID',
  color: { r, g, b, a },
  opacity: 1,
  visible: true
})

const BASE_DOC: Op[] = [
  {
    op: 'addCollection',
    collection: {
      id: 'c1',
      name: 'Theme',
      modes: [
        { modeId: 'm1', name: 'Light' },
        { modeId: 'm2', name: 'Dark' }
      ],
      defaultModeId: 'm1',
      variableIds: []
    }
  },
  {
    op: 'addCollection',
    collection: {
      id: 'c2',
      name: 'Size',
      modes: [{ modeId: 'n1', name: 'Default' }],
      defaultModeId: 'n1',
      variableIds: []
    }
  },
  ...[
    ['v1', 'FLOAT', 'c1', { m1: 10, m2: 20 }],
    ['v2', 'COLOR', 'c1', { m1: { r: 1, g: 0, b: 0, a: 1 }, m2: { r: 0, g: 0, b: 1, a: 1 } }],
    ['v3', 'STRING', 'c1', { m1: 'Hello', m2: 'Bye' }],
    ['v4', 'BOOLEAN', 'c1', { m1: true, m2: false }],
    ['v5', 'FLOAT', 'c1', { m1: { aliasId: 'v1' }, m2: 5 }],
    ['w1', 'FLOAT', 'c2', { n1: 8 }]
  ].map(([id, type, collectionId, valuesByMode]) => ({
    op: 'addVariable',
    variable: {
      id,
      name: id,
      type,
      collectionId,
      valuesByMode,
      description: '',
      hiddenFromPublishing: false
    }
  })),
  // 0:3 an auto-layout row with a rectangle and a text
  {
    op: 'createNode',
    type: 'FRAME',
    parent: '0:2',
    overrides: {
      name: 'Row',
      x: 0,
      y: 0,
      width: 200,
      height: 100,
      layoutMode: 'HORIZONTAL',
      itemSpacing: 8,
      paddingTop: 4,
      paddingLeft: 4,
      paddingRight: 4,
      paddingBottom: 4,
      fills: [solid(1, 1, 1)]
    }
  },
  {
    op: 'createNode',
    type: 'RECTANGLE',
    parent: '0:3',
    overrides: {
      name: 'Swatch',
      width: 40,
      height: 40,
      fills: [solid(0, 0.5, 1)],
      strokes: [solid(0, 0, 0)]
    }
  },
  {
    op: 'createNode',
    type: 'TEXT',
    parent: '0:3',
    overrides: { name: 'Label', width: 80, height: 20, text: 'Hello', fontFamily: 'Inter' }
  },
  {
    op: 'createNode',
    type: 'ELLIPSE',
    parent: '0:2',
    overrides: { name: 'Dot', x: 260, y: 10, width: 50, height: 50, fills: [solid(0, 0.5, 1)] }
  },
  // 0:7 and 0:10: two frames of one shape (a cluster)
  ...[0, 1].flatMap((i) => [
    {
      op: 'createNode',
      type: 'FRAME',
      parent: '0:2',
      overrides: { name: `Card ${i}`, x: 0, y: 150 + 120 * i, width: 120, height: 80 }
    },
    {
      op: 'createNode',
      type: 'RECTANGLE',
      parent: `0:${7 + 3 * i}`,
      overrides: { x: 10, y: 10, width: 30, height: 30, cornerRadius: 4, fills: [solid(1, 0, 0)] }
    },
    {
      op: 'createNode',
      type: 'TEXT',
      parent: `0:${7 + 3 * i}`,
      overrides: {
        x: 10,
        y: 50,
        width: 90,
        height: 20,
        text: 'World',
        lineHeight: { unit: 'PIXELS', value: 20 }
      }
    }
  ]),
  {
    op: 'createNode',
    type: 'RECTANGLE',
    parent: '0:2',
    overrides: { name: 'Over', x: 280, y: 30, width: 50, height: 50, fills: [solid(0, 0.5, 1)] }
  },
  { op: 'bindVariable', nodeId: '0:4', field: 'fills/0/color', variableId: 'v2' },
  { op: 'bindVariable', nodeId: '0:3', field: 'itemSpacing', variableId: 'w1' }
]

function base(api: 'tools' | 'figma'): Op[] {
  return [
    { op: 'editorCreate' },
    ...BASE_DOC,
    { op: api === 'tools' ? 'toolsCreate' : 'figmaCreate' }
  ]
}

// ── the slices' recorded ops ──

const SOURCES: [string, string][] = [
  ['e1a', 'editor/inputs.jsonl'],
  ['e1b', 'e1b/inputs.jsonl'],
  ['e2', 'e2/inputs.jsonl'],
  ['e3', 'e3/inputs.jsonl'],
  ['e4', 'e4/inputs.jsonl'],
  ['e5', 'e5/inputs.jsonl'],
  ['e6', 'e6/inputs.jsonl'],
  ['e7', 'e7/inputs.jsonl'],
  ['e8', 'e8/inputs.jsonl'],
  ['e9', '../../core-editor-e9-rs/inputs.jsonl'],
  ['e10', 'e10/inputs.jsonl']
]

const NEVER = new Set(['editorCreate', 'figmaCreate', 'toolsCreate', '__grab', 'e11State'])

/** Per slice, per op name, the recorded instances. */
const pools = new Map<string, Map<string, string[]>>()
for (const [slice, file] of SOURCES) {
  const byName = new Map<string, string[]>()
  for (const line of readFileSync(join(root, file), 'utf8').split('\n')) {
    if (!line.trim()) continue
    let ops: unknown
    try {
      ops = JSON.parse(JSON.parse(line).args[0])
    } catch {
      continue
    }
    if (!Array.isArray(ops)) continue
    for (const op of ops) {
      if (typeof op !== 'object' || op === null || Array.isArray(op)) continue
      const name = (op as Op).op
      if (typeof name !== 'string' || NEVER.has(name)) continue
      const text = JSON.stringify(op)
      if (text.length > 3000) continue
      const list = byName.get(name) ?? []
      if (list.length < 40 && !list.includes(text)) list.push(text)
      byName.set(name, list)
    }
  }
  pools.set(slice, byName)
}

const STYLE_MINTING = (op: Op) =>
  op.op === 'editorCreateStyleFromSelection' ||
  (op.op === 'toolRun' && typeof op.name === 'string' && op.name.includes('style'))

/**
 * Ops left out of the mixed scripts, each for a reason outside this slice:
 * - refused as `Unported` on the mixed document: `.fig` save of text and variable collections
 *   (slice E9's `.fig` write), flatten and boolean operations of text (slice E5);
 * - `duplicateNode` of the page into itself, whose copies grow the output past what V8 can hold;
 * - `ioExtractExportGraph`, after which a fresh `.pen` read numbers its graph from another id
 *   (the session counter the TS extraction advances);
 * - `addCollection` of a collection that exists, whose `variableIds` TS takes as given and the
 *   Rust graph rebuilds from the variables.
 */
const OTHER_SLICES_OPEN = (op: Op) =>
  // Deferred pastes: their placeholder is settled by E3's own runner, which the mixed runner
  // does not call (E3's `plain`, `styled` and `.fig` pastes are covered by E3's hand scripts).
  op.op === 'pasteFromHTML' ||
  op.op === 'pastePlainText' ||
  op.op === 'pasteSnapshot' ||
  op.op === 'pasteStyledHTML' ||
  op.op === 'editorFlattenSelected' ||
  op.op === 'editorBooleanOperationSelected' ||
  // Owned by lane EFU (E8): `editorFocusComponent` validates its args before the editor in
  // Rust, and a `select` naming one layer twice leaves a different selection. Kept out of the
  // mixed pool until EFU lands those; their own drivers cover the ops.
  op.op === 'editorFocusComponent' ||
  // The E5 arrange op (lane FLK-r / t282) records through `record_edit`, which takes source
  // marks; TS's `arrangeNodes` records with `ownStep: true`, whose `pushStep` takes none, so
  // undoing it removes `source.editedFields` in Rust only. Kept out until `record_edit` grows
  // TS's own-step path (lane-E11F.md, E11F-3).
  op.op === 'editorArrangeNodes' ||
  // The icon ops (lane FLK-r) read `parentId` before the icon name, and `previewUpdate`
  // (lane E2/E6) leaves `derivedTextHeight` where TS keeps null; report, then re-enable.
  op.op === 'editorPlaceIcon' ||
  op.op === 'editorSwapIcon' ||
  op.op === 'previewUpdate' ||
  // Text outlines need the loaded fonts' glyphs (milestone 3); E5's op declines as Unported.
  op.op === 'editorOutlineTextSelected' ||
  // Undo of an own-step edit (the arrange marks above) diverges until that lands; the other
  // undos re-run their steps' own programs and are covered by the E3 hand scripts.
  op.op === 'undoAction' ||
  op.op === 'redoAction' ||
  (op.op === 'ioWriteDocument' && op.format === 'fig') ||
  (op.op === 'duplicateNode' && (op.id === '0:2' || op.id === '0:1')) ||
  op.op === 'ioExtractExportGraph' ||
  // Extraction ops mint/advance the TS session counter before a deferred read settles (the same
  // class as `ioExtractExportGraph`); the counter is E9's (lane-E11F.md, open difference 2).
  op.op === 'ioExtractPageContext' ||
  // The token stylesheet refuses a mode with a condition of its own (`core-token-stylesheet`),
  // while the app's `tokens` command prints the spread; that crate is gated elsewhere.
  op.op === 'editorSetModeCondition' ||
  op.op === 'addCollection'

/**
 * Ops the driver awaits. After `addPage` they are left out: its `void switchPage` finishes at an
 * await only when the awaited op takes enough turns (loading a font does, a token sheet does
 * not), and the Rust editor leaves the switch pending as a script without awaits does.
 */
const AWAITED = (op: Op) =>
  op.op === 'toolRun' ||
  (op.op === 'rpc' && ['font-status', 'tokens', 'query'].includes(String(op.command)))

/**
 * Orders the mixed scripts leave out, each a cross-slice difference this lane found and reports
 * (lane-E11 result, "Open differences"):
 * - an awaited op after `addPage` (see `AWAITED`);
 * - a tool change while a connector a click started is open: TS cancels it on `tool:changed`
 *   (connectors/draw.ts:119), the Rust `set_active_tool` does not;
 * - undo or redo while a node preview is open (E2 previews under E3 history);
 * - anything after deleting the page itself (`svgImport` then fails with another message).
 */
function fitsAfter(op: Op, seen: Set<string>): boolean {
  if (seen.has('addPage') && AWAITED(op)) return false
  // Two deferred reads in one script settle in the TS promise order, which a synchronous queue
  // cannot follow; each script holds at most one (`deferHtml`'s own note says so).
  const deferred = (candidate: Op) =>
    candidate.op === 'htmlRead' || candidate.op === 'codeRead' || candidate.op === 'drawioRead'
  if (deferred(op) && [...seen].some((name) => name === 'htmlRead' || name === 'codeRead' || name === 'drawioRead'))
    return false
  if (seen.has('editorConnectorBegin') && op.op === 'setTool') return false
  if (seen.has('beginNodePreview') && (op.op === 'undoAction' || op.op === 'redoAction'))
    return false
  return !(op.op === 'deleteNode' && (op.id === '0:2' || op.id === '0:1'))
}

function allowed(op: Op, api: 'tools' | 'figma', guides: boolean): boolean {
  const name = String(op.op)
  // A recorded `select` naming one layer twice leaves a different selection in Rust (lane EFU).
  if (
    OTHER_SLICES_OPEN(op) ||
    (op.op === 'select' && Array.isArray(op.ids) && new Set(op.ids).size !== op.ids.length)
  )
    return false
  if (api === 'tools' && name.startsWith('figma')) return false
  if (api === 'figma' && name.startsWith('tool')) return false
  if (guides) return !STYLE_MINTING(op)
  return !name.includes('Guide')
}

const RPC_STEPS: Op[] = [
  { op: 'rpc', command: 'info' },
  { op: 'rpc', command: 'pages' },
  { op: 'rpc', command: 'tree' },
  { op: 'rpc', command: 'tree', args: { depth: 1 } },
  { op: 'rpc', command: 'find', args: { name: 'a' } },
  { op: 'rpc', command: 'find', args: { type: 'rectangle', limit: 2 } },
  { op: 'rpc', command: 'node', args: { id: '0:3' } },
  { op: 'rpc', command: 'node', args: { id: '0:5' } },
  { op: 'rpc', command: 'variables' },
  { op: 'rpc', command: 'tokens' },
  { op: 'rpc', command: 'tokens', args: { format: 'tailwind' } },
  { op: 'rpc', command: 'analyze_colors', args: { similar: true } },
  { op: 'rpc', command: 'analyze_typography' },
  { op: 'rpc', command: 'analyze_spacing' },
  { op: 'rpc', command: 'analyze_clusters', args: { minSize: 10 } },
  { op: 'rpc', command: 'analyze_overlaps' },
  { op: 'rpc', command: 'font-status' }
]

function step(api: 'tools' | 'figma', guides: boolean): Op {
  const r = random()
  if (r < 0.06) return pick(RPC_STEPS)
  for (;;) {
    const slice = pick([...pools.keys()])
    const byName = pools.get(slice)
    if (!byName || byName.size === 0) continue
    const name = pick([...byName.keys()])
    const op = JSON.parse(pick(byName.get(name) ?? [])) as Op
    if (allowed(op, api, guides)) return op
  }
}

function mixed(index: number): Op[] {
  const api = index % 2 === 0 ? 'tools' : 'figma'
  const guides = index % 4 < 2
  const script = base(api)
  const steps = 8 + Math.floor(random() * 22)
  const seen = new Set<string>()
  for (let i = 0; i < steps; i++) {
    let next = step(api, guides)
    while (!fitsAfter(next, seen)) next = step(api, guides)
    seen.add(String(next.op))
    script.push(next, { op: 'e11State' })
  }
  script.push(
    { op: 'editorState' },
    { op: 'editorEvents' },
    { op: 'editorEventLog' },
    { op: 'e11State' }
  )
  return script
}

// ── hand scripts ──

const hand: Op[][] = []

// The RPC commands on the base document, with their arguments' edges.
const rpcHand: Op[] = [
  ...base('tools'),
  { op: 'addPage', name: 'Two' },
  { op: 'addPage', name: '1' },
  { op: 'createNode', type: 'FRAME', parent: '0:14', overrides: { name: 'On two', width: 10 } },
  { op: 'rpc' },
  { op: 'rpc', command: 5 },
  { op: 'rpc', command: 'nope' },
  { op: 'rpc', command: 'info', args: 3 },
  { op: 'rpc', command: 'info', args: [] },
  { op: 'rpc', command: 'info', args: null },
  { op: 'rpc', command: 'tree', args: { depth: 'x' } },
  { op: 'rpc', command: 'find', args: { similar: 1 } },
  ...[
    'info',
    'font-status',
    'pages',
    'tree',
    'find',
    'node',
    'variables',
    'tokens',
    'analyze_colors',
    'analyze_typography',
    'analyze_spacing',
    'analyze_clusters',
    'analyze_overlaps'
  ].map((command) => ({ op: 'rpc', command })),
  ...[
    {},
    { depth: 0 },
    { depth: -1 },
    { depth: 0.5 },
    { depth: { $num: 'NaN' } },
    { page: 'Two' },
    { page: '1' },
    { page: 'Nope' },
    { page_id: '0:14' },
    { page_id: '0:3' },
    { page_id: '', page: 'Two' },
    { page: '' }
  ].map((args) => ({ op: 'rpc', command: 'tree', args })),
  ...[
    { name: 'CARD' },
    { name: '' },
    { type: 'text' },
    { type: 'Rectangle' },
    { type: '' },
    { limit: 0 },
    { limit: 1 },
    { limit: -1 },
    { limit: 2.5 },
    { limit: { $num: 'NaN' } },
    { page: 'Two' },
    { page_id: 'x' },
    { page: 'Nope', name: 'a' }
  ].map((args) => ({ op: 'rpc', command: 'find', args })),
  ...['0:1', '0:2', '0:3', '0:4', '0:5', '0:8', '0:13', 'nope', ''].map((id) => ({
    op: 'rpc',
    command: 'node',
    args: { id }
  })),
  ...[{}, { type: 'color' }, { type: 'FLOAT' }, { type: 'x' }, { collection: 'THE' }, { collection: '' }].map(
    (args) => ({ op: 'rpc', command: 'variables', args })
  ),
  ...[
    { format: 'css' },
    { format: 'tailwind' },
    { format: 'dtcg' },
    { format: 'dtcg', collection: 'size' },
    { format: 'dtcg', type: 'color' },
    { format: 'scss' },
    { format: '' },
    { type: 'color' },
    { type: 'nope' },
    { collection: 'size' }
  ].map((args) => ({ op: 'rpc', command: 'tokens', args })),
  ...[
    { similar: true },
    { similar: true, threshold: 0 },
    { similar: true, threshold: 1000 },
    { similar: false, threshold: 1000 },
    { similar: true, threshold: { $num: 'NaN' } }
  ].map((args) => ({ op: 'rpc', command: 'analyze_colors', args })),
  ...[
    { minSize: 10 },
    { minSize: 0, minCount: 1 },
    { minSize: 0, minCount: 1, limit: 2 },
    { minSize: 0, minCount: 1, limit: -1 },
    { minSize: 0, minCount: 1, limit: 0.5 },
    { minSize: 1000 }
  ].map((args) => ({ op: 'rpc', command: 'analyze_clusters', args })),
  ...[
    { scope: 'all' },
    { scope: 'nope' },
    { category: 'overlay' },
    { include_hidden: true, include_locked: true, include_absolute: true },
    { min_area: 0, min_ratio: 0, limit: 1 },
    { page: 'Two' },
    { page_id: '0:2' },
    { type: 'ELLIPSE' }
  ].map((args) => ({ op: 'rpc', command: 'analyze_overlaps', args }))
]
hand.push(rpcHand)

// The `query` command: pages by name and id, limits, and the evaluator's refusals.
hand.push([
  ...base('tools'),
  { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { name: 'Board', width: 100, height: 60 } },
  ...[
    { selector: '//FRAME' },
    { selector: '//RECTANGLE' },
    { selector: '//RECTANGLE', limit: 2 },
    { selector: '//TEXT', limit: 0 },
    { selector: '//RECTANGLE', page: 'Page 1' },
    { selector: '//RECTANGLE', page_id: '0:2' },
    { selector: '//RECTANGLE', page: 'Missing' },
    { selector: '//RECTANGLE', page_id: '0:1' },
    { selector: '//[' },
    { selector: '' },
    {}
  ].map((args) => ({ op: 'rpc', command: 'query', args })),
  { op: 'e11State' }
])

// RPC readers on a document with masks, independent corners, long text, and a formula variable.
hand.push([
  { op: 'editorCreate' },
  ...BASE_DOC,
  {
    op: 'createNode',
    type: 'RECTANGLE',
    parent: '0:2',
    overrides: {
      independentCorners: true,
      topLeftRadius: 2,
      topRightRadius: 4,
      bottomRightRadius: 2,
      bottomLeftRadius: 2,
      isMask: true,
      maskType: 'LUMINANCE',
      rotation: 15,
      opacity: 0.5,
      x: -3.5,
      y: 2.5,
      width: 10.49,
      height: 0.5
    }
  },
  {
    op: 'createNode',
    type: 'TEXT',
    parent: '0:2',
    overrides: { text: 'x'.repeat(250), fontFamily: 'Roboto', fontSize: 18, fontWeight: 700 }
  },
  {
    op: 'createNode',
    type: 'TEXT',
    parent: '0:2',
    overrides: { text: 'y'.repeat(199) + '😀', lineHeight: { unit: 'PERCENT', value: 150 } }
  },
  {
    op: 'createNode',
    type: 'BOOLEAN_OPERATION',
    parent: '0:2',
    overrides: { booleanOperation: 'SUBTRACT' }
  },
  {
    op: 'createNode',
    type: 'FRAME',
    parent: '0:2',
    overrides: {
      layoutMode: 'VERTICAL',
      itemSpacing: 8,
      counterAxisSpacing: 4,
      paddingTop: 8,
      paddingBottom: 16,
      strokes: [solid(1, 0, 0, 0.5)],
      effects: [
        {
          type: 'DROP_SHADOW',
          color: { r: 0, g: 0, b: 0, a: 0.5 },
          offset: { x: 1, y: 2 },
          radius: 4,
          spread: 0,
          visible: true,
          blendMode: 'NORMAL'
        }
      ]
    }
  },
  { op: 'bindVariable', nodeId: '0:16', field: 'strokes/0/color', variableId: 'v2' },
  { op: 'bindVariable', nodeId: '0:13', field: 'opacity', variableId: 'nope' },
  ...['0:14', '0:15', '0:16', '0:17', '0:18', '0:4'].map((id) => ({
    op: 'rpc',
    command: 'node',
    args: { id }
  })),
  { op: 'rpc', command: 'info' },
  { op: 'rpc', command: 'variables' },
  { op: 'rpc', command: 'analyze_colors', args: { similar: true, threshold: 100 } },
  { op: 'rpc', command: 'analyze_typography' },
  { op: 'rpc', command: 'analyze_spacing' },
  { op: 'editorSetActiveMode', collectionId: 'c1', modeId: 'm2' },
  { op: 'rpc', command: 'variables' },
  { op: 'rpc', command: 'analyze_colors' },
  { op: 'rpc', command: 'tokens' },
  { op: 'rpc', command: 'font-status' }
])

// The resource cache: budgets, eviction, recency, disposal and its failures.
const cache = (ops: Op[]) => hand.push([{ op: 'cacheSet', key: 'a', value: 'x' }, ...ops, { op: 'cacheState' }, { op: 'cacheLog' }])
cache([
  { op: 'cacheCreate', maxEntries: 2 },
  { op: 'cacheCreate', maxEntries: 2 },
  { op: 'cacheSet', key: 'a', value: 'x' },
  { op: 'cacheSet', key: 'b', value: 'y' },
  { op: 'cacheGet', key: 'a' },
  { op: 'cacheSet', key: 'c', value: 'z' },
  { op: 'cacheState' },
  { op: 'cachePeek', key: 'b' },
  { op: 'cacheGet', key: 'b' },
  { op: 'cacheHas', key: 'a' },
  { op: 'cacheSet', key: 'a', value: 'x2' },
  { op: 'cacheDelete', key: 'c' },
  { op: 'cacheDelete', key: 'c' },
  { op: 'cacheSet', key: 'd', value: 'w' },
  { op: 'cacheDeleteWhere', keys: ['a', 'd', 'q'] },
  { op: 'cacheSetMaxWeight', maxWeight: 1 }
])
for (const options of [
  {},
  { maxEntries: -1 },
  { maxEntries: 1.5 },
  { maxEntries: 0 },
  { maxWeight: 0 },
  { maxWeight: -2 },
  { maxEntries: { $num: 'Infinity' } },
  { maxEntries: { $num: 'Infinity' }, maxWeight: 5 },
  { maxEntries: 3, maxWeight: { $num: 'Infinity' } },
  // Above 2^53: the literal rounds to 2^53 as a JS number; parse the text so the intent is clear.
  { maxWeight: Number('9007199254740993') },
  { maxEntries: 'x' }
])
  cache([
    { op: 'cacheCreate', ...options },
    { op: 'cacheSet', key: 'a', value: 'x' },
    { op: 'cacheSet', key: 'b', value: 'y' },
    { op: 'cacheState' }
  ])
cache([
  { op: 'cacheCreate', maxWeight: 10, weighted: true, failDispose: ['b', 'c'] },
  { op: 'cacheSet', key: 'a', value: 'x', weight: 4 },
  { op: 'cacheSet', key: 'b', value: 'y', weight: 4 },
  { op: 'cacheSet', key: 'c', value: 'z', weight: 4 },
  { op: 'cacheState' },
  { op: 'cacheSet', key: 'd', value: 'w', weight: 11 },
  { op: 'cacheSet', key: 'e', value: 'v', weight: 0 },
  { op: 'cacheSet', key: 'f', value: 'u', weight: -1 },
  { op: 'cacheSet', key: 'g', value: 't', weight: 1.5 },
  { op: 'cacheSet', key: 'h', value: 's', weight: { $num: 'NaN' } },
  { op: 'cacheSet', key: 'c', value: 'z2', weight: 2 },
  { op: 'cacheDelete', key: 'b' },
  { op: 'cacheSetMaxWeight', maxWeight: 2 },
  { op: 'cacheSetMaxWeight', maxWeight: { $num: 'Infinity' } },
  { op: 'cacheSetMaxWeight', maxWeight: -1 },
  { op: 'cacheClear' },
  { op: 'cacheSet', key: 'a', value: 'x', weight: 3 },
  { op: 'cacheSet', key: 'b', value: 'y', weight: 3 },
  { op: 'cacheClear' }
])
cache([
  { op: 'cacheCreate', maxEntries: 3, weighted: true },
  { op: 'cacheSet', key: 'a', value: 'x', weight: 0 },
  { op: 'cacheSet', key: 'b', value: 'y', weight: 0 },
  { op: 'cacheGet', key: 'a' },
  { op: 'cacheSet', key: 'c', value: 'z', weight: 0 },
  { op: 'cacheSet', key: 'd', value: 'w', weight: 0 },
  { op: 'cacheDelete', key: 'c' },
  { op: 'cacheSet', key: 'e', value: 'v', weight: 0 },
  { op: 'cacheClear' },
  { op: 'cacheSetMaxWeight', maxWeight: 0 }
])

// Random cache scripts.
for (let i = 0; i < 60; i++) {
  const keys = ['a', 'b', 'c', 'd', 'e']
  const ops: Op[] = [
    {
      op: 'cacheCreate',
      maxEntries: random() < 0.3 ? undefined : Math.floor(random() * 5),
      maxWeight: random() < 0.5 ? undefined : Math.floor(random() * 12),
      weighted: random() < 0.5,
      failDispose: random() < 0.3 ? [pick(keys)] : []
    }
  ]
  for (let j = 0; j < 20; j++) {
    const key = pick(keys)
    const r = random()
    if (r < 0.4) ops.push({ op: 'cacheSet', key, value: `v${j}`, weight: Math.floor(random() * 6) })
    else if (r < 0.55) ops.push({ op: 'cacheGet', key })
    else if (r < 0.6) ops.push({ op: 'cachePeek', key })
    else if (r < 0.7) ops.push({ op: 'cacheDelete', key })
    else if (r < 0.75) ops.push({ op: 'cacheDeleteWhere', keys: [key, pick(keys)] })
    else if (r < 0.8) ops.push({ op: 'cacheClear' })
    else if (r < 0.85) ops.push({ op: 'cacheSetMaxWeight', maxWeight: Math.floor(random() * 10) })
    else ops.push({ op: 'cacheState' })
  }
  cache(ops)
}

// The phase timer: hand steps, then random sessions over the phase names that pick each colour.
const PHASES = ['frame', 'render:flush', 'render:recordPicture', 'render:x', 'layout:y', 'other', '']
hand.push([
  {
    op: 'phaseTimer',
    steps: ['begin:frame', 'end:frame', 'enable', 'end:frame', 'begin:frame', 'begin:frame',
      'end:frame', 'end:frame', 'begin:a:b', 'end:a:b', 'clear', 'begin:layout:y', 'disable',
      'end:layout:y', 'enable', 'end:layout:y', 'begin:', 'end:']
  },
  { op: 'phaseTimer', steps: [] },
  { op: 'phaseTimer' },
  { op: 'phaseTimer', steps: ['enable', 'Begin:x'] },
  { op: 'phaseTimer', steps: ['enable', 7] },
  { op: 'phaseTimer', steps: 'enable' }
])
for (let i = 0; i < 40; i++) {
  const steps: string[] = []
  for (let j = 0; j < 30; j++) {
    const r = random()
    if (r < 0.1) steps.push(pick(['enable', 'disable', 'clear']))
    else steps.push(`${random() < 0.5 ? 'begin' : 'end'}:${pick(PHASES)}`)
  }
  hand.push([{ op: 'phaseTimer', steps }])
}

// Cross-slice orders: undo across slices, a sync after a text edit, layout after a mode change.
hand.push([
  ...base('tools'),
  { op: 'select', ids: ['0:7'] },
  { op: 'editorCreateComponent' },
  { op: 'e11State' },
  { op: 'editorCreateInstance', componentId: '0:7' },
  { op: 'e11State' },
  { op: 'startTextEditing', id: '0:9' },
  { op: 'updateTextEditNode', id: '0:9', changes: { text: 'Changed' } },
  { op: 'commitTextEdit' },
  { op: 'flushComponentSync' },
  { op: 'e11State' },
  { op: 'editorUpdateNode', id: '0:3', changes: { itemSpacing: 24, paddingLeft: 12 } },
  { op: 'runLayoutForNode', id: '0:3' },
  { op: 'e11State' },
  { op: 'editorSetActiveMode', collectionId: 'c1', modeId: 'm2' },
  { op: 'e11State' },
  { op: 'toolRun', name: 'set_fill', args: { id: '0:13', color: '#00ff00' } },
  { op: 'e11State' },
  { op: 'switchPage', pageId: '0:2' },
  { op: 'duplicateSelected' },
  { op: 'e11State' },
  ...Array.from({ length: 8 }, () => [{ op: 'undoAction' }, { op: 'e11State' }]).flat(),
  ...Array.from({ length: 8 }, () => [{ op: 'redoAction' }, { op: 'e11State' }]).flat(),
  { op: 'rpc', command: 'info' },
  { op: 'rpc', command: 'tree' },
  { op: 'ioWriteDocument', format: 'pen' },
  { op: 'editorState' },
  { op: 'editorEvents' },
  { op: 'editorEventLog' }
])
hand.push([
  ...base('figma'),
  { op: 'select', ids: ['0:3'] },
  { op: 'wrapInAutoLayout' },
  { op: 'e11State' },
  { op: 'setLayoutMode', id: '0:7', mode: 'VERTICAL' },
  { op: 'e11State' },
  { op: 'editorUpdateVariableValue', id: 'w1', modeId: 'n1', value: 30 },
  { op: 'runLayoutForParents', ids: ['0:4'] },
  { op: 'e11State' },
  { op: 'editorAddMode', collectionId: 'c2', name: 'Wide' },
  { op: 'e11State' },
  { op: 'figmaCall', method: 'createRectangle' },
  { op: 'e11State' },
  { op: 'select', ids: ['0:4', '0:6'] },
  { op: 'groupSelected' },
  { op: 'e11State' },
  { op: 'deleteSelected' },
  { op: 'e11State' },
  { op: 'undoAction' },
  { op: 'undoAction' },
  { op: 'e11State' },
  { op: 'redoAction' },
  { op: 'e11State' },
  { op: 'addPage', name: 'Two' },
  { op: 'switchToNextPage' },
  { op: 'e11State' },
  { op: 'rpc', command: 'pages' },
  { op: 'rpc', command: 'analyze_spacing' },
  { op: 'editorEvents' },
  { op: 'editorEventLog' }
])

// A `.pen` document with variables minted ids through the process-wide minter on both sides: the
// reader's variable and mode ids, and the fresh graph's root and page. The driver must pin the
// minter itself (`e11.ts`), or a recording made without the ids loader holds a random session.
const PEN_WITH_VARIABLE = JSON.stringify({
  version: '2.21',
  themes: { mode: ['light', 'dark'] },
  variables: { thin: { type: 'number', value: [{ value: 300, theme: { mode: 'dark' } }] } },
  children: [
    {
      id: 'icon',
      type: 'icon',
      library: 'Material Symbols Rounded',
      icon: 'home',
      width: 96,
      height: 30,
      fill: '#CC0000',
      weight: '$thin'
    }
  ]
})
hand.push([
  ...base('tools'),
  { op: 'ioReadDocument', name: 'vars.pen', data: PEN_WITH_VARIABLE },
  { op: 'e11State' },
  { op: 'e11State', full: true },
  { op: 'ioReadPenFresh', name: 'vars.pen', data: PEN_WITH_VARIABLE },
  { op: 'e11State' }
])

// ── the capture session (`profiler/frame/capture.ts`, `profiler/capture-session.ts`) ──
// The driver clocks the stack by hand (`now` on each op), so `performance.now()` is not read.

hand.push([
  { op: 'captureReset', frameStart: 0 },
  { op: 'captureBegin', nodeId: '1:2', name: 'Frame', type: 'FRAME', culled: false, now: 10 },
  { op: 'captureEnd', drawCalls: 3, now: 25 },
  { op: 'captureState' }
])
hand.push([
  { op: 'captureReset', frameStart: 100 },
  { op: 'captureBegin', nodeId: '1:2', name: 'Page', type: 'FRAME', now: 110 },
  { op: 'captureBegin', nodeId: '1:3', name: 'Icon', type: 'FRAME', culled: true, now: 112 },
  { op: 'captureEnd', drawCalls: 1, now: 120 },
  { op: 'captureBegin', nodeId: '1:4', name: 'Text', type: 'TEXT', now: 122 },
  { op: 'captureEnd', drawCalls: 2, now: 130 },
  { op: 'captureEnd', drawCalls: 5, now: 140 },
  { op: 'captureState' }
])
hand.push([
  { op: 'captureReset', frameStart: 0 },
  { op: 'captureEnd', drawCalls: 2, now: 5 },
  { op: 'captureState' },
  { op: 'captureEnd', drawCalls: 1, now: 9 },
  { op: 'captureState' }
])
hand.push([
  { op: 'captureReset', frameStart: 0 },
  { op: 'captureBegin', nodeId: '1:2', name: 'Frame', type: 'FRAME', now: 1 },
  { op: 'captureEnd', drawCalls: 1, now: 2 },
  { op: 'captureReset', frameStart: 50 },
  { op: 'captureBegin', nodeId: '1:3', name: 'Next', type: 'FRAME', now: 51 },
  { op: 'captureEnd', drawCalls: 1, now: 60 },
  { op: 'captureState' }
])
hand.push([
  { op: 'captureReset', frameStart: 10 },
  { op: 'captureBegin', nodeId: '1:2', name: 'Frame', type: 'FRAME', now: 20 },
  { op: 'captureEnd', drawCalls: 3, now: 30 },
  {
    op: 'frameCapture',
    now: 40,
    gpuTimeMs: 7,
    stats: {
      cpuTime: 12,
      totalNodes: 5,
      culledNodes: 1,
      drawCalls: 4,
      scenePictureCacheHit: false,
      scenePictureMode: 'record',
      scenePictureMissReason: 'dirty',
      scenePictureDrawTime: 2,
      scenePictureRecordTime: 3,
      flushTime: 1
    }
  }
])
hand.push([{ op: 'captureState' }])
hand.push([{ op: 'captureEnd', drawCalls: 1, now: 2 }])

// ── `info` with the reader diagnostics the driver registers (`registerReaderSession`) ──
// Owner lookup, the stale-target filter and the reason rules of `readerDiagnosticComponents`.

hand.push([
  { op: 'editorCreate' },
  {
    op: 'createNode',
    type: 'COMPONENT',
    parent: '0:1',
    overrides: { name: 'Button', x: 0, y: 0, width: 40, height: 20 }
  },
  {
    op: 'readerSession',
    diagnostics: [
      { kind: 'image', diagnostic: {} },
      {
        kind: 'property',
        diagnostic: {
          mainComponentId: '0:2',
          reason: 'missing-target',
          path: [{ sessionID: 9, localID: 9 }]
        }
      },
      {
        kind: 'property',
        diagnostic: { componentId: '0:2', reason: 'ambiguous-target', targetAbsent: true }
      },
      {
        kind: 'property',
        diagnostic: { mainComponentId: '7:7', reason: 'missing-target', path: [] }
      },
      {
        kind: 'property',
        diagnostic: {
          mainComponentId: '0:2',
          reason: 'missing-target',
          path: [{ sessionID: 0, localID: 2 }]
        }
      }
    ]
  },
  { op: 'rpc', command: 'info' }
])
hand.push([
  { op: 'editorCreate' },
  {
    op: 'createNode',
    type: 'FRAME',
    parent: '0:1',
    overrides: { name: 'Page', x: 0, y: 0, width: 100, height: 100 }
  },
  { op: 'rpc', command: 'info' }
])

// `rpc info` with a malformed property diagnostic (the WEB25 held-out input): TS
// `readerDiagnostics` reads `diagnostic.reason` unguarded and throws for a missing or `null`
// `diagnostic`, tolerates a non-object one, and reads `path.length` after `missing-target`.
// `readerDiagnosticComponents` reads `.reason` on every entry, non-property ones included.
const malformedDiagnostic = (diagnostic: unknown): Op[] => [
  { op: 'héllo wörld' },
  {
    op: 'createNode',
    type: 'COMPONENT',
    parent: '0:1',
    overrides: { name: 'Button', x: 0, y: 0, width: 40, height: 20 }
  },
  {
    op: 'readerSession',
    diagnostics: [
      { kind: 'image', diagnostic: {} },
      {
        kind: 'property',
        diagnostic: {
          mainComponentId: '0:2',
          reason: 'missing-target',
          path: [{ sessionID: 9, localID: 9 }]
        }
      },
      diagnostic,
      {
        kind: 'property',
        diagnostic: { mainComponentId: '7:7', reason: 'missing-target', path: [] }
      },
      {
        kind: 'property',
        diagnostic: {
          mainComponentId: '0:2',
          reason: 'missing-target',
          path: [{ sessionID: 0, localID: 2 }]
        }
      }
    ]
  },
  { op: 'rpc', command: 'info' }
]
const malformed: Op[][] = [
  // The held-out perturbation itself: the `diagnostic` key renamed.
  malformedDiagnostic({
    kind: 'property',
    d0agnostic: { componentId: '0:2', reason: 'ambiguous-target', targetAbsent: true }
  }),
  malformedDiagnostic({ kind: 'property' }),
  malformedDiagnostic({ kind: 'property', diagnostic: null }),
  malformedDiagnostic({ kind: 'property', diagnostic: 'not-an-object' }),
  malformedDiagnostic({ kind: 'image' }),
  malformedDiagnostic({
    kind: 'property',
    diagnostic: { mainComponentId: '0:2', reason: 'missing-target' }
  }),
  // A non-array `path` on a non-property entry: `diagnostic.path?.some` is not a function.
  malformedDiagnostic({ kind: 'image', diagnostic: { path: 'x' } }),
  malformedDiagnostic({ kind: 'image', diagnostic: { path: 5 } }),
  malformedDiagnostic({ kind: 'image', diagnostic: { path: { length: 0 } } }),
  // `targetAbsent: true` short-circuits before reading the path.
  malformedDiagnostic({ kind: 'image', diagnostic: { targetAbsent: true, path: 'x' } }),
  // A property entry whose object path has `length: 0` passes `readerDiagnostics` and then
  // throws in `readerDiagnosticComponents`; a nonzero length reaches `.every`.
  malformedDiagnostic({
    kind: 'property',
    diagnostic: { mainComponentId: '0:2', reason: 'missing-target', path: { length: 0 } }
  }),
  malformedDiagnostic({
    kind: 'property',
    diagnostic: { mainComponentId: '0:2', reason: 'missing-target', path: { length: 2 } }
  }),
  // Diagnostic counts sort kinds with `localeCompare`: a non-ASCII kind orders by ICU.
  malformedDiagnostic({ kind: '😀日本語のテキスト', diagnostic: {} })
]

const lines: string[] = []
const push = (script: Op[]) => lines.push(JSON.stringify({ fn: FN, args: [JSON.stringify(script)] }))
for (const script of hand) push(script)
for (let i = 0; i < count; i++) push(mixed(i))
for (const script of malformed) push(script)
writeFileSync(join(here, 'inputs.jsonl'), `${lines.join('\n')}\n`)
console.log(`wrote ${lines.length} scripts`)
