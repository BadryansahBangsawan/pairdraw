/**
 * Records what the TypeScript read commands (`packages/core/src/rpc/`) answer, for `replay.rs`:
 * each graph is built here and in Rust from the same operations (`rust/parity/scene-graph`) or
 * read from the same `.fig` file, and every command's answer is kept as `JSON.stringify` writes
 * it, or its error's message.
 *
 * Node, whose V8 words the errors as the app's Chromium does, with the loaders of the core gates.
 * `PAIRDRAW_ROOT` names a checkout with `node_modules` when this one has none:
 *
 *     node --import=$(sh rust/parity/node-tools.sh) --import=$PWD/rust/parity/raw/load.mjs \
 *       --conditions=bun rust/shared/core-rpc/tests/record.ts
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { gzipSync } from 'node:zlib'

const HERE = import.meta.dirname
const ROOT = process.env.PAIRDRAW_ROOT ?? resolve(HERE, '../../../..')
const load = (path: string) => import(join(ROOT, path))

const { executeRPCCommand } = await load('packages/core/src/rpc/index.ts')
const { handleRPCFallback } = await load('src/app/automation/bridge/rpc-handler.ts')
const { runGraphScriptWith } = await load('rust/parity/scene-graph/core.ts')
const { variableOps } = await load('rust/parity/scene-graph/variables.ts')
const { instanceOps } = await load('rust/parity/scene-graph/instances.ts')
const { fontManager } = await load('packages/core/src/text/font/manager.ts')
const { readFontReadiness } = await load('packages/core/src/text/font/readiness.ts')
const { parseFigFile } = await load('packages/core/src/io/formats/fig/read.ts')
const { readerDiagnostics, registerReaderSession } = await load(
  'packages/core/src/kiwi/fig/session/document-state.ts'
)

fontManager.setOnlineFontProviders({})
fontManager.setWebFontFetch(null)

type Args = unknown
type Case = [command: string, args: Args]

const solid = (r: number, g: number, b: number, a = 1, more = {}) => ({
  type: 'SOLID',
  color: { r, g, b, a },
  opacity: 1,
  visible: true,
  ...more
})
const stroke = (r: number, g: number, b: number, more = {}) => ({
  type: 'SOLID',
  color: { r, g, b, a: 1 },
  weight: 1,
  opacity: 1,
  visible: true,
  align: 'INSIDE',
  ...more
})
const shadow = (r: number, g: number, b: number, more = {}) => ({
  type: 'DROP_SHADOW',
  color: { r, g, b, a: 0.25 },
  offset: { x: 0, y: 4 },
  radius: 8,
  spread: 0,
  visible: true,
  ...more
})
const node = (id: string, type: string, parent: string, overrides: object = {}) => ({
  op: 'createNodeWithId',
  id,
  type,
  parent,
  overrides
})
const variable = (
  id: string,
  name: string,
  type: string,
  collectionId: string,
  valuesByMode: object
) => ({
  op: 'addVariable',
  variable: { id, name, type, collectionId, valuesByMode, description: '', hiddenFromPublishing: false }
})
const collection = (id: string, name: string, modes: [string, string][]) => ({
  op: 'addCollection',
  collection: {
    id,
    name,
    modes: modes.map(([modeId, modeName]) => ({ modeId, name: modeName })),
    defaultModeId: modes[0][0],
    variableIds: []
  }
})

// The page a fresh script graph starts with is 0:2.
const DESIGN = [
  { op: 'updateNode', id: '0:2', changes: { name: '10' } },
  { op: 'addPage', name: '2' },
  { op: 'addPage', name: 'Same' },
  { op: 'addPage', name: 'Same' },
  { op: 'addPage', name: '' },
  { op: 'addPage', name: '__proto__' },
  { op: 'addPage', name: 'Página "ñ" 日本' },
  collection('c1', 'Theme', [
    ['m1', 'Light'],
    ['m2', 'Dark']
  ]),
  collection('c2', 'Größe', [['n1', 'Default']]),
  collection('c3', 'Empty', [['e1', 'Default']]),
  variable('v1', 'space/md', 'FLOAT', 'c2', { n1: 12.5 }),
  variable('v2', 'color/brand', 'COLOR', 'c1', {
    m1: { r: 0.2, g: 0.4, b: 1, a: 1 },
    m2: { r: 0.9, g: 0.1, b: 0.1, a: 0.5 }
  }),
  variable('v3', 'color/link', 'COLOR', 'c1', { m1: { aliasId: 'v2' }, m2: { aliasId: 'gone' } }),
  variable('v4', 'copy/hello', 'STRING', 'c1', { m1: 'Héllo "you"\n', m2: '' }),
  variable('v5', 'flag/on', 'BOOLEAN', 'c1', { m1: true, m2: false }),
  variable('v6', 'space/double', 'FLOAT', 'c2', {
    n1: { expression: 'FORMULA', type: 'FLOAT', value: { operator: 'multiply', operands: [{ aliasId: 'v1' }, 2] } }
  }),
  variable('v7', 'space/broken', 'FLOAT', 'c2', {
    n1: { expression: 'FORMULA', type: 'FLOAT', value: { operator: 'add', operands: [{ aliasId: 'gone' }, 2] } }
  }),
  variable('v8', 'color/soft', 'COLOR', 'c1', {
    m1: { expression: 'COMPOSE_COLOR', color: { aliasId: 'v2' }, opacity: 0.4 },
    m2: { r: 0, g: 0, b: 0, a: 1 }
  }),
  variable('v9', 'space/lost', 'FLOAT', 'c2', { other: 3 }),
  variable('v10', 'space/huge', 'FLOAT', 'c2', { n1: 1e21 }),
  variable('v11', 'space/tiny', 'FLOAT', 'c2', { n1: 1.5e-7 }),
  variable('v12', 'space/minus zero', 'FLOAT', 'c2', { n1: { $num: '-0' } }),
  node('1:1', 'FRAME', '0:2', {
    name: 'Header',
    x: -0.4,
    y: 10.5,
    width: 320.5,
    height: 100.49,
    layoutMode: 'HORIZONTAL',
    itemSpacing: 12,
    counterAxisSpacing: 8,
    paddingTop: 16,
    paddingRight: 16,
    paddingBottom: 8,
    paddingLeft: 0.5,
    fills: [
      solid(1, 1, 1),
      {
        visible: true,
        type: 'GRADIENT_LINEAR',
        color: { r: 0, g: 0, b: 0, a: 1 },
        opacity: 0.5,
        gradientStops: [
          { color: { r: 1, g: 0, b: 0, a: 1 }, position: 0 },
          { position: 1, color: { r: 0, g: 0, b: 1, a: 1 } }
        ],
        gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
      }
    ],
    strokes: [stroke(0.8, 0.8, 0.8), stroke(0.1, 0.8, 0.8, { visible: false })],
    effects: [shadow(0, 0, 0), shadow(1, 0, 1, { visible: false })],
    cornerRadius: 8
  }),
  node('1:2', 'TEXT', '1:1', {
    name: 'Title',
    text: 'Hello',
    fontFamily: 'Inter',
    fontSize: 24,
    fontWeight: 700,
    width: 100,
    height: 30,
    fills: [solid(0.2, 0.4, 1)]
  }),
  node('1:3', 'TEXT', '1:1', {
    name: 'title two',
    text: 'x'.repeat(201),
    fontFamily: 'Roboto',
    fontSize: 14.5,
    lineHeight: { value: 20, unit: 'PIXELS' },
    width: 300,
    height: 60,
    x: 40,
    fills: [solid(0.21, 0.4, 1)]
  }),
  node('1:4', 'TEXT', '1:1', {
    name: 'exact',
    text: 'é'.repeat(200),
    fontFamily: 'Roboto',
    fontSize: 14.5,
    lineHeight: { value: 150, unit: 'PERCENT' },
    fills: [solid(0.2, 0.41, 1)]
  }),
  node('1:5', 'TEXT', '1:1', { name: '', text: '', fontFamily: '' }),
  node('2:1', 'COMPONENT_SET', '0:2', { name: 'Button', x: 500, width: 260, height: 90 }),
  node('2:2', 'COMPONENT', '2:1', { name: 'State=Default', width: 120, height: 40 }),
  node('2:3', 'TEXT', '2:2', { name: 'Label', text: 'Go', fontFamily: 'Inter', width: 20, height: 20 }),
  node('2:4', 'COMPONENT', '2:1', { name: 'State=Hover', x: 130, width: 120, height: 40 }),
  node('2:5', 'TEXT', '2:4', { name: 'Label', text: 'Go', fontFamily: 'Inter', width: 20, height: 20 }),
  { op: 'createInstance', componentId: '2:2', parent: '0:2', overrides: { name: 'Button copy', x: 500, y: 200 } },
  node('3:1', 'RECTANGLE', '0:2', {
    name: 'Corners',
    x: 10,
    y: 20,
    width: 120,
    height: 80,
    rotation: 15.25,
    independentCorners: true,
    topLeftRadius: 1,
    topRightRadius: 2,
    bottomRightRadius: 3,
    bottomLeftRadius: 4,
    opacity: 0.333,
    locked: true,
    fills: [solid(1, 1, 1, 0.5, { opacity: 0.25 }), solid(1, 0, 0, 1, { visible: false })],
    strokes: [stroke(1, 0, 0, { weight: 2.5, align: 'CENTER', dashPattern: [4, 2] })]
  }),
  node('3:2', 'ROUNDED_RECTANGLE', '0:2', {
    name: 'Even corners',
    x: 60,
    y: 40,
    width: 120,
    height: 80,
    independentCorners: true,
    topLeftRadius: 6,
    topRightRadius: 6,
    bottomRightRadius: 6,
    bottomLeftRadius: 6,
    blendMode: 'MULTIPLY',
    fills: [solid(0.95, 0.96, 0.97)],
    isMask: true,
    maskType: 'LUMINANCE'
  }),
  node('3:3', 'BOOLEAN_OPERATION', '0:2', { name: 'Cut', booleanOperation: 'SUBTRACT', width: 90, height: 90, x: 1000 }),
  node('3:4', 'ELLIPSE', '3:3', { name: 'dot', width: 50, height: 50, visible: false }),
  node('4:1', 'FRAME', '0:3', { name: 'Card', width: 200, height: 122 }),
  node('4:2', 'RECTANGLE', '4:1', { name: 'over', x: 150, y: 10, width: 100, height: 40, fills: [solid(0, 0, 0)] }),
  node('4:3', 'FRAME', '0:3', { name: 'Card', x: 300, width: 204, height: 118 }),
  node('4:4', 'RECTANGLE', '4:3', { name: 'img', width: 100, height: 40, layoutPositioning: 'ABSOLUTE' }),
  node('4:5', 'FRAME', '0:3', { name: '0', x: 280, y: 5, width: 96, height: 104, layoutMode: 'VERTICAL', itemSpacing: 12 }),
  node('4:6', 'FRAME', '4:5', { name: 'nested', width: 40, height: 40, layoutMode: 'GRID', itemSpacing: -4, paddingTop: 16 }),
  node('4:7', 'SECTION', '0:3', { name: 'Section', y: 300, width: 40, height: 40 }),
  node('4:8', 'LINE', '4:7', { name: 'line', width: 30, height: 0 }),
  node('5:1', 'FRAME', '0:4', { name: 'on the first Same', width: 50, height: 50 }),
  node('5:2', 'FRAME', '0:5', { name: 'on the second Same', width: 50, height: 50 }),
  node('5:3', 'FRAME', '0:6', { name: 'on the page without a name', width: 50, height: 50 }),
  node('5:4', 'FRAME', '0:7', { name: 'on __proto__', width: 50, height: 50 }),
  node('5:5', 'FRAME', '0:8', { name: 'İstanbul ß', width: 50, height: 50 }),
  { op: 'bindVariable', nodeId: '1:1', field: 'itemSpacing', variableId: 'v1' },
  { op: 'bindVariable', nodeId: '1:2', field: 'fills/0/color', variableId: 'v3' },
  { op: 'updateNode', id: '3:1', changes: { boundVariables: { opacity: 'gone', '7': 'v1', 'fills/0/color': 'v2', '3': 'v5' } } }
]

const NAMES = [
  'info',
  'font-status',
  'pages',
  'tree',
  'find',
  'query',
  'node',
  'variables',
  'tokens',
  'analyze_colors',
  'analyze_typography',
  'analyze_spacing',
  'analyze_clusters',
  'analyze_overlaps'
]

/** Values of every JSON type, for an argument that should have another. */
const ODD: unknown[] = [null, '', ' ', '0', '2', '1e1', 'x', 0, 1, 2.5, -1, true, false, [], [1], ['0:2'], {}, { a: 1 }, 1e21]

