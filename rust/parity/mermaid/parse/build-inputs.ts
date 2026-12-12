/**
 * Writes `inputs.jsonl` for the mermaid parse driver: hand flowcharts for every shape, edge,
 * subgraph, style and error form, then seeded generated graphs.
 *
 * Usage (Bun): bun rust/parity/mermaid/parse/build-inputs.ts > rust/parity/mermaid/parse/inputs.jsonl
 */
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'

const here = import.meta.dirname
const fixture = (name: string): string | null => {
  const path = join(here, '../../fixtures', name)
  return existsSync(path) ? readFileSync(path, 'utf8') : null
}

const HAND: string[] = [
  'flowchart TB\nA-->B',
  'graph LR\nA[Start] --> B{Choice}\nB -->|yes| C(End)\nB -->|no| D((Circle))',
  'flowchart TD\nA([Stadium]) --> B[[Subroutine]] --> C[(Cylinder)] --> D[[[?]]]',
  'flowchart TB\nA>Odd] --> B(fr) --> C{{Hex}} --> D[/Lean/] --> E[\\Trap\\]',
  'flowchart TB\nA-- text -->B\nA-.->C\nA==>D\nA~~~E\nA<-->F\nA o--o G\nA x--x H',
  'flowchart TB\nA --> B & C & D\nA & B --> E',
  'flowchart TB\nsubgraph one\nA\nend\nsubgraph two\ndirection LR\nB\nend\nA-->B',
  'flowchart TB\nsubgraph Outer\nsubgraph Inner\nA\nend\nend',
  'flowchart TB\nsubgraph id[Title]\nA\nend',
  'flowchart TB\nsubgraph Some title\nA\nend',
  'flowchart TB\nA-->B\nlinkStyle default stroke:#f00\nlinkStyle 0 stroke:#0f0',
  'flowchart TB\nA-->B-->C\nlinkStyle 5 stroke:#f00',
  'flowchart TB\nclassDef foo fill:#f9f,stroke:#333\nclass A,B foo\nA-->B',
  'flowchart TB\nA-->B\nstyle A fill:#f9f,stroke:#333\nstyle B fill:#bbf',
  'flowchart TB\nclick A href "https://example.com"\nclick B "https://example.com" "blank"',
  'flowchart TB\naccTitle: Accessible title\naccDescr: Accessible description\nA-->B',
  '---\ntitle: A title\n---\nflowchart TB\nA-->B',
  '%% a comment\nflowchart TB\nA-->B',
  'flowchart TB\nA["Label <br> line"] --> B["Hello &amp; bye"]',
  'flowchart TB\nA["**bold**"]:::note\nclassDef note fill:#ff0',
  'flowchart TB\nA --> B\n%%{init: {"theme": "dark"}}%%\nB --> C',
  'flowchart TB\nA@{ shape: circle, label: "Round" } --> B@{ shape: rect }',
  'flowchart TB\nA@{ shape: nope }',
  'flowchart TB\nA-->B\nlinkStyle -1 stroke:#f00',
  'flowchart TB\nA -->',
  'not a diagram',
  '',
  // The grammar's error line cuts at a UTF-16 code-unit boundary, splitting this surrogate pair
  // (held-out 2026-12-12); the message keeps the lone high surrogate.
  'line1\nline2emoji 👍🏽 mix',
  'flowchart TB\nA --> B\nA e1@--> C',
  'flowchart RL\nA --> B',
  'flowchart BT\nA --> B',
  'flowchart TB\nsubgraph A\nsubgraph B\nX\nend\nend\nsubgraph B\nY\nend'
]
const fixtures = ['flowchart.mmd', 'flowchart-subgraphs.mmd', 'flowchart-styles.mmd']
for (const name of fixtures) {
  const text = fixture(name)
  if (text !== null) HAND.push(text)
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

const next = mulberry32(20261223)
const pick = <T>(values: readonly T[]): T => values[Math.floor(next() * values.length)]
const SHAPES = ['[Label]', '(Round)', '([Stadium])', '[[Sub]]', '[(Cyl)]', '((Circle))', '{Choice}', '{{Hex}}', '>Odd]', '[/Lean/]', '[\\Trap\\]']
const EDGES = ['-->', '---', '-- text -->', '-.->', '==>', '~~~', '<-->', 'o--o', 'x--x', '--->', '====>']
const DIRECTIONS = ['TB', 'BT', 'LR', 'RL']
const STYLES = ['fill:#f9f,stroke:#333', 'fill:#bbf,color:#fff', 'stroke:#f00,stroke-width:2px']

function generated(index: number): string {
  const direction = pick(DIRECTIONS)
  const lines: string[] = [`flowchart ${direction}`]
  const ids = ['A', 'B', 'C', 'D', 'E', 'F']
  const count = 1 + Math.floor(next() * 5)
  for (let node = 0; node < count; node++) {
    const id = ids[node] ?? `N${node}`
    lines.push(`${id}${pick(SHAPES)}`)
  }
  for (let edge = 0; edge < 1 + Math.floor(next() * 7); edge++) {
    const from = pick(ids.slice(0, count))
    const to = pick(ids.slice(0, count))
    lines.push(`${from} ${pick(EDGES)} ${to}`)
  }
  if (next() < 0.4) {
    const members = ids.slice(0, 1 + Math.floor(next() * count)).join('\n')
    const head = next() < 0.5 ? 'subgraph One' : 'subgraph One[Title]'
    lines.push(head, next() < 0.3 ? `direction ${pick(DIRECTIONS)}` : '', members, 'end')
  }
  if (next() < 0.4) lines.push(`classDef tone ${pick(STYLES)}`, `class ${pick(ids.slice(0, count))} tone`)
  if (next() < 0.4) lines.push(`style ${pick(ids.slice(0, count))} ${pick(STYLES)}`)
  if (next() < 0.4) lines.push(`linkStyle ${Math.floor(next() * 8)} ${pick(STYLES)}`)
  if (next() < 0.2) lines.push('%% generated comment')
  if (index % 17 === 16) lines.push('A -->')
  return lines.filter((line) => line !== '').join('\n')
}

const cases = [...HAND]
for (let index = 0; index < 300; index++) cases.push(generated(index))
for (const source of cases) {
  console.log(JSON.stringify({ fn: 'runMermaidParse', args: [source] }))
}
