/**
 * Writes `inputs.jsonl` for the mermaid layers driver: every parse recording wrapped as an
 * `addFlowchart` script, hand scripts for the builder's own paths (styles, shapes, placement,
 * parents, several diagrams) and seeded generated flowcharts.
 *
 * Usage (Bun): bun rust/parity/mermaid/layers/build-inputs.ts > rust/parity/mermaid/layers/inputs.jsonl
 */
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

const here = import.meta.dirname

function script(ops: unknown[]): string {
  return JSON.stringify(ops)
}

const address = (text: string, extra: Record<string, unknown> = {}): string =>
  script([{ op: 'addFlowchart', text, ...extra }])

const cases: string[] = []

// Every recorded parse input goes through the builder, errors and all.
const parseInputs = join(here, '../parse/inputs.jsonl')
if (existsSync(parseInputs)) {
  for (const line of readFileSync(parseInputs, 'utf8').split('\n')) {
    if (line.trim() === '') continue
    const entry = JSON.parse(line) as { fn: string; args: [string] }
    cases.push(address(entry.args[0]))
  }
}

const SHAPE_NAMES = [
  'rect',
  'rounded',
  'stadium',
  'fr-rect',
  'cyl',
  'lin-cyl',
  'datastore',
  'h-cyl',
  'folder',
  'circle',
  'dbl-circ',
  'sm-circ',
  'fr-circ',
  'f-circ',
  'cross-circ',
  'ellipse',
  'diam',
  'hex',
  'lean-r',
  'lean-l',
  'trap-b',
  'trap-t',
  'tri',
  'flip-tri',
  'doc',
  'lin-doc',
  'tag-doc',
  'docs',
  'sl-rect',
  'win-pane',
  'notch-pent',
  'delay',
  'odd',
  'flag',
  'text',
  'notch-rect',
  'lin-rect',
  'div-rect',
  'st-rect',
  'tag-rect',
  'bow-rect',
  'curv-trap',
  'fork',
  'hourglass',
  'brace',
  'brace-r',
  'braces',
  'bolt',
  'bang',
  'cloud',
  'bucket',
  'console',
  'browser',
  'person',
  'tag-rect'
]

const HAND: string[] = [
  // Every figJamShape entry, then every connector cap and stroke form.
  [
    'flowchart TB',
    ...SHAPE_NAMES.map((shape, index) => `S${index}@{ shape: ${shape}, label: "Shape ${index}" }`)
  ].join('\n'),
  'flowchart LR\nA --> B\nB <--> C\nC o--o D\nD x--x E\nE -.-> F\nF ==> G\nG --- H\nH ~~~ I',
  'flowchart TB\nA ==> B\nB ==> C\nC -.-> D\nD -.-> E',
  'flowchart TB\nA -- yes --> B\nA -- "two words" --> C\nA --- D',
  // Styles: classDef default, classes, own styles, transparent and none, bad values.
  'flowchart TB\nclassDef default fill:#eee,stroke:#333,stroke-width:3px\nclassDef hot fill:#f96,stroke:#f00,stroke-dasharray:4 2,color:#fff\nA[Hot]:::hot --> B[Cold]\nstyle B fill:none,stroke:transparent\nstyle A stroke-width:0\nstyle B color:#0f0',
  'flowchart TB\nclassDef a fill:#bbf\nclassDef b stroke:#0f0\nA:::a --> B:::b\nclass A b\nstyle B fill:#ff0 !important\nstyle A stroke-dasharray:0 0',
  'flowchart TB\nA --> B\nstyle A fill:not-a-color,stroke-width:-1px\nstyle B stroke-dasharray:2px,4px,6',
  // Subgraphs: nested, styles, titles, direction ignored, members spread over sections.
  'flowchart TB\nsubgraph Outer[Outer title]\nsubgraph Inner\nA --> B\nend\nC\nend\nB --> C\nD --> A',
  'flowchart LR\nsubgraph one[One]\nclassDef tone fill:#f9f,stroke:#333\nclass A tone\nA\nstyle B stroke:#f00\nend\nsubgraph two\nB\nend\nsubgraph three\nC\nend\nA --> B --> C --> A',
  'flowchart BT\nsubgraph S\nA\nend\nB --> A',
  'flowchart TB\nsubgraph A\nsubgraph B\nsubgraph C\nX\nend\nY\nend\nZ\nend\nX --> Z',
  // Labels and text.
  'flowchart TB\nA["**bold** and *italic*"] --> B["line <br> break"]\nB --> C["&amp; &lt; &gt;"]',
  'flowchart TB\nA["`**markdown** label`"] --> B[plain]',
  'flowchart TB\nA[ ] --> B[  ]',
  'flowchart TB\nA@{ shape: text, label: "just text" } --> B[Box]',
  // Placement and parents.
  address('flowchart LR\nA[Start] --> B[End]'),
  script([{ op: 'addFlowchart', text: 'flowchart LR\nA --> B', placement: { topLeft: { x: 120, y: 40 } } }]),
  script([{ op: 'addFlowchart', text: 'flowchart TB\nA --> B', placement: { center: { x: 0, y: 0 } } }]),
  script([{ op: 'addFlowchart', text: 'flowchart TB\nA --> B', placement: { topLeft: { x: -50.5, y: 12.25 } } }]),
  script([{ op: 'addFlowchart', text: 'flowchart TB\nA --> B', parent: '0:99' }]),
  script([{ op: 'addFlowchart', text: 'flowchart TB\nA --> B', placement: { middle: { x: 0, y: 0 } } }]),
  // A frame parent, then a diagram inside it.
  script([
    { op: 'createNode', type: 'FRAME', parent: '0:1' },
    {
      op: 'updateNode',
      id: '0:3',
      changes: { x: 40, y: 30, width: 500, height: 400, rotation: 15 }
    },
    { op: 'addFlowchart', text: 'flowchart LR\nA --> B\nB --> C', parent: '0:3' }
  ]),
  // Two diagrams on one graph, the second placed by its centre.
  script([
    { op: 'addFlowchart', text: 'flowchart LR\nA --> B' },
    {
      op: 'addFlowchart',
      text: 'flowchart TB\nC --> D',
      placement: { center: { x: 300, y: 300 } }
    }
  ]),
  // The documented tool example.
  address('flowchart LR\\n  A[Start] --> B{Ready?}'),
  'flowchart TD\nA[Start] --> B{Is it?}\nB -->|Yes| C[OK]\nB -->|No| D[End]\nC --> D',
  // Sections that hold no members, and edges to a subgraph id.
  'flowchart TB\nsubgraph Empty\nend\nA --> B',
  'flowchart TB\nsubgraph S\nA\nend\nA --> S'
]