const KEYS: Record<string, string[]> = {
  tree: ['page', 'page_id', 'depth'],
  find: ['page', 'page_id', 'name', 'type', 'limit'],
  node: ['id'],
  query: ['page', 'page_id', 'selector', 'limit'],
  variables: ['collection', 'type'],
  tokens: ['format', 'collection', 'type'],
  analyze_colors: ['threshold', 'similar'],
  analyze_clusters: ['limit', 'minSize', 'minCount'],
  analyze_overlaps: [
    'scope', 'category', 'severity', 'min_area', 'min_ratio', 'include_hidden', 'include_locked',
    'include_absolute', 'limit', 'page', 'page_id', 'type'
  ]
}

/** Every argument of every command with a value of every type. */
function oddCases(): Case[] {
  const cases: Case[] = []
  for (const [command, keys] of Object.entries(KEYS)) {
    for (const key of keys) {
      for (const value of ODD) {
        const args: Record<string, unknown> = { [key]: value }
        if (command === 'query' && key !== 'selector') args.selector = '//FRAME'
        if (command === 'analyze_colors' && key === 'threshold') args.similar = true
        cases.push([command, args])
      }
    }
    for (const args of [null, 5, 'x', [], [1]]) cases.push([command, args])
  }
  // Which argument is refused first.
  cases.push(
    ['find', { name: 1, type: 1, page: 1 }],
    ['find', { type: 1, page_id: 1 }],
    ['variables', { type: 1, collection: 1 }],
    ['tokens', { format: 1, type: 1, collection: 1 }],
    ['tokens', { type: 1, collection: 1 }],
    ['tokens', { format: 'dtcg', type: 1, collection: 1 }],
    ['analyze_overlaps', { scope: 1, category: 1, severity: 1, page: 1, page_id: 1, type: 1 }],
    ['analyze_overlaps', { category: 1, severity: 1, page: 1 }],
    ['analyze_overlaps', { severity: 1, page: 1 }],
    ['analyze_overlaps', { page: 1, page_id: 1 }],
    ['analyze_overlaps', { page: 'missing', type: 1 }],
    ['analyze_overlaps', { page: ' 2 ', type: 1 }],
    ['analyze_overlaps', { page_id: 'missing', type: 1 }],
    ['query', { selector: 5, page: 'missing' }]
  )
  return cases
}

