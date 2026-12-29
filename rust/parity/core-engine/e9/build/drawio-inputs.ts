/**
 * `drawioRead` scripts of the E9 driver (`../../e9.ts`): the repo's `.drawio` fixture, hand documents
 * reaching every builder branch (shapes, edges, labels, layers, groups, rotation, paints), and
 * seeded random diagrams. Appended to `inputs.jsonl` by `build-inputs.ts`.
 */
import { readFileSync } from 'node:fs'
import { deflateRawSync } from 'node:zlib'
import { join } from 'node:path'

type Op = Record<string, unknown>

const lines: string[] = []
const add = (...ops: Op[]) => lines.push(JSON.stringify([{ op: 'editorCreate' }, ...ops]))
const read = (data: string) => add({ op: 'drawioRead', data })

// --- the repo's own fixture ---------------------------------------------------------------------
const fixture = readFileSync(
  join(import.meta.dirname, '../../../../../packages/core/tests/io/formats/drawio/order-flow.drawio'),
  'utf8'
)
read(fixture)

// --- hand documents -----------------------------------------------------------------------------
/** A file whose first page holds `cells`, with draw.io's default layers. */
const file = (cells: string, layers = '<mxCell id="1" parent="0"/>') =>
  `<mxfile><diagram id="p" name="Flow"><mxGraphModel><root><mxCell id="0"/>${layers}${cells}</root></mxGraphModel></diagram></mxfile>`

const vertex = (
  id: string,
  style: string,
  [x, y, w, h]: number[],
  value = '',
  parent = '1',
  extra = ''
) =>
  `<mxCell id="${id}" value="${value}" style="${style}" vertex="1" parent="${parent}"${extra}><mxGeometry x="${x}" y="${y}" width="${w}" height="${h}" as="geometry"/></mxCell>`

const edge = (
  id: string,
  style: string,
  { source = '', target = '', points = [] as number[][], parent = '1', x = 0, value = '' }
) => {
  const geometry =
    points.length > 0
      ? `<mxGeometry x="${x}" relative="1" as="geometry"><Array as="points">${points
          .map(([px, py]) => `<mxPoint x="${px}" y="${py}"/>`)
          .join('')}</Array></mxGeometry>`
      : `<mxGeometry x="${x}" relative="1" as="geometry"/>`
  return `<mxCell id="${id}" value="${value}" style="${style}" edge="1" parent="${parent}"${
    source ? ` source="${source}"` : ''
  }${target ? ` target="${target}"` : ''}>${geometry}</mxCell>`
}

// A label vertex a moved edge stores: its parent is the edge.
const edgeLabel = (id: string, parent: string, style: string, x: number, w = 40, h = 20, value = '') =>
  `<mxCell id="${id}" value="${value}" style="${style}" vertex="1" parent="${parent}"><mxGeometry x="${x}" width="${w}" height="${h}" relative="1" as="geometry"/></mxCell>`

// Every shape branch: plain, rounded, ellipse, rhombus, triangle directions, parallelogram mirror,
// container frame, swimlane section, group, text, a stencil FigJam has no shape for, the written
// rectangle/ellipse kinds, a corner radius, a written name, and floats.
read(
  file(
    [
      vertex('a', 'rounded=1;', [0, 0, 100, 60], 'Rounded'),
      vertex('b', 'ellipse;', [120, 0, 100, 60], 'Ellipse'),
      vertex('c', 'rhombus;', [240, 0, 100, 60], 'Rhombus'),
      vertex('d', 'triangle;direction=north;', [0, 80, 100, 60], 'North'),
      vertex('e', 'triangle;direction=south;', [120, 80, 100, 60], 'South'),
      vertex('f', 'triangle;direction=west;', [240, 80, 100, 60], 'West'),
      vertex('g', 'parallelogram;flipH=1;', [0, 160, 100, 60], 'Mirrored'),
      vertex('h', 'container=1;', [120, 160, 200, 120], 'Frame'),
      vertex('h1', 'text;', [140, 180, 80, 30], 'Inside'),
      vertex('i', 'swimlane;', [0, 300, 200, 100], 'Swim'),
      vertex('j', 'group;', [240, 300, 120, 80], 'Group'),
      vertex('k', 'text;', [380, 0, 100, 40], 'Text'),
      vertex('l', 'shape=mxgraph.basic.star;', [380, 80, 80, 80], 'Star'),
      vertex('m', 'pairdrawType=RECTANGLE;pairdrawCornerRadius=12;', [380, 180, 80, 60], 'Box'),
      vertex('n', 'pairdrawType=ELLIPSE;', [480, 180, 80, 60], 'Oval'),
      vertex('o', 'pairdrawName=He%20llo%3B%20there;text;', [480, 260, 80, 40], 'Label'),
      vertex('p', 'shape=image;', [0.5, 400.25, 0.125, 0.75], 'Float')
    ].join('')
  )
)

