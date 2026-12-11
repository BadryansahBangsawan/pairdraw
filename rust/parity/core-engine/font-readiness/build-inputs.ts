/**
 * Writes `font-readiness/inputs.jsonl` for the font readiness driver (`../font-readiness.ts`):
 * one `{"fn":"runFontReadinessScript","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts: argument errors, then pages of text layers whose faces are bundled
 *    (every Inter weight and slant, Noto Naskh Arabic), named apart from their weight, missing
 *    (families no source has), set by style runs, empty or odd weights, sorted by family and
 *    name with `localeCompare`, read from several roots at once;
 * 2. generated scripts (seed `SEED`): random text layers in random frames, read from random roots;
 * 3. the fixture snapshots of `../../scene-graph/spatial/inputs.jsonl` (their `loadSnapshot` op),
 *    read from every page and from the document root.
 *
 * Left out, as the Rust port refuses them (`Unported`): a face of a CSS generic family, and a
 * face of a bundled family (Inter, Noto Naskh Arabic, Pairdraw Emoji Metrics) in a style the
 * bundle lacks, whose outcome depends on the font files and on what the process loaded before.
 *
 * Usage: node --import=<tsx loader> rust/parity/core-engine/font-readiness/build-inputs.ts
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { collectNodeFontFaces } from '../../../../packages/core/src/text/requirements/collect.ts'
import { isGenericFontFamily } from '../../../../packages/scene-graph/src/css/text.ts'
import type { SceneNode } from '../../../../packages/scene-graph/src/types.ts'
import { prng } from '../../scene-graph/core/generate.ts'

type Op = Record<string, unknown>

const SEED = 20261217
const GENERATED = 120
const P = '0:2'

const here = import.meta.dirname

const BUNDLED_FAMILIES = new Set(['Inter', 'Noto Naskh Arabic', 'Pairdraw Emoji Metrics'])
const WEIGHTS = ['Thin', 'ExtraLight', 'Light', 'Regular', 'Medium', 'SemiBold', 'Bold', 'ExtraBold', 'Black']
const BUNDLED_KEYS = new Set([
  ...WEIGHTS.map((w) => `Inter|${w}`),
  ...WEIGHTS.map((w) => `Inter|${w} Italic`),
  'Noto Naskh Arabic|Regular',
  'Pairdraw Emoji Metrics|Regular'
])

/** Whether the Rust port answers for this node: no generic family, no unbundled bundled face. */
function ported(node: Pick<SceneNode, 'type'> & Partial<SceneNode>): boolean {
  if (node.type !== 'TEXT') return true
  const full = { fontFamily: 'Inter', fontWeight: 400, italic: false, fontStyle: null, styleRuns: [], text: '', ...node }
  return collectNodeFontFaces(full as SceneNode).every(
    ({ family, style }) =>
      !isGenericFontFamily(family) && (!BUNDLED_FAMILIES.has(family) || BUNDLED_KEYS.has(`${family}|${style}`))
  )
}

const text = (parent: string, overrides: Op): Op => ({ op: 'createNode', type: 'TEXT', parent, overrides })
const frame = (parent: string, overrides: Op = {}): Op => ({ op: 'createNode', type: 'FRAME', parent, overrides })
const readiness = (rootIds?: unknown): Op => (rootIds === undefined ? { op: 'fontReadiness' } : { op: 'fontReadiness', rootIds })
const run = (start: number, length: number, style: Op): Op => ({ start, length, style })