const DESIGN_CASES: Case[] = [
  ...NAMES.map((name): Case => [name, name === 'query' ? { selector: '//*' } : {}]),
  ['unknown', {}],
  ['Tree', {}],
  ['info', { page: 5 }],
  ...['0:2', '0:3', '0:4', '0:6', '0:99', '1:1', ''].map((page_id): Case => ['tree', { page_id }]),
  ...['10', '2', 'Same', '__proto__', 'Página "ñ" 日本', 'missing "x"', 'same'].map(
    (page): Case => ['tree', { page }]
  ),
  ['tree', { page: '2', page_id: '0:4' }],
  ['tree', { page: '2', page_id: '' }],
  ...[0, 1, 2, -1, 0.5, 100].map((depth): Case => ['tree', { depth }]),
  ['find', { name: 'title' }],
  ['find', { name: 'TITLE', type: 'text' }],
  ['find', { name: 'i̇stanbul' }],
  ['find', { name: 'SS' }],
  ['find', { type: 'rectangle' }],
  ['find', { type: 'ROUNDED_RECTANGLE' }],
  ['find', { type: 'canvas' }],
  ['find', { page: 'Same' }],
  ['find', { page_id: '0:5' }],
  ['find', { page: 'missing' }],
  ...[0, 1, 3, -2, 0.5].map((limit): Case => ['find', { limit }]),
  ...[
    '//FRAME', '//TEXT[@name="Title"]', '//*[@cornerRadius > 0]', '//*[@fontSize > 14]/..', '/CANVAS',
    '//FRAME[', '', '//*/@name', 'count(//*)', '//RECTANGLE | //ELLIPSE', '//*[@lineHeight=20]',
    '//*[contains(@name, "card")]', '//*[@visible="false"]', '//*[@locked="true"]', '//TEXT[1]',
    '//*[unknown()]', '//FRAME[last()]', '$x'
  ].map((selector): Case => ['query', { selector }]),
  ['query', { selector: '//FRAME', page: 'Same' }],
  ['query', { selector: '//FRAME', page_id: '0:4' }],
  ['query', { selector: '//FRAME', page_id: '0:5' }],
  ['query', { selector: '//FRAME', page_id: '0:6' }],
  ['query', { selector: '//FRAME', page_id: '1:1' }],
  ['query', { selector: '//FRAME', page_id: '0:99' }],
  ['query', { selector: '//FRAME', page: 'missing' }],
  ['query', { selector: '//[', page: 'missing' }],
  ...[0, 1, 2, -1, 1.5].map((limit): Case => ['query', { selector: '//*', limit }]),
  ...['0:1', '0:2', '1:1', '1:2', '1:3', '1:4', '1:5', '2:1', '2:2', '2:3', '3:1', '3:2', '3:3', '3:4', '4:4', '4:6', '9:9', '', 'x "y"'].map(
    (id): Case => ['node', { id }]
  ),
  ...['COLOR', 'float', 'String', 'boolean', 'nope'].flatMap((type): Case[] => [
    ['variables', { type }],
    ['tokens', { type }]
  ]),
  ...['theme', 'GRÖSSE', 'größe', 'e', 'nope'].flatMap((name): Case[] => [
    ['variables', { collection: name }],
    ['tokens', { collection: name }]
  ]),
  ['variables', { collection: 'theme', type: 'color' }],
  ...['css', 'tailwind', 'dtcg', 'CSS', 'scss'].map((format): Case => ['tokens', { format }]),
  ['tokens', { format: 'tailwind', collection: 'theme', type: 'color' }],
  ['analyze_colors', { similar: true }],
  ...[0, 5, 50, 500, -1].map((threshold): Case => ['analyze_colors', { similar: true, threshold }]),
  ['analyze_clusters', { minSize: 0, minCount: 1 }],
  ['analyze_clusters', { minCount: 1, limit: 1 }],
  ['analyze_clusters', { minCount: 1, limit: -1 }],
  ['analyze_clusters', { minCount: 1, limit: 1.9 }],
  ['analyze_clusters', { minSize: 150, minCount: 1 }],
  ...['all', 'same-parent', 'cross-parent', 'top-level', ' Inside-Parent ', 'nope'].map(
    (scope): Case => ['analyze_overlaps', { scope, page: '2' }]
  ),
  ['analyze_overlaps', { page_id: '0:3', include_absolute: true, include_hidden: true, include_locked: true }],
  ['analyze_overlaps', { include_hidden: true }],
  ['analyze_overlaps', { include_locked: true }],
  ['analyze_overlaps', { category: 'parent-overflow, overlay' }],
  ['analyze_overlaps', { severity: 'major' }],
  ['analyze_overlaps', { min_area: 500, min_ratio: 0.1 }],
  ['analyze_overlaps', { type: 'frame,text' }],
  ['analyze_overlaps', { limit: 1 }],
  ['analyze_overlaps', { page: 'missing' }],
  ['analyze_overlaps', { page_id: 'missing' }]
]