// Every paint and font branch.
read(
  file(
    [
      vertex(
        'a',
        'fillColor=#dae8fc;strokeColor=#6c8ebf;strokeWidth=2;dashed=1;fillOpacity=50;strokeOpacity=25;opacity=80;',
        [0, 0, 100, 60],
        'Painted'
      ),
      vertex(
        'b',
        'fillColor=none;strokeColor=none;fontStyle=7;fontSize=18;fontColor=#ff0000;fontFamily=Georgia;align=left;verticalAlign=top;',
        [120, 0, 100, 60],
        'Styled'
      ),
      vertex('c', 'dashed=1;dashPattern=1 2 3;strokeWidth=3;', [240, 0, 100, 60], 'Dashed'),
      vertex('d', 'fontFamily=No%20Such%20Font;fontSize=9;', [360, 0, 100, 60], 'Font')
    ].join('')
  )
)

// Every edge branch: elbow points, a curve, a straight edge with exit and entry shares, a free
// end, arrowheads, labels on the edge and a moved label vertex past it.
read(
  file(
    [
      vertex('a', 'rounded=1;', [0, 0, 100, 60], 'A'),
      vertex('b', 'rhombus;', [300, 200, 100, 60], 'B'),
      edge('e1', 'edgeStyle=orthogonalEdgeStyle;', {
        source: 'a',
        target: 'b',
        points: [
          [150, 30],
          [150, 230]
        ]
      }),
      edge('e2', 'curved=1;endArrow=block;startArrow=open;', { source: 'a', target: 'b', points: [[200, 30]] }),
      edge('e3', 'exitX=1;exitY=0.5;entryX=0;entryY=0.5;', { source: 'a', target: 'b' }),
      edge('e4', 'endArrow=none;startArrow=diamond;', { source: 'a', target: 'b', value: 'Named' }),
      edge('e5', 'strokeColor=#00ff00;strokeWidth=3;dashed=1;endFill=0;', {
        value: 'Labelled',
        x: -0.5
      }),
      edgeLabel('l1', 'e5', 'fontStyle=1;fontSize=20;', 0.25, 40, 20, 'Moved'),
      edgeLabel('l2', 'e5', 'fontStyle=2;', 0.75, 30, 20, 'Second'),
      edge('e6', 'endArrow=oval;startArrow=none;', { source: 'a', target: 'b' })
    ].join('')
  )
)

// HTML labels: whitespace, blocks, breaks, inline tags, inline CSS, white-space.
read(
  file(
    vertex(
      'a',
      'html=1;whiteSpace=wrap;fontStyle=5;fontSize=14;',
      [0, 0, 160, 80],
      'A  b <b>bold</b><br><i>it</i><u>under</u><div><p>x</p></div><span style="color:#ff0000;font-weight:600">red</span><font color="#00ff00" face="Courier">font</font><span style="white-space: pre">  keep  </span>'
    ) +
      vertex('b', 'html=1;', [180, 0, 100, 60], '&lt;not html&gt;') +
      vertex('c', 'html=0;', [300, 0, 100, 60], '<b>plain</b>')
  )
)

// Layers: one hidden and locked layer becomes a group; several each become one.
read(
  file(
    vertex('a', 'rounded=1;', [0, 0, 100, 60], 'A'),
    '<mxCell id="1" parent="0" visible="0" locked="1"/><mxCell id="2" parent="0"/>'
  ).replace(
    '</root>',
    '<mxCell id="b" style="text;" value="B" vertex="1" parent="2"><mxGeometry x="20" y="20" width="80" height="40" as="geometry"/></mxCell></root>'
  )
)
read(
  `<mxfile><diagram id="p" name="Two"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0" value="One"/><mxCell id="2" parent="0" value="Two"/><mxCell id="a" style="ellipse;" value="A" vertex="1" parent="1"><mxGeometry x="0" y="0" width="100" height="60" as="geometry"/></mxCell><mxCell id="b" style="text;" value="B" vertex="1" parent="2"><mxGeometry x="0" y="80" width="100" height="40" as="geometry"/></mxCell></root></mxGraphModel></diagram></mxfile>`
)

