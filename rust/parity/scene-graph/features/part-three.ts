/**
 * Inputs for the S5 leftovers: a fixed-seed generator of graphs with connectors routed between
 * shapes, free points and missing layers, and frames with layout guides; hand scripts for every
 * argument error; and the probe that runs these reads on a list of nodes.
 */
import { prng } from '../core/generate.ts'

const MAGNETS = ['AUTO', 'AUTO_HORIZONTAL', 'TOP', 'RIGHT', 'BOTTOM', 'LEFT', 'CENTER', 'NONE', 'ABSOLUTE', 'EDGE']
const LINE_TYPES = ['STRAIGHT', 'ELBOWED', 'CURVED']
const CAPS = [
  'NONE',
  'ROUND',
  'SQUARE',
  'ARROW_LINES',
  'ARROW_EQUILATERAL',
  'TRIANGLE_FILLED',
  'DIAMOND_FILLED',
  'CIRCLE_FILLED'
]
const LABELS = ['', 'Hi', 'A longer label']
const HIT_POINTS = [
  [0, 0],
  [60, 40],
  [120, 80],
  [200, 10],
  [310, 220]
]

/** Layout guides as files and the plugin API store them. */
const GRIDS: unknown[] = [
  { pattern: 'COLUMNS', alignment: 'STRETCH', count: 3, gutterSize: 10, offset: 5, sectionSize: 0 },
  { pattern: 'ROWS', alignment: 'MIN', count: null, gutterSize: 4, offset: 6, sectionSize: 20 },
  { pattern: 'GRID', sectionSize: 10, offset: 3 },
  { pattern: 'GRID', sectionSize: 0 },
  { axis: 'Y', type: 'CENTER', numSections: 4, sectionSize: 12, gutterSize: 8 },
  { pattern: 'COLUMNS', alignment: 'MAX', count: 2147483647, sectionSize: 30, gutterSize: 10, offset: 7 },
  { pattern: 'COLUMNS', alignment: 'CENTER', count: 5.7, sectionSize: 15, gutterSize: 2, offset: 9 },
  { pattern: 'COLUMNS', alignment: 'STRETCH', count: 2147483647, sectionSize: 20 },
  { pattern: 'ROWS', count: 2, visible: false, sectionSize: 10 },
  { pattern: 'STRIPES', count: 0, sectionSize: 10 },
  { pattern: 'COLUMNS', alignment: 'STRETCH', count: 40, gutterSize: 30, offset: 0 },
  { pattern: 'COLUMNS', count: { $num: 'Infinity' }, sectionSize: 10 }
]

/** The reads of this part on `ids`, then a layout of each, then the route again. */
export function probeThree(ids: readonly string[]): unknown[] {
  const ops: unknown[] = []
  for (const id of ids) {
    ops.push({ op: 'connectorRoute', id })
    for (const lineType of LINE_TYPES) ops.push({ op: 'routeConnector', id, lineType, strokeWeight: 4 })
    for (const [x, y] of HIT_POINTS) ops.push({ op: 'hitsConnectorLine', id, x, y })
    ops.push({ op: 'hitsConnectorLine', id, x: 60, y: 40, pad: 90 })
    for (const grid of [0, 1]) {
      ops.push(
        { op: 'layoutGridCount', id, grid },
        { op: 'layoutGuideSections', id, grid },
        { op: 'layoutGuideLines', id, grid }
      )
    }
  }
  for (const id of ids) ops.push({ op: 'layoutConnector', id })
  for (const id of ids) ops.push({ op: 'connectorRoute', id })
  return ops
}