// Variables gone and pages gone.
const DELETED = [
  collection('c1', 'Theme', [['m1', 'Light']]),
  variable('v1', 'a', 'FLOAT', 'c1', { m1: 1 }),
  { op: 'removeVariable', id: 'v1' },
  { op: 'deleteNode', id: '0:2' }
]

// A formula whose operator this version does not know.
const UNKNOWN_OPERATOR = [
  collection('c1', 'Theme', [['m1', 'Light']]),
  variable('v1', 'a', 'FLOAT', 'c1', {
    m1: { expression: 'FORMULA', type: 'FLOAT', value: { operator: 'cube', operands: [1, 2] } }
  })
]

/** Reader diagnostics of every kind and reason, some naming layers of the script's graph. */
const LIBRARY = [
  node('1:1', 'COMPONENT_SET', '0:2', { name: 'Set', sourceLibraryKey: 'lib' }),
  node('1:2', 'COMPONENT', '1:1', { name: 'Kind=A' }),
  node('1:3', 'COMPONENT', '0:2', { name: 'alone' }),
  node('1:4', 'COMPONENT', '0:2', { name: 'Zebra' })
]
const guid = (sessionID: number, localID: number) => ({ sessionID, localID })
const property = (mainComponentId: string | null, reason: string, path: object[]) => ({
  kind: 'property',
  diagnostic: { instanceId: '9:9', mainComponentId, reason, path }
})
const DIAGNOSTICS = [
  property('1:2', 'missing-target', [guid(7, 7)]),
  property('1:2', 'missing-target', [guid(1, 2)]),
  property('1:3', 'ambiguous-target', [guid(1, 1)]),
  property('1:3', 'missing-target', [guid(7, 7)]),
  property('1:4', 'missing-target', []),
  property('8:8', 'missing-target', [guid(7, 7)]),
  property(null, 'missing-target', [guid(7, 7)]),
  { kind: 'assignment', diagnostic: { componentId: '1:2', reason: 'missing-target', targetAbsent: true } },
  { kind: 'component', diagnostic: { instanceId: '9:9', componentId: '8:9' } },
  { kind: 'binding', diagnostic: { nodeId: '1:1' } }
]