for (const entry of HAND) {
  if (entry.trimStart().startsWith('[')) cases.push(entry)
  else cases.push(address(entry))
}

function mulberry32(seed: number): () => number {
  let state = seed >>> 0
  return () => {
    state = (state + 0x6d2b79f5) >>> 0
    let t = state
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

const next = mulberry32(20261224)
const pick = <T>(values: readonly T[]): T => values[Math.floor(next() * values.length)]
const SHAPES = [
  '[Label]',
  '(Round)',
  '([Stadium])',
  '[[Sub]]',
  '[(Cyl)]',
  '((Circle))',
  '{Choice}',
  '{{Hex}}',
  '>Odd]',
  '[/Lean/]',
  '[\\Trap\\]',
  '[(Data)]',
  '[\\Trap/]',
  '{{Hexagon}}',
  '[Document]'
]
const EDGES = ['-->', '---', '-- text -->', '-.->', '==>', '~~~', '<-->', 'o--o', 'x--x', '--->', '====>']
const DIRECTIONS = ['TB', 'BT', 'LR', 'RL']
const STYLES = [
  'fill:#f9f,stroke:#333',
  'fill:#bbf,color:#fff',
  'stroke:#f00,stroke-width:2px',
  'fill:transparent,stroke:#0f0,stroke-dasharray:6 3',
  "fill:#123456,stroke:#abcdef,stroke-width:8,color:#fedcba"
]

function generated(index: number): string {
  const direction = pick(DIRECTIONS)
  const lines: string[] = [`flowchart ${direction}`]
  const ids = ['A', 'B', 'C', 'D', 'E', 'F']
  const count = 1 + Math.floor(next() * 6)
  for (let node = 0; node < count; node++) {
    const id = ids[node] ?? `N${node}`
    lines.push(`${id}${pick(SHAPES)}`)
  }
  for (let edge = 0; edge < Math.floor(next() * 8); edge++) {
    const from = pick(ids.slice(0, count))
    const to = pick(ids.slice(0, count))
    lines.push(`${from} ${pick(EDGES)} ${to}`)
  }
  const subgraphs = Math.floor(next() * 3)
  for (let group = 0; group < subgraphs; group++) {
    const members = ids
      .slice(group * 2, group * 2 + 1 + Math.floor(next() * 2))
      .filter((id) => ids.indexOf(id) < count)
    if (members.length === 0) continue
    const head = next() < 0.5 ? `subgraph G${group}` : `subgraph G${group}[Group ${group}]`
    lines.push(head, next() < 0.3 ? `direction ${pick(DIRECTIONS)}` : '', members.join('\n'), 'end')
  }
  if (next() < 0.5) lines.push(`classDef tone ${pick(STYLES)}`)
  if (next() < 0.5) lines.push(`class ${pick(ids.slice(0, count))} tone`)
  if (next() < 0.5) lines.push(`style ${pick(ids.slice(0, count))} ${pick(STYLES)}`)
  if (next() < 0.5) lines.push(`linkStyle ${Math.floor(next() * 8)} ${pick(STYLES)}`)
  if (next() < 0.2) lines.push('%% generated comment')
  if (next() < 0.15) lines.push(`title generated ${index}`)
  return lines.filter((line) => line !== '').join('\n')
}

for (let index = 0; index < 240; index++) {
  const text = generated(index)
  const placement =
    index % 7 === 6
      ? { placement: { center: { x: index * 3, y: -index } } }
      : index % 11 === 10
        ? { placement: { topLeft: { x: index, y: index / 2 } } }
        : {}
  cases.push(script([{ op: 'addFlowchart', text, ...placement }]))
}

for (const entry of cases) {
  console.log(JSON.stringify({ fn: 'runMermaidLayers', args: [entry] }))
}
