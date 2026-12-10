/**
 * Fixed-seed generator of S5 part-1 driver scripts, and the probe that runs every S5 read on a
 * list of nodes. A generated script builds pages, sections, frames, components, component sets,
 * instances and texts with random statuses, names and plugin data drawn from `STORED` (valid,
 * invalid and edge values per field, under Pairdraw's, the legacy and another plugin's id), runs
 * random writes, and ends with the probe of every node.
 */
import { prng } from '../core/generate.ts'

/** The fields the driver offers, plus one it does not. */
export const FIELD_NAMES = [
  'textDirection',
  'layoutDirection',
  'primaryAxisAlign',
  'nodeType',
  'figCompression',
  'statuses',
  'designMemory',
  'status',
  'okhcl',
  'behaviour',
  'icon',
  'iconTint',
  'comments'
]

const color = (r: number, g: number, b: number, a: number) => ({ r, g, b, a })

export const WORKFLOWS: unknown[] = [
  { preset: 'simple', states: [{ id: 'draft', name: ' Draft ', color: color(0.5, 0.5, 0.5, 1) }] },
  { states: [{ id: 'a', name: 'A', color: color(0, 0, 0, 0) }, { id: 'b', name: 'B', color: color(1, 1, 1, 1) }] },
  { states: [] },
  { states: [{ id: 'a', name: 'A', color: color(0, 0, 0, 1) }, { id: 'a', name: 'B', color: color(0, 0, 0, 1) }] },
  { states: [{ id: '', name: 'A', color: color(0, 0, 0, 1) }] },
  { states: [{ id: 'x', name: '   ', color: color(0, 0, 0, 1) }] },
  { states: [{ id: 'x', name: 'n'.repeat(101), color: color(0, 0, 0, 1) }] },
  { states: [{ id: 'x', name: ` ${'n'.repeat(100)} `, color: color(0, 0, 0, 1) }] },
  { states: [{ id: 'x', name: 'X', color: color(1.5, 0, 0, 1) }] },
  { preset: 3, states: [{ id: 'x', name: 'X', color: color(0, 0, 0, 1) }] },
  { states: [{ id: 'x', name: 'X', color: color(0, 0, 0, 1), extra: true }], extra: 1 },
  [],
  null,
  'handoff'
]

function memory(overrides: Record<string, unknown>): Record<string, unknown> {
  const group = (enforce: string) => ({ fromSystem: true, values: [], enforce })
  return {
    version: 1,
    colors: group('refuse'),
    fonts: group('refuse'),
    fontSizes: group('warn'),
    spacing: group('warn'),
    radius: group('warn'),
    decisions: [],
    examples: [],
    ...overrides
  }
}

export const MEMORIES: unknown[] = [
  memory({}),
  memory({ colors: { fromSystem: false, values: ['#FFAA00', '#000000'], enforce: 'off' } }),
  memory({ colors: { fromSystem: false, values: ['#ffaa00'], enforce: 'off' } }),
  memory({ colors: { fromSystem: false, values: ['#FFAA0'], enforce: 'off' } }),
  memory({ fonts: { fromSystem: true, values: [' Inter ', 'Roboto'], enforce: 'warn' } }),
  memory({ fonts: { fromSystem: true, values: [' '], enforce: 'warn' } }),
  memory({ fontSizes: { fromSystem: true, values: [12, 0], enforce: 'warn' } }),
  memory({ spacing: { fromSystem: true, values: [0, 4.5], enforce: 'warn' } }),
  memory({ radius: { fromSystem: true, values: [-1], enforce: 'warn' } }),
  memory({ decisions: [{ id: 'd1', text: '  Use 8px grid ', author: 'agent' }] }),
  memory({ decisions: [{ id: 'd1', text: 'x', author: 'robot' }] }),
  memory({ examples: Array.from({ length: 13 }, (_, i) => ({ nodeId: `0:${i}` })) }),
  memory({ examples: [{ nodeId: '0:3' }], version: 2 }),
  memory({ colors: { fromSystem: true, values: Array.from({ length: 129 }, () => '#000000'), enforce: 'refuse' } }),
  { version: 1 }
]