// Cells listed before their parent, and rotation and mirrors.
read(
  file(
    [
      vertex('child', 'rounded=1;', [10, 10, 80, 50], 'Child', 'parent'),
      vertex('parent', 'container=1;', [100, 50, 200, 150], 'Parent'),
      vertex('r', 'rounded=1;rotation=30;', [0, 250, 100, 60], 'Turned'),
      vertex('fx', 'rounded=1;flipH=1;', [150, 250, 100, 60], 'Mirrored'),
      vertex('fy', 'rounded=1;flipV=1;rotation=45;', [300, 250, 100, 60], 'Both')
    ].join('')
  )
)

// Two pages, an unreadable page, an empty file and files that hold no diagram.
read(
  `<mxfile><diagram id="p" name="One"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="a" style="rounded=1;" value="A" vertex="1" parent="1"><mxGeometry x="0" y="0" width="100" height="60" as="geometry"/></mxCell></root></mxGraphModel></diagram><diagram id="q" name="Two"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="b" style="text;" value="B" vertex="1" parent="1"><mxGeometry x="10" y="10" width="80" height="40" as="geometry"/></mxCell></root></mxGraphModel></diagram></mxfile>`
)
read('<mxfile><diagram id="x" name="Broken">%%%</diagram></mxfile>')
read('<mxfile/>')
read('<svg xmlns="http://www.w3.org/2000/svg"/>')
read('')
read('<mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/></root></mxGraphModel>')
read('<mxfile><diagram id="p"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/></root></mxGraphModel></diagram></mxfile>')

// Argument errors.
add({ op: 'drawioRead' })
add({ op: 'drawioRead', data: 3 })
add({ op: 'drawioRead', data: null })

// --- PNG and SVG exports with an embedded diagram -----------------------------------------------
const latin1 = (text: string) => Uint8Array.from(text, (c) => c.charCodeAt(0))
const NUL = '\u0000'
const concat = (parts: Uint8Array[]) => {
  const out = new Uint8Array(parts.reduce((n, part) => n + part.length, 0))
  let offset = 0
  for (const part of parts) {
    out.set(part, offset)
    offset += part.length
  }
  return out
}
const chunk = (type: string, data: Uint8Array) => {
  const out = new Uint8Array(12 + data.length)
  new DataView(out.buffer).setUint32(0, data.length)
  out.set(latin1(type), 4)
  out.set(data, 8)
  return out
}
const png = (...chunks: Uint8Array[]) =>
  concat([
    Uint8Array.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', Uint8Array.from([0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0])),
    ...chunks,
    chunk('IEND', new Uint8Array())
  ])
const zlib = (text: string) =>
  concat([Uint8Array.from([0x78, 0xda]), deflateRawSync(latin1(text), { level: 9 })])
const embedded = `<mxfile><diagram id="x" name="Embedded ✓"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="a" style="rounded=1;" value="A" vertex="1" parent="1"><mxGeometry x="4" y="5" width="100" height="60" as="geometry"/></mxCell></root></mxGraphModel></diagram></mxfile>`
const bytes = (data: Uint8Array) => add({ op: 'drawioRead', bytes: Buffer.from(data).toString('base64') })
const textBytes = (text: string) => bytes(new TextEncoder().encode(text))