interface Source {
  name: string
  script?: object[]
  fig?: string
  /** Every page of the file, not the first alone. */
  all?: boolean
  diagnostics?: object[]
  cases: Case[] | ((graph: Graph) => Case[])
}

interface Graph {
  nodes: Map<string, { id: string; type: string; name: string }>
  getPages(): { id: string; name: string }[]
}

/** The commands on a file: the wide reads, and `node` on layers spread over it. */
function figCases(graph: Graph): Case[] {
  const nodes = [...graph.nodes.values()]
  const step = Math.max(1, Math.floor(nodes.length / 60))
  return [
    ...NAMES.filter((name) => name !== 'node' && name !== 'query' && name !== 'tree').map(
      (name): Case => [name, {}]
    ),
    ...graph.getPages().flatMap((page): Case[] => [
      ['tree', { page_id: page.id, depth: 2 }],
      ['analyze_overlaps', { page: page.name, limit: 8 }]
    ]),
    ['find', { type: 'text', limit: 40 }],
    ['find', { name: 'a', limit: 40 }],
    ['query', { selector: '//TEXT[@fontSize > 14]', limit: 40 }],
    ['query', { selector: '//INSTANCE/*', limit: 40 }],
    ['analyze_colors', { similar: true }],
    ['tokens', { format: 'tailwind' }],
    ['tokens', { format: 'dtcg' }],
    ...nodes.filter((_, index) => index % step === 0).map((item): Case => ['node', { id: item.id }])
  ]
}