const HAND: Op[][] = [
  // Arguments: none, empty, missing ids, a wrong type.
  [readiness(), readiness([]), readiness(['nope']), readiness([P]), readiness('0:2'), readiness([3]), readiness(['0:1'])],
  // Every bundled Inter face, upright and italic, named as Figma names them.
  [
    ...WEIGHTS.flatMap((_, i) => [
      text(P, { name: `w${i}`, text: 'Hello', fontFamily: 'Inter', fontWeight: (i + 1) * 100 }),
      text(P, { name: `i${i}`, text: 'Hello', fontFamily: 'Inter', fontWeight: (i + 1) * 100, italic: true })
    ]),
    readiness([P]),
    readiness(['0:1'])
  ],
  // Names that spell the weight, missing families, an empty family, odd weights.
  [
    text(P, { name: 'Semi', text: 'a', fontFamily: 'Inter', fontWeight: 600, fontStyle: 'Semi Bold' }),
    text(P, { name: 'Semi2', text: 'b', fontFamily: 'Inter', fontWeight: 600, fontStyle: 'semibold' }),
    text(P, { name: 'Italic', text: 'c', fontFamily: 'Inter', fontWeight: 400, italic: true, fontStyle: 'Italic' }),
    text(P, { name: 'Galada', text: 'd', fontFamily: 'Galada' }),
    text(P, { name: 'Galada Bold', text: 'd', fontFamily: 'Galada', fontWeight: 700, fontStyle: 'Bold' }),
    text(P, { name: 'Book', text: 'e', fontFamily: 'Circular', fontWeight: 450, fontStyle: 'Book' }),
    text(P, { name: 'Empty family', text: 'f', fontFamily: '' }),
    text(P, { name: 'Zero weight', text: 'g', fontFamily: 'Geist', fontWeight: 0 }),
    text(P, { name: 'Heavy', text: 'h', fontFamily: 'Geist', fontWeight: 1000 }),
    text(P, { name: 'Light-ish', text: 'i', fontFamily: 'Geist', fontWeight: 349 }),
    text(P, { name: 'Light-ish', text: 'j', fontFamily: 'Geist', fontWeight: 351, italic: true }),
    text(P, { name: 'Empty style', text: 'k', fontFamily: 'Geist', fontStyle: '' }),
    readiness([P])
  ],
  // Style runs: their own family, weight, slant and name, and one that only sets a size.
  [
    text(P, {
      name: 'Runs',
      text: 'Hello brave new world',
      fontFamily: 'Inter',
      styleRuns: [
        run(0, 5, { fontWeight: 700 }),
        run(6, 5, { fontFamily: 'JetBrains Mono', fontWeight: 500 }),
        run(12, 3, { italic: true }),
        run(16, 5, { fontFamily: 'Galada', fontStyle: 'Display' }),
        run(1, 1, { fontSize: 30 })
      ]
    }),
    text(P, {
      name: 'Named runs',
      text: 'abc',
      fontFamily: 'Geist',
      fontStyle: 'Book',
      styleRuns: [run(0, 1, { fontWeight: 700 }), run(1, 1, { fontStyle: 'Retina' }), run(2, 1, { fontFamily: 'Inter' })]
    }),
    readiness([P])
  ],
  // Sorting: case, accents, digits; names under one family; Arabic in its bundled face.
  [
    text(P, { name: 't1', text: 'x', fontFamily: 'zeta' }),
    text(P, { name: 't2', text: 'x', fontFamily: 'Zeta' }),
    text(P, { name: 't3', text: 'x', fontFamily: 'Ébène' }),
    text(P, { name: 't4', text: 'x', fontFamily: 'ebene' }),
    text(P, { name: 't5', text: 'x', fontFamily: 'Font 10' }),
    text(P, { name: 't6', text: 'x', fontFamily: 'Font 9' }),
    text(P, { name: 't7', text: 'x', fontFamily: 'Font 9', fontWeight: 700 }),
    text(P, { name: 't8', text: 'x', fontFamily: 'Font 9', fontWeight: 300, italic: true }),
    text(P, { name: 't9', text: 'مرحبا', fontFamily: 'Noto Naskh Arabic' }),
    text(P, { name: 't10', text: 'مرحبا', fontFamily: 'Inter' }),
    text(P, { name: 't11', text: '😀', fontFamily: 'Inter' }),
    readiness([P])
  ],
  // Several roots: frames, a text root, the same layer twice, a hidden layer, a second page.
  [
    frame(P, { name: 'A' }),
    text('0:3', { name: 'inA', text: 'a', fontFamily: 'Geist' }),
    frame('0:3', { name: 'B' }),
    text('0:5', { name: 'inB', text: 'b', fontFamily: 'Geist', visible: false }),
    text(P, { name: 'loose', text: 'c', fontFamily: 'Inter', fontWeight: 900 }),
    { op: 'createNode', type: 'CANVAS', parent: '0:1', overrides: { name: 'Second' } },
    text('0:8', { name: 'other page', text: 'd', fontFamily: 'Geist' }),
    readiness(['0:3']),
    readiness(['0:5', '0:3', '0:3']),
    readiness(['0:7']),
    readiness(['0:4', '0:7', 'missing', '0:8']),
    readiness([P, '0:8']),
    readiness(['0:1'])
  ],
  // Edits between reads.
  [
    text(P, { name: 'edit', text: 'a', fontFamily: 'Geist' }),
    readiness([P]),
    { op: 'updateNode', id: '0:3', changes: { fontFamily: 'Inter', fontWeight: 700 } },
    readiness([P]),
    { op: 'deleteNode', id: '0:3' },
    readiness([P])
  ]
]