export function generatePartThreeScripts(seed: number, count: number): unknown[][] {
  const random = prng(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)] as T
  const chance = (p: number) => random() < p
  const coordinate = () => pick([-40, 0, 12.5, 60, 100, 180, 260, 333.3])
  const scripts: unknown[][] = []
  for (let n = 0; n < count; n++) {
    const script: unknown[] = []
    const ids = ['0:1', '0:2']
    let next = 3
    const add = (type: string, parent: string, overrides: Record<string, unknown>) => {
      script.push({ op: 'createNode', type, parent, overrides })
      const id = `0:${next++}`
      ids.push(id)
      return id
    }
    const containers = ['0:2']
    if (chance(0.6)) {
      containers.push(
        add('FRAME', '0:2', {
          x: coordinate(),
          y: coordinate(),
          width: 400,
          height: 300,
          rotation: pick([0, 0, 30, 90, -45]),
          layoutGrids: Array.from({ length: Math.floor(random() * 3) }, () => pick(GRIDS))
        })
      )
    }
    const shapes: string[] = []
    const shapeCount = 1 + Math.floor(random() * 4)
    for (let i = 0; i < shapeCount; i++) {
      const type = pick(['RECTANGLE', 'SHAPE_WITH_TEXT', 'ELLIPSE', 'FRAME'])
      shapes.push(
        add(type, pick(containers), {
          x: coordinate(),
          y: coordinate(),
          width: pick([0, 40, 80, 120.5]),
          height: pick([0, 30, 60, 90]),
          rotation: pick([0, 0, 0, 15, 90]),
          strokes: chance(0.5)
            ? [{ type: 'SOLID', align: 'CENTER', weight: 2, color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }]
            : [],
          strokeWeight: pick([1, 2, 6])
        })
      )
    }
    const endpoint = () => {
      const roll = random()
      const position = { x: coordinate(), y: coordinate() }
      if (roll < 0.65) return { nodeId: pick(shapes), magnet: pick(MAGNETS), position }
      if (roll < 0.9) return { nodeId: null, magnet: 'NONE', position }
      return { nodeId: '9:9', magnet: pick(MAGNETS), position }
    }
    const connectors: string[] = []
    const connectorCount = 1 + Math.floor(random() * 3)
    for (let i = 0; i < connectorCount; i++) {
      const ends: Record<string, unknown> = { connectorStart: endpoint(), connectorEnd: endpoint() }
      if (chance(0.8)) ends.connectorLineType = pick(LINE_TYPES)
      if (chance(0.5)) ends.connectorStartCap = pick(CAPS)
      if (chance(0.5)) ends.connectorEndCap = pick(CAPS)
      const fields: Record<string, unknown> = {}
      if (chance(0.3)) {
        fields.connectorControlPoints = Array.from({ length: 1 + Math.floor(random() * 3) }, () => ({
          position: { x: coordinate(), y: coordinate() },
          direction: pick(['HORIZONTAL', 'VERTICAL'])
        }))
      }
      if (chance(0.25)) {
        fields.connectorCurveHandles = chance(0.8)
          ? [
              { x: coordinate(), y: coordinate() },
              { x: coordinate(), y: coordinate() }
            ]
          : null
      }
      if (chance(0.3)) {
        fields.connectorLabelPosition = {
          section: pick(['MIDDLE_TO_START', 'MIDDLE_TO_END']),
          offset: pick([0, 0.3, 1]),
          offAxis: pick(['NONE', 'NONE', 'ABOVE', 'BELOW'])
        }
      }
      const op: Record<string, unknown> = { op: 'createConnector', parentId: pick(containers), ends }
      if (chance(0.7)) op.text = pick(LABELS)
      if (Object.keys(fields).length > 0) op.fields = fields
      script.push(op)
      const id = `0:${next}`
      next += 4
      ids.push(id, `0:${next - 3}`, `0:${next - 2}`, `0:${next - 1}`)
      connectors.push(id)
    }
    // Edits the connectors follow: a shape moves, a label changes, a shape goes.
    for (let i = 0; i < 3; i++) {
      const roll = random()
      if (roll < 0.4) {
        script.push({ op: 'updateNode', id: pick(shapes), changes: { x: coordinate(), y: coordinate() } })
      } else if (roll < 0.55) {
        script.push({ op: 'updateNode', id: pick(shapes), changes: { width: pick([10, 200]) } })
      } else if (roll < 0.7) {
        script.push({ op: 'deleteNode', id: pick(shapes) })
      }
      const connector = pick(connectors)
      script.push({ op: 'layoutConnector', id: connector, keepBox: chance(0.3), capture: chance(0.4) })
      script.push({ op: 'connectorRoute', id: connector })
    }
    for (const connector of connectors) {
      for (const [x, y] of HIT_POINTS) {
        script.push({ op: 'hitsConnectorLine', id: connector, x, y, pad: pick([0, 10, 40, 90, 200]) })
      }
      script.push({ op: 'routeConnector', id: connector, lineType: pick(LINE_TYPES), strokeWeight: pick([1, 3, 8, 12]) })
    }
    script.push(...probeThree(ids.slice(0, 12)))
    scripts.push(script)
  }
  return scripts
}

const BOUND = { nodeId: '0:3', magnet: 'AUTO', position: { x: 0, y: 0 } }
const FREE = { nodeId: null, magnet: 'NONE', position: { x: 300, y: 40 } }

