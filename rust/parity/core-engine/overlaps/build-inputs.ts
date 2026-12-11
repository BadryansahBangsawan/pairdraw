/**
 * Writes `overlaps/inputs.jsonl` for the overlaps driver (`../overlaps.ts`): one
 * `{"fn":"runOverlapsScript","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts: argument errors, then one small page per heuristic (sibling overlap,
 *    parent overflow, overlay, clipping ancestors, rotation, strokes, effects, text decoration,
 *    hidden, locked and absolute layers, pages chosen by id and name) under every argument;
 * 2. generated scripts: the S2 driver's random layer trees (`../../scene-graph/spatial/generate.ts`,
 *    seed `SEED`) with `computeOverlaps` under random arguments;
 * 3. the fixture snapshots of `../../scene-graph/spatial/inputs.jsonl` (their `loadSnapshot`
 *    op) with `computeOverlaps` under several arguments.
 *
 * The output is a pure function of this file and the S2 inputs: two runs write the same bytes.
 *
 * Usage: node --import=<tsx loader> rust/parity/core-engine/overlaps/build-inputs.ts
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { prng } from '../../scene-graph/core/generate.ts'
import { generateScripts } from '../../scene-graph/spatial/generate.ts'

type Op = Record<string, unknown>

const SEED = 20261216
const GENERATED = 150
const SIZE = 12
const P = '0:2'

const here = import.meta.dirname

const node = (type: string, parent: string, overrides: Op = {}): Op => ({ op: 'createNode', type, parent, overrides })
const box = (x: number, y: number, width: number, height: number, extra: Op = {}): Op => ({ x, y, width, height, ...extra })
const overlaps = (args: Op = {}): Op => ({ op: 'computeOverlaps', ...args })
const stroke = (align: string, weight: number, visible = true): Op => ({
  type: 'SOLID',
  color: { r: 0, g: 0, b: 0, a: 1 },
  opacity: 1,
  visible,
  align,
  weight
})
const shadow = (x: number, y: number, radius: number, spread = 0): Op => ({
  type: 'DROP_SHADOW',
  color: { r: 0, g: 0, b: 0, a: 0.5 },
  offset: { x, y },
  radius,
  spread,
  visible: true
})

/** Argument sets every hand page runs under. */
const ARGS: Op[] = [
  {},
  { scope: 'same-parent' },
  { scope: 'cross-parent' },
  { scope: 'top-level' },
  { scope: 'inside-parent' },
  { scope: '  Inside-Parent ' },
  { scope: 'nowhere' },
  { scope: '' },
  { category: 'overlay' },
  { category: 'sibling-overlap, PARENT-OVERFLOW' },
  { category: 'bogus,,overlay' },
  { category: ' , ' },
  { category: 'bogus' },
  { severity: 'major' },
  { severity: 'CRITICAL' },
  { severity: 'minor ' },
  { severity: 'none' },
  { min_area: 50 },
  { min_area: -5 },
  { min_area: { $num: 'NaN' } },
  { min_ratio: 0.3 },
  { min_ratio: 2 },
  { min_ratio: { $num: 'Infinity' } },
  { limit: 0 },
  { limit: 1 },
  { limit: 2.7 },
  { limit: -3 },
  { limit: { $num: 'Infinity' } },
  { include_hidden: true },
  { include_locked: true, include_absolute: true },
  { include_hidden: false, include_locked: false },
  { type: 'rectangle, TEXT' },
  { type: ' , ' },
  { type: 'FRAME' },
  { page: 'Second' },
  { page: ' Second ' },
  { page: 'Missing' },
  { page: '   ' },
  { page_id: '0:2' },
  { page_id: ' 0:2 ' },
  { page_id: 'nope' },
  { page_id: '', page: 'Second' }
]