for (const ops of HAND) {
  for (const op of ops) {
    const overrides = op.overrides as Partial<SceneNode> | undefined
    if (op.op === 'createNode' && op.type === 'TEXT' && !ported({ type: 'TEXT', ...overrides }))
      throw new Error(`a hand script reaches an unported face: ${JSON.stringify(op)}`)
  }
}

const random = prng(SEED)
const int = (n: number) => Math.floor(random() * n)
const pick = <T>(list: readonly T[]): T => list[int(list.length)]
const FAMILIES = ['Inter', 'Inter', 'Inter', 'Geist', 'JetBrains Mono', 'Galada', 'Noto Naskh Arabic', 'Roboto', '']
const STYLES = [null, null, null, 'Bold', 'Semi Bold', 'Italic', 'Book', 'Regular', 'Black Italic']

function randomFace(): Op {
  const face: Op = { fontFamily: pick(FAMILIES), fontWeight: pick([100, 200, 300, 400, 400, 500, 600, 700, 800, 900, 450, 0]) }
  if (random() < 0.3) face.italic = true
  const style = pick(STYLES)
  if (style !== null) face.fontStyle = style
  return face
}

const GEN: Op[][] = []
while (GEN.length < GENERATED) {
  const ops: Op[] = []
  const containers = [P]
  let next = 3
  const count = 2 + int(10)
  let skip = false
  for (let i = 0; i < count; i++) {
    const parent = pick(containers)
    if (random() < 0.3) {
      ops.push(frame(parent, { name: `F${i}` }))
      containers.push(`0:${next}`)
    } else {
      const face = randomFace()
      const runs = random() < 0.3 ? [run(0, 1, randomFace())] : []
      const overrides = { name: pick(['Title', 'Body', 'Label', `T${i}`]), text: 'Ab', ...face, styleRuns: runs }
      if (!ported({ type: 'TEXT', ...overrides } as Partial<SceneNode> & { type: 'TEXT' })) skip = true
      ops.push(text(parent, overrides))
    }
    next++
  }
  if (skip) continue
  ops.push(readiness([P]), readiness([pick(containers), pick(containers)]))
  GEN.push(ops)
}

const SNAPSHOTS: Op[][] = []
for (const raw of readFileSync(join(here, '../../scene-graph/spatial/inputs.jsonl'), 'utf8').split('\n')) {
  if (!raw) continue
  const { args } = JSON.parse(raw) as { args: [string] }
  const ops = JSON.parse(args[0]) as unknown
  if (!Array.isArray(ops) || (ops[0] as Op | undefined)?.op !== 'loadSnapshot') continue
  const load = ops[0] as Op & { rootId: string; nodes: Array<Partial<SceneNode> & { type: SceneNode['type'] }> }
  if (!load.nodes.every(ported)) continue
  const pages = load.nodes.filter((n) => n.type === 'CANVAS').map((n) => n.id)
  SNAPSHOTS.push([load, readiness(pages), readiness([load.rootId])])
}

const lines = [...HAND, ...GEN, ...SNAPSHOTS].map((ops) =>
  JSON.stringify({ fn: 'runFontReadinessScript', args: [JSON.stringify(ops)] })
)
writeFileSync(join(here, 'inputs.jsonl'), `${lines.join('\n')}\n`)
console.log(`${HAND.length} hand, ${GEN.length} generated, ${SNAPSHOTS.length} snapshots`)