const FILES = [
  'gold-preview',
  'design-system',
  'component-pages',
  'slots',
  'variable-override-precedence',
  'ref4-variants',
  'ref4-prototype',
  'fixr-features',
  'fixr-bidi',
  'pencil-memory'
]

const SOURCES: Source[] = [
  { name: 'design', script: DESIGN, cases: [...DESIGN_CASES, ...oddCases()] },
  {
    name: 'fresh',
    script: [],
    cases: NAMES.map((name): Case => [name, name === 'query' ? { selector: '//*' } : {}])
  },
  {
    name: 'no pages',
    script: DELETED,
    cases: [
      ...NAMES.map((name): Case => [name, name === 'query' ? { selector: '//[' } : {}]),
      ['tree', { page: 'x' }],
      ['tree', { page: 0 }],
      ['tree', { page: false }],
      ['tree', { page_id: 'x' }],
      ['analyze_overlaps', { type: 1 }]
    ]
  },
  {
    name: 'unknown operator',
    script: UNKNOWN_OPERATOR,
    cases: [['variables', {}], ...['css', 'tailwind', 'dtcg'].map((format): Case => ['tokens', { format }])]
  },
  { name: 'diagnostics', script: LIBRARY, diagnostics: DIAGNOSTICS, cases: [['info', {}]] },
  ...FILES.flatMap((name): Source[] => [
    { name, fig: `${name}.fig`, cases: figCases },
    { name: `${name}, every page`, fig: `${name}.fig`, all: true, cases: figCases }
  ])
]