/** The hand pages: each builds layers on `0:2` (and a second page where it says so). */
const PAGES: Op[][] = [
  // Siblings overlapping by different amounts, one covering a small one above it (overlay).
  [
    node('FRAME', P, box(0, 0, 400, 300, { name: 'Screen' })),
    node('RECTANGLE', '0:3', box(10, 10, 100, 100, { name: 'A "quoted"' })),
    node('RECTANGLE', '0:3', box(60, 60, 100, 100, { name: 'B' })),
    node('RECTANGLE', '0:3', box(150, 150, 10, 10, { name: 'Tiny' })),
    node('RECTANGLE', '0:3', box(100, 100, 200, 200, { name: 'Backdrop' })),
    node('TEXT', '0:3', box(380, 20, 60, 20, { name: 'Label', text: 'Overflowing' })),
    node('ELLIPSE', P, box(390, 280, 40, 40, { name: 'Top level' }))
  ],
  // Clipping ancestors, a rotated clip, nested frames and a child entirely outside.
  [
    node('FRAME', P, box(0, 0, 200, 200, { name: 'Clip', clipsContent: true })),
    node('RECTANGLE', '0:3', box(150, 150, 100, 100, { name: 'Clipped' })),
    node('FRAME', P, box(300, 0, 100, 100, { name: 'Turned', clipsContent: true, rotation: 30 })),
    node('RECTANGLE', '0:5', box(50, 50, 100, 100, { name: 'Inside turned' })),
    node('RECTANGLE', '0:5', box(500, 500, 10, 10, { name: 'Far away' })),
    node('FRAME', '0:3', box(20, 20, 50, 50, { name: 'Inner', clipsContent: true })),
    node('RECTANGLE', '0:8', box(40, 40, 30, 30, { name: 'Deep' })),
    node('RECTANGLE', P, box(250, 250, 0, 30, { name: 'Zero width' }))
  ],
  // Strokes, effects, text decoration, flips and rotation widen the visual bounds.
  [
    node('FRAME', P, box(0, 0, 300, 100, { name: 'Row' })),
    node('RECTANGLE', '0:3', box(0, 0, 100, 100, { name: 'Outside stroke', strokes: [stroke('OUTSIDE', 8)] })),
    node('RECTANGLE', '0:3', box(104, 0, 50, 50, { name: 'Center stroke', strokes: [stroke('CENTER', 4), stroke('INSIDE', 20)] })),
    node('RECTANGLE', '0:3', box(160, 0, 50, 50, { name: 'Hidden stroke', strokes: [stroke('OUTSIDE', 30, false)] })),
    node('RECTANGLE', '0:3', box(215, 0, 40, 40, { name: 'Shadow', effects: [shadow(6, 6, 4, 2)] })),
    node('TEXT', '0:3', box(260, 70, 40, 20, { name: 'Underlined', text: 'u', textDecoration: 'UNDERLINE', fontSize: 24 })),
    node('TEXT', '0:3', box(260, 0, 40, 20, { name: 'Struck', text: 's', textDecoration: 'STRIKETHROUGH', textUnderlineOffset: 2, textDecorationThickness: 3 })),
    node('RECTANGLE', '0:3', box(120, 60, 60, 20, { name: 'Turned', rotation: 45, flipX: true })),
    node('LINE', '0:3', box(0, 99, 300, 0, { name: 'Rule', strokes: [stroke('CENTER', 2)] }))
  ],
  // Hidden, locked and absolute layers, and their children.
  [
    node('FRAME', P, box(0, 0, 200, 200, { name: 'Host', layoutMode: 'VERTICAL' })),
    node('RECTANGLE', '0:3', box(0, 0, 150, 150, { name: 'Hidden', visible: false })),
    node('RECTANGLE', '0:3', box(20, 20, 150, 150, { name: 'Locked', locked: true })),
    node('RECTANGLE', '0:3', box(40, 40, 250, 50, { name: 'Absolute', layoutPositioning: 'ABSOLUTE' })),
    node('FRAME', '0:3', box(30, 30, 100, 100, { name: 'Hidden group', visible: false })),
    node('RECTANGLE', '0:7', box(0, 0, 120, 10, { name: 'Under hidden' })),
    node('RECTANGLE', '0:3', box(60, 60, 30, 30, { name: 'Plain' }))
  ],
  // Two pages: layers on the second page by name and id; a component and an instance.
  [
    node('CANVAS', '0:0', { name: 'Second' }),
    node('COMPONENT', '0:3', box(0, 0, 100, 100, { name: 'Card' })),
    node('RECTANGLE', '0:4', box(80, 80, 50, 50, { name: 'Corner' })),
    node('INSTANCE', '0:3', box(90, 90, 100, 100, { name: 'Copy', clipsContent: true })),
    node('RECTANGLE', '0:6', box(-20, -20, 40, 40, { name: 'Peek' })),
    node('RECTANGLE', P, box(0, 0, 10, 10, { name: 'First page' }))
  ],
  // Many equal siblings in a row: sorting by area and severity, ties kept in order.
  [
    node('FRAME', P, box(0, 0, 100, 40, { name: 'Strip' })),
    ...Array.from({ length: 8 }, (_, i) => node('RECTANGLE', '0:3', box(i * 15, (i % 3) * 5, 30, 30, { name: `Tile ${i}` })))
  ],
  // An empty page and a page with only the page itself.
  []
]

const HAND: Op[][] = [
  // Argument errors.
  [overlaps({ scope: 3 }), overlaps({ min_area: '5' }), overlaps({ include_hidden: 1 }), overlaps({ limit: null }), overlaps({ type: false })],
  ...PAGES.map((page) => [...page, ...ARGS.map(overlaps)])
]

/** A random argument set: a few members drawn from the hand list's kinds. */
function randomArgs(random: () => number): Op {
  const pick = <T>(list: readonly T[]): T => list[Math.floor(random() * list.length)]
  const args: Op = {}
  const count = Math.floor(random() * 3)
  for (let i = 0; i < count; i++) Object.assign(args, pick(ARGS))
  return args
}

const random = prng(SEED)
const GEN: Op[][] = generateScripts(SEED, GENERATED, SIZE, 0).map((ops) => [
  ...(ops as Op[]),
  overlaps(),
  overlaps(randomArgs(random)),
  overlaps(randomArgs(random)),
  overlaps({ include_hidden: true, include_locked: true, include_absolute: true, limit: 500 })
])

const SNAPSHOT_ARGS: Op[] = [{}, { scope: 'same-parent', limit: 5 }, { include_hidden: true, include_locked: true, include_absolute: true }, { category: 'overlay' }]
const SNAPSHOTS: Op[][] = []
for (const raw of readFileSync(join(here, '../../scene-graph/spatial/inputs.jsonl'), 'utf8').split('\n')) {
  if (!raw) continue
  const { args } = JSON.parse(raw) as { args: [string] }
  const ops = JSON.parse(args[0]) as unknown
  if (!Array.isArray(ops) || (ops[0] as Op | undefined)?.op !== 'loadSnapshot') continue
  SNAPSHOTS.push([ops[0] as Op, ...SNAPSHOT_ARGS.map(overlaps)])
}

const lines = [...HAND, ...GEN, ...SNAPSHOTS].map((ops) =>
  JSON.stringify({ fn: 'runOverlapsScript', args: [JSON.stringify(ops)] })
)
writeFileSync(join(here, 'inputs.jsonl'), `${lines.join('\n')}\n`)