/** Argument errors and the edge cases the generator rarely reaches. */
export function partThreeHandScripts(): unknown[][] {
  const base = [
    { op: 'createNode', type: 'RECTANGLE', parent: '0:2', overrides: { x: 0, y: 0, width: 50, height: 50 } },
    { op: 'createNode', type: 'RECTANGLE', parent: '0:2', overrides: { x: 120, y: 10, width: 50, height: 50 } }
  ]
  return [
    [
      ...base,
      { op: 'createConnector', parentId: '0:2' },
      { op: 'createConnector', parentId: '0:2', ends: { connectorStart: BOUND } },
      { op: 'createConnector', parentId: '0:2', ends: 5 },
      { op: 'createConnector', parentId: '0:2', ends: { connectorStart: BOUND, connectorEnd: { nodeId: 3 } } },
      { op: 'createConnector', parentId: 'nope', ends: { connectorStart: BOUND, connectorEnd: FREE } },
      { op: 'createConnector', parentId: '0:2', ends: { connectorStart: BOUND, connectorEnd: FREE }, text: 7 },
      { op: 'createConnector', parentId: '0:2', ends: { connectorStart: BOUND, connectorEnd: FREE }, fields: { x: 'a' } },
      { op: 'createConnector', parentId: '0:2', ends: { connectorStart: BOUND, connectorEnd: FREE }, text: 'One' },
      { op: 'layoutConnector', id: '0:5', keepBox: 'yes' },
      { op: 'layoutConnector', id: 'nope' },
      { op: 'routeConnector', id: '0:5', lineType: 'WAVY', strokeWeight: 4 },
      { op: 'routeConnector', id: '0:5', lineType: 'CURVED', strokeWeight: 'x' },
      { op: 'hitsConnectorLine', id: '0:5', x: 'a', y: 0 },
      { op: 'hitsConnectorLine', id: '0:5', x: 0, y: 0, pad: 'b' },
      { op: 'hitsConnectorLine', id: '0:3', x: 0, y: 0 },
      { op: 'connectorRoute', id: '0:3' },
      { op: 'updateNode', id: '0:5', changes: { connectorStartCap: { $undefined: true } } },
      { op: 'connectorRoute', id: '0:5' },
      { op: 'updateNode', id: '0:5', changes: { connectorControlPoints: { $undefined: true } } },
      { op: 'connectorRoute', id: '0:5' },
      { op: 'updateNode', id: '0:6', changes: { strokes: { $undefined: true } } },
      { op: 'hitsConnectorLine', id: '0:5', x: 0, y: 0 },
      { op: 'updateNode', id: '0:6', changes: { strokes: [], strokeWeight: 6, vectorNetwork: { vertices: [{ x: 0, y: 0 }], segments: [{ start: 0, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }], regions: [] } } },
      { op: 'hitsConnectorLine', id: '0:5', x: 0, y: 0 }
    ],
    [
      ...base,
      // Touching layers, connected at the centre, and caps that sit on the edge.
      { op: 'updateNode', id: '0:4', changes: { x: 50, y: 0 } },
      { op: 'createConnector', parentId: '0:2', ends: { connectorStart: BOUND, connectorEnd: { nodeId: '0:4', magnet: 'AUTO', position: { x: 0, y: 0 } }, connectorLineType: 'ELBOWED' } },
      { op: 'createConnector', parentId: '0:2', ends: { connectorStart: { ...BOUND, magnet: 'CENTER' }, connectorEnd: FREE, connectorLineType: 'CURVED', connectorEndCap: 'DIAMOND_FILLED' }, text: 'Mid' },
      { op: 'createConnector', parentId: '0:2', ends: { connectorStart: FREE, connectorEnd: { ...FREE, position: { x: 300, y: 300 } }, connectorLineType: 'ELBOWED' } },
      { op: 'createConnector', parentId: '0:2', ends: { connectorStart: FREE, connectorEnd: { ...FREE, position: { x: 290, y: 400 } }, connectorLineType: 'CURVED' } },
      { op: 'createConnector', parentId: '0:2', ends: { connectorStart: { ...BOUND, magnet: 'ABSOLUTE', position: { x: 10, y: 20 } }, connectorEnd: { nodeId: '0:4', magnet: 'TOP', position: { x: 0, y: 0 } }, connectorLineType: 'STRAIGHT' } },
      { op: 'deleteNode', id: '0:3' },
      { op: 'layoutConnector', id: '0:5' },
      { op: 'layoutConnector', id: '0:9', capture: true },
      { op: 'connectorRoute', id: '0:9' },
      { op: 'connectorRoute', id: '0:21' }
    ],
    [
      { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { width: 200, height: 100, layoutGrids: GRIDS } },
      ...GRIDS.flatMap((_, grid) => [
        { op: 'layoutGridCount', id: '0:3', grid },
        { op: 'layoutGuideSections', id: '0:3', grid },
        { op: 'layoutGuideLines', id: '0:3', grid }
      ]),
      { op: 'layoutGuideLines', id: '0:3', grid: 99 },
      { op: 'layoutGuideLines', id: '0:3', grid: -1 },
      { op: 'layoutGuideLines', id: '0:3', grid: 1.5 },
      { op: 'layoutGuideLines', id: '0:3', grid: 'x' },
      { op: 'layoutGuideSections', id: 'nope', grid: 0 },
      { op: 'updateNode', id: '0:3', changes: { layoutGrids: { $undefined: true } } },
      { op: 'layoutGridCount', id: '0:3', grid: 0 },
      { op: 'layoutGridCount', id: '0:3', grid: -2 },
      { op: 'layoutGridCount', id: '0:3', grid: 0.5 }
    ]
  ]
}
