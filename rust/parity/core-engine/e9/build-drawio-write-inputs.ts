/**
 * `drawioWrite` scripts of the E9 driver (`../e9-body.ts`): the plain writer (`writeDrawIOFile`)
 * on hand and seeded models, whole-graph and selection writes, the repo's `.drawio` fixture and
 * hand documents read back and edited, and seeded random documents. Appended to `inputs.jsonl` by
 * `build-inputs.ts`.
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

type Op = Record<string, unknown>

const lines: string[] = []
const add = (...ops: Op[]) => lines.push(JSON.stringify([{ op: 'editorCreate' }, ...ops]))

// --- plain writer: hand models --------------------------------------------------------------
type Model = Record<string, unknown>

const geometry = (over: Op = {}): Op => ({
  x: 0,
  y: 0,
  width: 0,
  height: 0,
  relative: false,
  points: [],
  sourcePoint: null,
  targetPoint: null,
  offset: null,
  ...over
})
const style = (names: string[] = [], values: Record<string, string> = {}): Op => ({ names, values })
const point = (x: number, y: number): Op => ({ x, y })
const cell = (over: Op = {}): Op => ({
  id: 'c',
  parent: '1',
  kind: 'vertex',
  value: '',
  style: style(),
  geometry: geometry(),
  visible: true,
  attributes: {},
  source: null,
  target: null,
  ...over
})
const layer = (over: Op = {}): Op => ({ id: '1', name: '', visible: true, locked: false, ...over })
const page = (over: Op = {}): Op => ({
  id: 'p',
  name: 'Page',
  attributes: { grid: '1', gridSize: '10' },
  rootId: '0',
  layers: [layer()],
  cells: [],
  ...over
})
const model = (pages: Op[], unreadable: string[] = []): Model => ({ pages, unreadable })
const writeFile = (file: Op) => add({ op: 'drawioWrite', file })

writeFile(model([]))
writeFile(model([page()]))
writeFile(model([page({ name: '', id: '', attributes: {} })]))
writeFile(model([page({ id: 'a&b<c>d"e', name: 'Page <one> & "two"', attributes: { grid: '1', edgeStyle: 'x', gridSize: '10' } })]))
// Every geometry field, in both branches: a point and an offset; relative and not.
writeFile(
  model([
    page({
      cells: [
        cell({ id: 'a', geometry: geometry({ x: 10, y: -0, width: 20.5, height: 30, relative: true, points: [point(1, 2), point(-3.25, 4)], sourcePoint: point(0, 0), targetPoint: point(-1, 1), offset: point(5, 6) }) }),
        cell({ id: 'b', value: 'A & B <c> "d" \'e\' \t \n \r', geometry: geometry({ x: 1, y: 2 }) }),
        cell({ id: 'c', kind: 'edge', source: 'a', target: 'b', geometry: geometry({ relative: true, points: [point(0.5, -0.5)] }) }),
        cell({ id: 'd', kind: 'edge', visible: false, geometry: geometry({ sourcePoint: point(2, 3), targetPoint: point(4, 5) }) }),
        cell({ id: 'e', attributes: { link: 'https://example.com/?a=1&b=2', tooltip: 'A tip <here>', placeholders: '1' } }),
        cell({ id: 'f', attributes: { '2': 'two', '1': 'one', name: 'k' } }),
        cell({ id: 'g', style: style(['ellipse', 'swimlane'], { fillColor: '#fff', rounded: '1', dashed: '1' }) }),
        cell({ id: 'h', style: style(), value: 'Plain' })
      ]
    })
  ])
)
// Layers: named, hidden, locked, and several.
writeFile(
  model([
    page({
      attributes: { background: '#fff', grid: '0' },
      layers: [layer({ id: '1', name: 'Top', visible: false, locked: true }), layer({ id: '2', name: 'Other' })],
      cells: [cell({ id: 'a', parent: '2', value: 'In other', visible: false })]
    })
  ])
)
// Integer-like keys order first, as a JS object orders them; other keys keep insertion order.
writeFile(
  model([
    page({
      attributes: { z: '1', '2': 'two', grid: '1', '1': 'one' },
      cells: [cell({ id: 'a', style: style([], { z: '1', '2': 'b', '10': 'c', '1': 'a' }) })]
    })
  ])
)
// Numbers as draw.io writes them: a whole, a fraction, a large exponent and one below the hundredth.
writeFile(
  model([
    page({
      cells: [
        cell({ id: 'a', geometry: geometry({ x: 1e21, y: 1.005, width: 0.004, height: -0.005 }) }),
        cell({ id: 'b', geometry: geometry({ x: -1.5, y: 0.1 + 0.2, width: 2.675, height: 1e-7 }) })
      ]
    })
  ])
)
writeFile(model([page({ cells: [cell({ id: 'a', attributes: { '3': 'x' }, style: style(['text'], { fontFamily: 'Inter' }) })] })]))
// Pages it could not read are refused.
writeFile(model([], ['Broken']))
writeFile(model([page()], ['One', 'Two & Three']))

// --- plain writer: seeded models --------------------------------------------------------------
let seed = 20261220
const random = () => {
  seed = (seed + 0x6d2b79f5) | 0
  let t = seed
  t = Math.imul(t ^ (t >>> 15), t | 1)
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}
const int = (n: number) => Math.floor(random() * n)
const pick = <T,>(items: readonly T[]): T => items[int(items.length)]!
const VALUES = ['', 'A', 'Hello', 'A  b', '<b>x</b>', '<div>y</div>', 'Line<br>two', '&amp;lt;', 'ünïcode', '日本', '\u00a0nbsp', 'quote " and \' apostrophe', 'a\tb\nc']
const STYLE_KEYS = ['fillColor', 'strokeColor', 'rounded', 'dashed', 'fontSize', 'fontFamily', 'shape', 'direction']

for (let n = 0; n < 120; n++) {
  const layers = 1 + int(3)
  const cells: Op[] = []
  const count = int(6)
  for (let i = 0; i < count; i++) {
    const values: Record<string, string> = {}
    for (let k = 0; k <= int(3); k++) values[pick(STYLE_KEYS)] = pick(['1', '0', '#ff0000', 'none', 'Inter'])
    cells.push(
      cell({
        id: `c${i}`,
        parent: String(1 + int(layers)),
        kind: random() < 0.3 ? 'edge' : 'vertex',
        value: pick(VALUES),
        visible: random() < 0.8,
        style: style(random() < 0.4 ? ['ellipse'] : [], values),
        geometry: geometry({
          x: int(300) + pick([0, 0.5, -0.25]),
          y: int(300),
          width: int(100),
          height: int(100),
          relative: random() < 0.3,
          points: random() < 0.3 ? [point(int(100), int(100))] : [],
          sourcePoint: random() < 0.2 ? point(int(100), int(100)) : null,
          targetPoint: random() < 0.2 ? point(int(100), int(100)) : null,
          offset: random() < 0.2 ? point(int(10), int(10)) : null
        }),
        attributes: random() < 0.2 ? { link: 'https://x.test' } : {}
      })
    )
  }
  writeFile(
    model([
      page({
        layers: Array.from({ length: layers }, (_, index) => layer({ id: String(index + 1), name: pick(['', 'Layer', 'L 2']) })),
        cells
      })
    ])
  )
}

// --- reading a document back and writing it --------------------------------------------------
const fixture = readFileSync(
  join(import.meta.dirname, '../../../../packages/core/tests/io/formats/drawio/order-flow.drawio'),
  'utf8'
)
const writeDoc = (data: string, extra: Op = {}) => add({ op: 'drawioWrite', data, ...extra })

writeDoc(fixture)
writeDoc(fixture, { pageIds: ['2:12'] })
writeDoc(fixture, { reread: false })
// The read graph's own ids: the document's page is `2:12`, its layers start at `2:13`.
writeDoc(fixture, {
  edits: [
    { op: 'update', id: '2:13', changes: { x: 100, y: 50 } },
    { op: 'update', id: '2:14', changes: { text: 'Renamed label' } }
  ]
})
writeDoc(fixture, { edits: [{ op: 'create', type: 'RECTANGLE', parentId: '2:12', fields: { name: 'New', x: 10, y: 10, width: 40, height: 20 } }] })
writeDoc(fixture, { edits: [{ op: 'addPage', name: 'Extra' }] })
writeDoc(fixture, { edits: [{ op: 'delete', id: '2:13' }] })
writeDoc(fixture, { edits: [{ op: 'update', id: 'nope', changes: { x: 1 } }] })
writeDoc(fixture, { edits: [{ op: 'update', id: '2:13' }] })
writeDoc(fixture, { edits: [{ op: 'rename', id: '2:13' }] })
writeDoc(fixture, { edits: 'nope' })

// A hand document: every vertex kind, paint, label and edge branch, then written back.
const doc = `<mxfile><diagram id="p" name="Flow"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="a" value="A &amp; B" style="rounded=1;html=1;html=1;" vertex="1" parent="1"><mxGeometry x="40" y="40" width="120" height="60" as="geometry"/></mxCell><mxCell id="b" value="B" style="ellipse;fillColor=#fff2cc;strokeColor=#123456;strokeWidth=2;dashed=1;dashPattern=4 2;fillOpacity=50;strokeOpacity=25;opacity=70;fontStyle=5;fontSize=18;fontFamily=Geist;fontColor=#ff0000;align=left;verticalAlign=bottom;" vertex="1" parent="1"><mxGeometry x="400" y="240" width="120" height="60" as="geometry"/></mxCell><mxCell id="c" value="&lt;b&gt;bold&lt;/b&gt;  two" style="text;html=1;whiteSpace=wrap;" vertex="1" parent="1"><mxGeometry x="40" y="340" width="200" height="60" as="geometry"/></mxCell><mxCell id="d" value="Swim" style="swimlane;startSize=30;" vertex="1" parent="1"><mxGeometry x="40" y="440" width="200" height="120" as="geometry"/></mxCell><mxCell id="d1" value="Inside" style="text;" vertex="1" parent="d"><mxGeometry x="10" y="40" width="80" height="20" as="geometry"/></mxCell><mxCell id="f" value="" style="container=1;html=1;" vertex="1" parent="1"><mxGeometry x="300" y="440" width="200" height="120" as="geometry"/></mxCell><mxCell id="f1" value="In frame" style="rounded=1;" vertex="1" parent="f"><mxGeometry x="20" y="30" width="80" height="30" as="geometry"/></mxCell><mxCell id="g" style="group;" vertex="1" parent="1"><mxGeometry x="600" y="440" width="100" height="100" as="geometry"/></mxCell><mxCell id="g1" value="Grouped" style="rounded=1;" vertex="1" parent="g"><mxGeometry x="10" y="10" width="60" height="30" as="geometry"/></mxCell><mxCell id="h" value="Turned" style="rounded=1;rotation=30;flipH=1;" vertex="1" parent="1"><mxGeometry x="600" y="40" width="100" height="60" as="geometry"/></mxCell><mxCell id="i" value="North" style="triangle;direction=north;" vertex="1" parent="1"><mxGeometry x="750" y="40" width="100" height="100" as="geometry"/></mxCell><mxCell id="j" value="West arrow" style="singleArrow;direction=west;" vertex="1" parent="1"><mxGeometry x="750" y="200" width="100" height="60" as="geometry"/></mxCell><mxCell id="k" value="Stencil" style="shape=mxgraph.basic.star;" vertex="1" parent="1"><mxGeometry x="750" y="300" width="100" height="100" as="geometry"/></mxCell><mxCell id="l" value="Box" style="pairdrawType=RECTANGLE;pairdrawCornerRadius=12;pairdrawName=Box%20name;" vertex="1" parent="1"><mxGeometry x="750" y="440" width="100" height="60" as="geometry"/></mxCell><mxCell id="n" value="Oval" style="pairdrawType=ELLIPSE;" vertex="1" parent="1"><mxGeometry x="750" y="540" width="100" height="60" as="geometry"/></mxCell><mxCell id="e" style="edgeStyle=orthogonalEdgeStyle;rounded=0;html=1;exitX=0.25;exitY=0.75;entryX=0.1;entryY=0.9;exitPerimeter=0;entryPerimeter=0;endArrow=block;strokeColor=#123456;strokeWidth=2;jettySize=auto;" edge="1" parent="1" source="a" target="b"><mxGeometry relative="1" as="geometry"><mxArray as="points"><mxPoint x="220" y="150"/><mxPoint x="320" y="150"/><mxPoint x="320" y="290"/></mxArray></mxGeometry></mxCell><mxCell id="e2" style="curved=1;endArrow=open;" edge="1" parent="1" source="a" target="b"><mxGeometry relative="1" x="0.5" as="geometry"/></mxCell><mxCell id="e3" style="endArrow=none;startArrow=diamond;" edge="1" parent="1"><mxGeometry relative="1" as="geometry"><mxPoint x="20" y="40" as="sourcePoint"/><mxPoint x="180" y="40" as="targetPoint"/></mxGeometry></mxCell><mxCell id="u" value="Wrapped" style="" vertex="1" parent="1"><mxGeometry x="900" y="40" width="80" height="40" as="geometry"/></mxCell></root></mxGraphModel></diagram></mxfile>`
writeDoc(doc)
// The read graph's own ids: the page is `2:41`, the first shape `2:42`; the connectors `2:65`,
// `2:69` and `2:73`, and the frame `2:49` with its child `2:50`.
writeDoc(doc, { pageIds: ['2:41'] })
writeDoc(doc, { pageId: '2:41', nodeIds: ['2:65'] })
writeDoc(doc, { pageId: '2:41', nodeIds: ['2:49'] })
writeDoc(doc, { pageId: '2:41', nodeIds: [] })
writeDoc(doc, { pageId: 'nope' })
writeDoc(doc, { edits: [{ op: 'update', id: '2:42', changes: { x: 200, y: 200 } }] })
writeDoc(doc, { edits: [{ op: 'update', id: '2:43', changes: { text: 'New label' } }] })
writeDoc(doc, { edits: [{ op: 'update', id: '2:42', changes: { fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }], strokes: [] } }] })

// Pages: several pages in one file.
const pages = `<mxfile><diagram id="p" name="One"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="a" value="A" style="rounded=1;" vertex="1" parent="1"><mxGeometry x="0" y="0" width="50" height="50" as="geometry"/></mxCell></root></mxGraphModel></diagram><diagram id="q" name="Two"><mxGraphModel grid="0"><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="b" value="B" style="text;" vertex="1" parent="1"><mxGeometry x="10" y="10" width="80" height="20" as="geometry"/></mxCell></root></mxGraphModel></diagram></mxfile>`
writeDoc(pages)
writeDoc(pages, { pageIds: ['2:14'] })

// Errors: not a diagram, an unreadable page, an empty file.
writeDoc('<svg><g/></svg>')
writeDoc('<mxfile><diagram id="p" name="Broken">!</diagram></mxfile>')
writeDoc('<mxfile></mxfile>')
writeDoc('{')

// --- seeded random documents -----------------------------------------------------------------
const vertex = (
  id: string,
  style: string,
  [x, y, w, h]: number[],
  value = '',
  parent = '1'
) =>
  `<mxCell id="${id}" value="${value}" style="${style}" vertex="1" parent="${parent}"><mxGeometry x="${x}" y="${y}" width="${w}" height="${h}" as="geometry"/></mxCell>`
const edge = (id: string, style: string, source: string, target: string, points: number[][]) => {
  const geometry =
    points.length > 0
      ? `<mxGeometry relative="1" as="geometry"><mxArray as="points">${points
          .map(([px, py]) => `<mxPoint x="${px}" y="${py}"/>`)
          .join('')}</mxArray></mxGeometry>`
      : `<mxGeometry relative="1" as="geometry"/>`
  return `<mxCell id="${id}" style="${style}" edge="1" parent="1" source="${source}" target="${target}">${geometry}</mxCell>`
}
const SHAPES = ['rounded=1;', 'ellipse;', 'rhombus;', 'triangle;direction=north;', 'triangle;direction=west;', 'parallelogram;flipH=1;', 'container=1;', 'swimlane;', 'group;', 'text;', 'shape=mxgraph.basic.star;', 'pairdrawType=RECTANGLE;pairdrawCornerRadius=4;', 'pairdrawType=ELLIPSE;']
const PAINTS = ['', 'html=1;', 'rotation=15;', 'flipH=1;', 'flipV=1;rotation=90;', 'fillColor=#ff0000;strokeColor=#00ff00;strokeWidth=2;', 'dashed=1;dashPattern=2 4;', 'fontStyle=3;fontSize=20;align=right;']

for (let n = 0; n < 120; n++) {
  const vertices: string[] = []
  const edges: string[] = []
  const count = 2 + int(4)
  for (let i = 0; i < count; i++) {
    vertices.push(
      vertex(
        `v${i + 1}`,
        pick(SHAPES) + pick(PAINTS),
        [int(400), int(300), 20 + int(150), 20 + int(100)],
        pick(VALUES)
      )
    )
  }
  for (let i = 0; i < int(3); i++) {
    edges.push(
      edge(
        `e${i + 1}`,
        pick(['edgeStyle=orthogonalEdgeStyle;', 'curved=1;', 'endArrow=block;startArrow=open;', '']),
        `v${1 + int(count)}`,
        `v${1 + int(count)}`,
        Array.from({ length: int(3) }, () => [int(400), int(300)])
      )
    )
  }
  const source = `<mxfile><diagram id="p" name="Flow"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/>${[
    ...vertices,
    ...edges
  ].join('')}</root></mxGraphModel></diagram></mxfile>`
  writeDoc(source)
  if (random() < 0.25) writeDoc(source, { reread: false })
}

// --- graphs the script builds itself ------------------------------------------------------------
const PAGE = '0:2'
const node = (type: string, parent: string, overrides: Op = {}): Op => ({
  op: 'createNode',
  type,
  parent,
  overrides
})
const solid = (r: number, g: number, b: number, a = 1): Op => ({
  type: 'SOLID',
  color: { r, g, b, a },
  opacity: 1,
  visible: true
})

const card: Op[] = [
  node('FRAME', PAGE, {
    name: 'Card',
    x: 0,
    y: 0,
    width: 320,
    height: 200,
    fills: [solid(1, 1, 1)],
    strokes: [{ ...solid(0.2, 0.2, 0.2), weight: 2, align: 'CENTER', dashPattern: [4, 2] }]
  }),
  node('RECTANGLE', '0:3', { name: 'Accent', x: 24, y: 24, width: 80, height: 40, cornerRadius: 8, fills: [solid(0.1, 0.4, 0.9)] }),
  node('ELLIPSE', '0:3', { name: 'Dot', x: 120, y: 24, width: 40, height: 40, fills: [], strokes: [] }),
  node('TEXT', '0:3', {
    name: 'Label',
    x: 24,
    y: 90,
    width: 150,
    height: 60,
    text: 'Hello  world\nLine <two> & "q"\u00a0end',
    fontSize: 14,
    fontFamily: 'Inter',
    fontWeight: 700,
    italic: true,
    textDecoration: 'UNDERLINE',
    fills: [solid(0, 0, 0)]
  })
]
add(...card, { op: 'drawioWrite' })
add(...card, { op: 'drawioWrite', pageIds: [PAGE] })
add(...card, { op: 'drawioWrite', pageIds: [] })
add(...card, { op: 'drawioWrite', pageId: PAGE, nodeIds: ['0:3', '0:4'] })
add(...card, { op: 'drawioWrite', pageId: PAGE, nodeIds: [] })
add(...card, { op: 'drawioWrite', pageId: 'nope' })
add(...card, { op: 'drawioWrite', reread: false })
add(...card, { op: 'drawioWrite', pageIds: 'nope' })
add(...card, { op: 'drawioWrite', pageId: PAGE, nodeIds: 'nope' })

// Every FigJam shape, turned and mirrored, with its label.
const SHAPE_TYPES = [
  'SQUARE', 'ROUNDED_RECTANGLE', 'ELLIPSE', 'DIAMOND', 'TRIANGLE_UP', 'TRIANGLE_DOWN',
  'PARALLELOGRAM_RIGHT', 'PARALLELOGRAM_LEFT', 'ENG_DATABASE', 'ENG_QUEUE', 'ENG_FILE',
  'ENG_FOLDER', 'TRAPEZOID', 'PREDEFINED_PROCESS', 'SHIELD', 'DOCUMENT_SINGLE', 'DOCUMENT_MULTIPLE',
  'MANUAL_INPUT', 'HEXAGON', 'CHEVRON', 'PENTAGON', 'OCTAGON', 'STAR', 'PLUS', 'ARROW_LEFT',
  'ARROW_RIGHT', 'SUMMING_JUNCTION', 'OR', 'SPEECH_BUBBLE', 'INTERNAL_STORAGE'
]
for (const [index, type] of SHAPE_TYPES.entries()) {
  add(
    node('SHAPE_WITH_TEXT', PAGE, {
      name: `Shape ${type}`,
      x: (index % 6) * 120,
      y: Math.floor(index / 6) * 120,
      width: 100,
      height: 100,
      shapeWithTextType: type,
      fills: [solid(1, 0.9, 0.6)],
      strokes: [{ ...solid(0, 0, 0), weight: 1, align: 'CENTER', dashPattern: [] }]
    }),
    node('TEXT', `${PAGE}`, { x: 0, y: 0, width: 20, height: 20, text: type }),
    node('RECTANGLE', PAGE, { name: 'Unused', x: 0, y: 0, width: 1, height: 1 }),
    { op: 'drawioWrite' }
  )
  // The label has to be the shape's only child; the stray rectangle above keeps them apart.
  add(node('SHAPE_WITH_TEXT', PAGE, { name: `Turned ${type}`, x: 10, y: 10, width: 100, height: 60, shapeWithTextType: type, rotation: 90, flipX: index % 2 === 0 }), { op: 'drawioWrite', pageId: PAGE })
}
// Every paint and font value, and a hidden layer.
add(
  node('RECTANGLE', PAGE, {
    name: 'Paint & paint; name',
    x: 0,
    y: 0,
    width: 50,
    height: 50,
    visible: false,
    opacity: 0.4,
    fills: [{ type: 'GRADIENT_LINEAR', color: { r: 0, g: 0, b: 0, a: 1 }, gradientStops: [{ color: { r: 1, g: 0, b: 0, a: 0.5 }, position: 0 }], opacity: 0.8, visible: true }],
    strokes: [{ ...solid(0, 0, 1, 0.5), weight: 3, align: 'CENTER', dashPattern: [1, 2, 3] }]
  }),
  node('TEXT', PAGE, {
    text: '',
    fontFamily: 'Geist',
    fontSize: 11,
    fontWeight: 400,
    italic: false,
    textAlignHorizontal: 'RIGHT',
    textAlignVertical: 'BOTTOM',
    fills: [solid(0.2, 0.3, 0.4)]
  }),
  node('TEXT', PAGE, {
    text: 'Runs',
    styleRuns: [
      { start: 0, length: 2, style: { fontWeight: 700, italic: true, textDecoration: 'UNDERLINE', fontSize: 20, fontFamily: 'Mono', fills: [solid(1, 0, 0)] } },
      { start: 2, length: 2, style: { italic: false } }
    ]
  }),
  { op: 'drawioWrite' }
)
// A connector without sublayers is not a draw.io edge.
add(node('CONNECTOR', PAGE, { x: 0, y: 0, width: 10, height: 10 }), { op: 'drawioWrite' })
// Two pages, the second written by its own id.
add(node('RECTANGLE', PAGE, { x: 0, y: 0, width: 10, height: 10 }), { op: 'addPage', name: 'Two' }, node('RECTANGLE', '0:4', { x: 5, y: 5, width: 20, height: 20 }), { op: 'drawioWrite' }, { op: 'drawioWrite', pageIds: ['0:4'] })
// Variables draw.io cannot carry are named in the warnings.
add(
  { op: 'createCollection', name: 'Theme' },
  { op: 'createVariable', name: 'gap', type: 'FLOAT', collectionId: 'VariableCollectionId:1', value: 12 },
  node('RECTANGLE', PAGE, { width: 40, height: 40, boundVariables: { width: 'VariableID:2' } }),
  { op: 'drawioWrite' }
)
add({ op: 'createCollection', name: 'One' }, { op: 'createVariable', name: 'color', type: 'COLOR', collectionId: 'VariableCollectionId:1', value: solid(1, 0, 0) }, { op: 'drawioWrite' })

export const drawioWriteLines = lines