function scriptGraph(script: object[]): Graph {
  let graph: Graph | undefined
  const out = JSON.parse(
    runGraphScriptWith(JSON.stringify([...script, { op: 'take' }]), (name: string, op: object, run: { graph: Graph }) => {
      if (name === 'take') {
        graph = run.graph
        return 'null'
      }
      return variableOps(name, op, run) ?? instanceOps(name, op, run)
    })
  )
  const failed = (out.results as object[]).flatMap((result, index) =>
    'error' in result ? [`${JSON.stringify(script[index])}: ${JSON.stringify(result)}`] : []
  )
  if (!graph || failed.length > 0) throw new Error(failed.join('\n'))
  return graph
}

async function figGraph(source: Source): Promise<Graph> {
  const bytes = readFileSync(join(ROOT, 'rust/parity/fixtures', source.fig ?? ''))
  const buffer = new Uint8Array(bytes).buffer
  return parseFigFile(buffer, { populate: source.all ? 'all' : 'first-page' })
}

async function answer(graph: Graph, command: string, args: Args): Promise<object> {
  let late = false
  try {
    // `handleRPCFallback` passes `args ?? {}`.
    const result = executeRPCCommand(graph, command, args ?? {})
    late = result instanceof Promise
    // What the app sends, which writes a promise it did not await.
    const reply = await handleRPCFallback({ store: { graph } }, command, args)
    void Promise.resolve(reply.result).catch(() => undefined)
    const sent = JSON.stringify(reply)
    const ok = JSON.stringify(await result)
    if (sent !== (late ? '{"ok":true,"result":{}}' : `{"ok":true,"result":${ok}}`))
      throw new Error(`the app answers ${command} with ${sent}`)
    return { ok, late }
  } catch (error) {
    return { error: (error as Error).message, late }
  }
}

/** A font manager that has only these faces, for `font-status` in an app. */
const FACES: Record<string, string> = { 'Inter|Regular': 'bundled', 'Roboto|Bold': 'local' }
const manager = {
  loadedFontSource: (family: string, style: string) => FACES[`${family}|${style}`] ?? null,
  isLoaded: (family: string) => Object.keys(FACES).some((face) => face.startsWith(`${family}|`)),
  unavailableReason: (family: string) => (family === 'Roboto' ? 'not-found' : null)
}

const graphs: object[] = []
let count = 0
for (const source of SOURCES) {
  const graph = source.script ? scriptGraph(source.script) : await figGraph(source)
  if (source.diagnostics)
    registerReaderSession(new ArrayBuffer(0), { graph, pages: [], loadedPageIds: new Set() }, source.diagnostics)
  // What the reader reported, as the caller hands it over. `stale-target` is `info`'s own finding.
  const diagnostics = source.diagnostics ?? readerDiagnostics(graph)
  const cases = typeof source.cases === 'function' ? source.cases(graph) : source.cases
  const recorded = []
  for (const [command, args] of cases)
    recorded.push({ command, args, ...(await answer(graph, command, args)) })
  count += recorded.length
  const { name, script, fig, all } = source
  const faces = JSON.stringify(readFontReadiness(graph, graph.getPages().map((page) => page.id), manager))
  graphs.push({ name, script, fig, all, diagnostics, faces, cases: recorded })
}
const text = JSON.stringify({ graphs })
writeFileSync(join(HERE, 'answers.json.gz'), gzipSync(text, { level: 9 }))
console.log(`${graphs.length} graphs, ${count} answers, ${text.length} characters`)