export const BEHAVIOURS: unknown[] = [
  { kind: 'button', booleans: {}, numbers: {}, parts: {} },
  {
    kind: 'slider',
    booleans: { disabled: { propertyId: 'p1', on: 'On', off: 'Off', x: 1 } },
    texts: { label: { propertyId: 'p2' } },
    numbers: { value: { min: 0, max: 10, step: 1, default: 5 } },
    parts: { thumb: 'p3' },
    states: { propertyId: 'p4', hover: 'Hover', rest: 'Default' }
  },
  { kind: 'slider', booleans: {}, numbers: { value: { min: 5, max: 5, step: 1, default: 5 } }, parts: {} },
  { kind: 'slider', booleans: {}, numbers: { value: { min: 0, max: 5, step: 0, default: 5 } }, parts: {} },
  { kind: 'toggle', booleans: ['a', 'b'], numbers: [], parts: { 2: 'b', 1: 'a', z: 'c' } },
  { kind: 'toggle', booleans: { constructor: { propertyId: 'x' }, ok: { propertyId: 'y' } }, numbers: {}, parts: {} },
  { kind: 'toggle', booleans: {}, texts: [], numbers: {}, parts: {}, states: { rest: 'x' } },
  { kind: 'nope', booleans: {}, numbers: {}, parts: {} },
  { kind: 'tabs', booleans: {}, numbers: {}, parts: { a: 1 } }
]

export const ICONS: unknown[] = [
  { name: 'mdi:cat' },
  { name: 'sf:house.fill', glyph: 'abcd1234', options: { wght: 400, FILL: 'x', 2: 1 } },
  { name: 'a-b:c.d_e-f' },
  { name: 'mdi:-cat' },
  { name: 'MDI:cat' },
  { name: 'a--b:c' },
  { name: 'a:b.' },
  { name: 'ab' },
  { name: 'a:b:c' },
  { name: 'mdi:cat', options: { wght: true } },
  { name: 'mdi:cat', glyph: 5 }
]

export const TINTS: unknown[] = [[], ['fill'], ['stroke', 'fill'], ['fill', 'x'], 'fill']

export const OKHCL: unknown[] = [
  { version: 1, kind: 'fill', index: 0, color: { h: 120, c: 0.1, l: 0.5, a: 0.5 } },
  { version: 1, kind: 'stroke', index: 1, color: { h: -20, c: 0.2, l: 0.9 } },
  { version: 1, kind: 'fill', index: 2, color: { h: 1, c: 0, l: 0, a: 'x' } },
  { version: '1', kind: 'fill', index: 0, color: { h: 1, c: 0, l: 0 } },
  { version: 1, kind: 'both', index: 0, color: { h: 1, c: 0, l: 0 } },
  { version: 1, kind: 'fill', index: 0, color: [] }
]

/** Stored text per field: JSON of the pools above, plus text that is not JSON. */
export const STORED: Record<string, string[]> = {
  textDirection: ['LTR', 'RTL', 'AUTO', 'ltr', ''],
  layoutDirection: ['AUTO', 'rtl'],
  primaryAxisAlign: ['SPACE_AROUND', 'SPACE_BETWEEN'],
  nodeType: ['COMPONENT_SET', 'SCRIPT', 'FRAME'],
  figCompression: ['fast', 'smaller', 'smallest', 'zip'],
  statuses: [...WORKFLOWS.map((w) => JSON.stringify(w)), '{', ''],
  designMemory: [...MEMORIES.map((m) => JSON.stringify(m)), 'nope'],
  status: ['"draft"', '""', '5', 'draft', '"ready-for-dev"', '"completed"'],
  okhcl: [...OKHCL.map((o) => JSON.stringify(o)), '[1]'],
  behaviour: [
    ...BEHAVIOURS.map((b) => JSON.stringify(b)),
    '{"kind":"button"}',
    '{"kind":"toggle","booleans":{"__proto__":{"propertyId":"x"},"prototype":{"propertyId":"p"},"ok":{"propertyId":"z"}},"numbers":{},"parts":{"b":"1","b":"2"}}'
  ],
  icon: [...ICONS.map((i) => JSON.stringify(i)), 'mdi:cat'],
  iconTint: [...TINTS.map((t) => JSON.stringify(t))],
  comments: ['[]']
}

const PLUGIN_IDS = ['pairdraw', 'pairdraw', 'open-pencil', 'other']
const PATHS = ['', 'Page 1', 'Page 1/Frame', 'Page 1/Frame#1', 'Page 1/Frame#-1', 'Page 1/Frame#x', 'Page 1/Section/Frame', 'Nope/Frame', 'Page 1/A%2FB']