bytes(png(chunk('tEXt', latin1(`mxfile${NUL}${encodeURIComponent(embedded)}`))))
bytes(png(chunk('tEXt', latin1(`Software${NUL}paint.net`))))
bytes(png(chunk('zTXt', concat([latin1(`mxfile${NUL}${NUL}`), zlib(encodeURIComponent(embedded))]))))
bytes(
  png(
    chunk('iTXt', concat([latin1(`mxfile${NUL}${String.fromCharCode(1)}${NUL}${NUL}${NUL}`), zlib(encodeURIComponent(embedded))]))
  )
)
textBytes('<mxfile><diagram id="p" name="Plain"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/></root></mxGraphModel></diagram></mxfile>')
const escaped = embedded.replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;')
textBytes(`<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" content="${escaped}"><rect/></svg>`)
textBytes(
  `<svg xmlns="http://www.w3.org/2000/svg" content="${encodeURIComponent(embedded)}"><rect/></svg>`
)
textBytes(
  `<svg xmlns="http://www.w3.org/2000/svg" content="${Buffer.from(embedded).toString('base64')}"><rect/></svg>`
)
textBytes('<svg xmlns="http://www.w3.org/2000/svg"/>')
textBytes('<svg xmlns="http://www.w3.org/2000/svg" content="not a diagram"/>')
bytes(new Uint8Array())
add({ op: 'drawioRead', bytes: '%%%' })
add({ op: 'drawioRead', bytes: 3 })

// --- seeded diagrams ----------------------------------------------------------------------------
/** mulberry32, as `build-html-inputs.ts` uses. */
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

const SEED = 20261216
const random = mulberry32(SEED)
const int = (n: number) => Math.floor(random() * n)
const pick = <T,>(items: readonly T[]): T => items[int(items.length)] as T

const SHAPES = [
  'rounded=1;',
  'ellipse;',
  'rhombus;',
  'triangle;direction=north;',
  'triangle;direction=south;',
  'triangle;direction=west;',
  'parallelogram;flipH=1;',
  'container=1;',
  'swimlane;',
  'group;',
  'text;',
  'shape=mxgraph.basic.pentagon;',
  'shape=mxgraph.basic.star;',
  'pairdrawType=RECTANGLE;',
  'pairdrawType=ELLIPSE;',
  'shape=image;',
  'shape=mxgraph.unknown.thing;'
]
const PAINTS = [
  '',
  'fillColor=#dae8fc;strokeColor=#6c8ebf;',
  'fillColor=none;',
  'strokeColor=none;',
  'dashed=1;',
  'strokeWidth=4;',
  'fillOpacity=30;strokeOpacity=60;opacity=50;',
  'fontStyle=7;fontSize=20;fontColor=#336699;fontFamily=Georgia;',
  'align=left;verticalAlign=bottom;',
  'html=1;',
  'rotation=15;',
  'flipH=1;',
  'flipV=1;rotation=90;',
  'pairdrawName=Seeded%20name;',
  'pairdrawCornerRadius=9;'
]
const EDGE_PAINTS = [
  '',
  'edgeStyle=orthogonalEdgeStyle;',
  'curved=1;',
  'endArrow=block;startArrow=open;',
  'endArrow=none;endFill=0;',
  'dashed=1;strokeWidth=2;strokeColor=#ff0000;'
]
const VALUES = ['', 'A', 'Hello', 'A  b', '<b>x</b>', '<div>y</div>', 'Line<br>two', '&amp;lt;']

for (let n = 0; n < 100; n++) {
  const layers = 1 + int(2)
  const layerCells = Array.from(
    { length: layers },
    (_, index) => `<mxCell id="${index + 1}" parent="0" value="Layer ${index + 1}"/>`
  ).join('')
  const vertices: string[] = []
  const edges: string[] = []
  let id = 0
  const count = 2 + int(5)
  for (let i = 0; i < count; i++) {
    const cellId = `v${++id}`
    vertices.push(
      vertex(
        cellId,
        pick(SHAPES) + pick(PAINTS),
        [int(400), int(300), 20 + int(150), 20 + int(100)],
        pick(VALUES),
        layers > 1 ? String(1 + int(layers)) : '1'
      )
    )
  }
  for (let i = 0; i < int(4); i++) {
    const source = `v${1 + int(id)}`
    const target = `v${1 + int(id)}`
    const points = Array.from({ length: int(3) }, () => [int(400), int(300)])
    edges.push(
      edge(`e${++id}`, pick(EDGE_PAINTS), {
        source,
        target,
        points,
        value: pick(VALUES),
        x: pick([0, 0.5, -0.5, 1, -1])
      })
    )
  }
  // Some cells sit before their parent, as draw.io allows.
  const cells = [...vertices, ...edges]
  if (random() < 0.3) cells.reverse()
  read(file(cells.join(''), layerCells))
}

export const drawioLines = lines