/** Every S5 read on `ids` (the first is used as the layer-path root too). */
export function probe(ids: readonly string[]): unknown[] {
  const ops: unknown[] = [
    { op: 'readStatusWorkflow' },
    { op: 'readStoredStatusWorkflow' },
    { op: 'cachedStatusWorkflow' },
    { op: 'readDesignMemory' },
    { op: 'cachedDesignMemory' },
    { op: 'iconNames' }
  ]
  const root = ids[0] ?? '0:1'
  for (const path of PATHS) ops.push({ op: 'findLayerByPath', rootId: root, path })
  for (const id of ids) {
    for (const op of [
      'statusPlacement',
      'effectiveStatus',
      'shownStatusState',
      'hasBehaviour',
      'behaviourOwner',
      'readBehaviour',
      'readIcon',
      'acceptsContent',
      'readIconTint',
      'figJamTextSize',
      'figJamTypeface',
      'figJamLineStyle'
    ])
      ops.push({ op, id })
    ops.push({ op: 'layerPath', rootId: root, id })
    for (const field of FIELD_NAMES) ops.push({ op: 'readPluginData', id, field })
    ops.push({ op: 'readAllPluginData', id, field: 'okhcl' })
    ops.push({ op: 'hasPluginData', id, field: 'icon' })
    ops.push({ op: 'getNodeOkHCLPayloads', id })
    for (const index of [0, 1, 2, -0]) {
      ops.push({ op: 'getFillOkHCL', id, index }, { op: 'getStrokeOkHCL', id, index })
    }
    ops.push({ op: 'clearNodeFillOkHCL', id, index: 0 }, { op: 'clearNodeStrokeOkHCL', id, index: 1 })
  }
  return ops
}

const TYPES = ['SECTION', 'FRAME', 'FRAME', 'COMPONENT', 'COMPONENT_SET', 'INSTANCE', 'TEXT', 'RECTANGLE', 'GROUP']
const NAMES = ['Frame', 'Frame', 'Section', 'A/B', 'A%2FB', 'x#1', 'Button', '']
const FONTS = ['Inter', 'Merriweather', 'Roboto Mono', 'Figma Hand', 'Arial']
const STATUSES = ['draft', 'ready-for-dev', 'completed', 'in-review', '']

/** `count` scripts from `seed`. */
export function generateFeatureScripts(seed: number, count: number): unknown[][] {
  const random = prng(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)] as T
  const scripts: unknown[][] = []
  for (let n = 0; n < count; n++) {
    const script: unknown[] = []
    const ids = ['0:1', '0:2']
    let next = 3
    if (random() < 0.3) {
      script.push({ op: 'addPage', name: 'Page 2' })
      ids.push(`0:${next++}`)
    }
    const nodes = 3 + Math.floor(random() * 10)
    for (let i = 0; i < nodes; i++) {
      const type = pick(TYPES)
      const pluginData = Array.from({ length: Math.floor(random() * 3) }, () => {
        const key = pick(FIELD_NAMES)
        return { pluginId: pick(PLUGIN_IDS), key, value: pick(STORED[key] ?? ['']) }
      })
      const overrides: Record<string, unknown> = { name: pick(NAMES), pluginData }
      if (random() < 0.5) overrides.status = pick(STATUSES)
      if (type === 'TEXT') {
        overrides.fontFamily = pick(FONTS)
        overrides.fontSize = Math.floor(random() * 120)
      }
      if (type === 'INSTANCE' && random() < 0.8) overrides.componentId = pick(ids)
      if (random() < 0.4)
        overrides.strokes = [
          {
            type: 'SOLID',
            align: 'CENTER',
            weight: 1,
            color: { r: 0, g: 0, b: 0, a: 1 },
            opacity: pick([0, 1]),
            visible: random() < 0.8,
            ...(random() < 0.5 ? { dashPattern: pick([[], [4, 4]]) } : {})
          }
        ]
      script.push({ op: 'createNode', type, parent: pick(ids), overrides })
      ids.push(`0:${next++}`)
    }
    const writes = Math.floor(random() * 4)
    for (let i = 0; i < writes; i++) {
      const roll = random()
      if (roll < 0.25) script.push({ op: 'writeStatusWorkflow', workflow: pick(WORKFLOWS) })
      else if (roll < 0.45) script.push({ op: 'writeDesignMemory', memory: pick([...MEMORIES, null]) })
      else if (roll < 0.6) script.push({ op: 'withBehaviour', id: pick(ids), behaviour: pick(BEHAVIOURS) })
      else if (roll < 0.7) script.push({ op: 'withIcon', id: pick(ids), icon: pick([...ICONS, null]) })
      else if (roll < 0.8) script.push({ op: 'withIconTint', id: pick(ids), paints: pick([[], ['fill'], ['stroke', 'fill']]) })
      else if (roll < 0.9) {
        const field = pick(FIELD_NAMES)
        script.push({ op: 'withPluginData', id: pick(ids), field, value: pick(STORED[field] ?? ['']) })
      } else script.push({ op: 'updateNode', id: pick(ids), changes: { status: pick(STATUSES) } })
    }
    script.push(...probe(ids))
    scripts.push(script)
  }
  return scripts
}
