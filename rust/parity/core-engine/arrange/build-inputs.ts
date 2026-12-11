/**
 * Writes `arrange/inputs.jsonl` for the arrange driver (`../arrange.ts`): one
 * `{"fn":"runArrangeBoxesScript","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts: an empty input for every layout and direction, then each layout's
 *    option branches (spacing, direction, flow sides and labels, cycles and forests for tree and
 *    radial, wide boxes for the second spread pass, groups and nested groups, edges to unknown
 *    boxes, self edges, ids ELK or `treeEdges` could trip on such as `constructor` and one holding
 *    the port separator), plus inputs that the driver rejects before elkjs;
 * 2. generated scripts (seed `SEED`): random boxes, groups, positions, edges and options for every
 *    layout.
 *
 * Usage: node --import=<tsx loader> rust/parity/core-engine/arrange/build-inputs.ts
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

type Op = Record<string, unknown>
interface Box extends Op {
  id: string
  width: number
  height: number
  group?: string
  position?: { x: number; y: number }
}
interface Member extends Op {
  id: string
  group?: string
  position?: { x: number; y: number }
}
interface Edge extends Op {
  id: string
  from: string
  to: string
  label?: { width: number; height: number }
}
interface Input extends Op {
  layout: string
  direction?: string
  spacing?: number
  boxes: Box[]
  groups: Member[]
  edges: Edge[]
}

const SEED = 20261212
const GENERATED = 120

function xorshift(seed: number) {
  let state = seed >>> 0 || 1
  return () => {
    state ^= state << 13
    state >>>= 0
    state ^= state >>> 17
    state ^= state << 5
    state >>>= 0
    return state / 4294967296
  }
}

const random = xorshift(SEED)
const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)] ?? items[0]!

const box = (id: string, width: number, height: number, extra: Op = {}): Box => ({
  id,
  width,
  height,
  ...extra
})
const group = (id: string, extra: Op = {}): Member => ({ id, ...extra })
const edge = (id: string, from: string, to: string, extra: Op = {}): Edge => ({
  id,
  from,
  to,
  ...extra
})
const input = (layout: string, extra: Op = {}): Input => ({
  layout,
  boxes: [],
  groups: [],
  edges: [],
  ...extra
})
const withPosition = (x: number, y: number) => ({ position: { x, y } })

const LAYOUTS = ['spread', 'compact', 'pack', 'flow', 'tree', 'radial', 'network'] as const
const DIRECTIONS = ['TB', 'BT', 'LR', 'RL'] as const

const HAND: Input[] = []

// Every layout on nothing, and every direction for the two that take one.
for (const layout of LAYOUTS) HAND.push(input(layout))
for (const layout of ['flow', 'tree', 'radial']) {
  for (const direction of DIRECTIONS) HAND.push(input(layout, { direction }))
}

// Packing: no positions, one row per variant.
HAND.push(
  input('pack', {
    boxes: [
      box('a', 100, 50),
      box('b', 80, 40),
      box('c', 120, 60),
      box('d', 60, 90),
      box('w', 0, 0)
    ]
  }),
  input('pack', {
    spacing: 0,
    boxes: [box('a', 10, 20), box('b', 20, 10), box('c', 30, 30)]
  }),
  input('pack', {
    spacing: 12.5,
    boxes: [box('a', 33.5, 17.25), box('b', 4.75, 99.5), box('c', 50.5, 1.5)]
  })
)

// Spreading: every box on the same centre (the duplicate-centre nudge), and boxes without both
// coordinates or with zero sizes.
HAND.push(
  input('spread', {
    boxes: [
      box('a', 100, 60, withPosition(0, 0)),
      box('b', 100, 60, withPosition(0, 0)),
      box('c', 100, 60, withPosition(0, 0)),
      box('d', 40, 20, withPosition(0, 0)),
      box('e', 40, 20, withPosition(0, 0)),
      box('f', 40, 20, withPosition(0, 0)),
      box('g', 40, 20)
    ],
    spacing: 8
  }),
  input('spread', {
    boxes: [
      box('a', 0, 0, withPosition(5, 5)),
      box('b', 0, 0, withPosition(5, 5)),
      box('c', 10, 10, { position: { x: 5, y: 5 } }),
      box('d', 30, 30, withPosition(500, -200))
    ]
  })
)

// Compaction starts from spread boxes, overlapping or not.
HAND.push(
  input('compact', {
    boxes: [box('a', 100, 50), box('b', 80, 40), box('c', 60, 60), box('d', 20, 20)],
    spacing: 10
  }),
  input('compact', {
    boxes: [
      box('a', 100, 50, withPosition(0, 0)),
      box('b', 80, 40, withPosition(10, 5)),
      box('c', 60, 60, withPosition(1000, 1000))
    ]
  })
)

// Flow: a chain, a branch, labelled edges, every direction, and a cycle.
const FLOW_BOXES = [
  box('a', 100, 40),
  box('b', 120, 60),
  box('c', 80, 30),
  box('d', 90, 50),
  box('e', 60, 60)
]
const FLOW_EDGES = [
  edge('ab', 'a', 'b'),
  edge('ac', 'a', 'c', { label: { width: 80, height: 20 } }),
  edge('bd', 'b', 'd'),
  edge('ce', 'c', 'e', { label: { width: 0, height: 0 } }),
  edge('de', 'd', 'e')
]
for (const direction of DIRECTIONS) {
  HAND.push(
    input('flow', { direction, boxes: FLOW_BOXES, edges: FLOW_EDGES }),
    input('flow', { direction, spacing: 0, boxes: FLOW_BOXES, edges: FLOW_EDGES })
  )
}
HAND.push(
  input('flow', {
    spacing: 24.5,
    boxes: [box('a', 100, 40), box('b', 100, 40), box('c', 100, 40)],
    edges: [edge('ab', 'a', 'b'), edge('bc', 'b', 'c'), edge('ca', 'c', 'a')]
  }),
  // Edges to nothing, a self edge, and ids ELK's port ids could collide on.
  input('flow', {
    boxes: [box('constructor', 60, 30), box('x\u0000BOTTOM', 60, 30), box('plain', 60, 30)],
    edges: [
      edge('e1', 'constructor', 'plain'),
      edge('e2', 'plain', 'missing'),
      edge('e3', 'plain', 'plain'),
      edge('e4', 'x\u0000BOTTOM', 'constructor')
    ]
  })
)

// Groups: one section around its members, a box outside, nested groups, and a straddling edge.
HAND.push(
  input('flow', {
    groups: [group('g1'), group('g2', { group: 'g1' })],
    boxes: [
      box('a', 80, 40, { group: 'g1' }),
      box('b', 80, 40, { group: 'g1' }),
      box('c', 80, 40, { group: 'g2' }),
      box('outside', 120, 60)
    ],
    edges: [
      edge('ab', 'a', 'b'),
      edge('bc', 'b', 'c', { label: { width: 40, height: 16 } }),
      edge('co', 'c', 'outside')
    ]
  }),
  input('tree', {
    groups: [group('g1'), group('gc', { group: 'g1' })],
    boxes: [
      box('root', 100, 50, { group: 'g1' }),
      box('leaf', 60, 30, { group: 'g1' }),
      box('nested', 40, 40, { group: 'gc' }),
      box('free', 50, 50)
    ],
    edges: [edge('r-l', 'root', 'leaf'), edge('l-n', 'leaf', 'nested'), edge('r-free', 'root', 'free')]
  })
)

// Tree: chains, forests, cycles, unknown ends, and the sides its own edges report.
HAND.push(
  input('tree', {
    boxes: [box('a', 100, 50), box('b', 80, 40), box('c', 60, 60), box('d', 40, 40)],
    edges: [edge('ab', 'a', 'b'), edge('bc', 'b', 'c'), edge('cd', 'c', 'd')]
  }),
  input('tree', {
    direction: 'LR',
    boxes: [box('a', 100, 50), box('b', 80, 40), box('c', 60, 60)],
    edges: [edge('ab', 'a', 'b'), edge('ac', 'a', 'c'), edge('back', 'c', 'a')]
  }),
  input('tree', {
    direction: 'BT',
    boxes: [box('one', 50, 50), box('two', 50, 50), box('three', 50, 50)],
    edges: [edge('one-two', 'one', 'two')]
  }),
  input('tree', {
    boxes: [box('a', 100, 40), box('b', 80, 40), box('c', 60, 40)],
    edges: [edge('ab', 'a', 'b'), edge('bc', 'b', 'c'), edge('ca', 'c', 'a'), edge('zz', 'a', 'ghost')]
  }),
  input('tree', {
    spacing: 4,
    groups: [group('g')],
    boxes: [box('a', 40, 40, { group: 'g' }), box('b', 40, 40, { group: 'g' }), box('c', 40, 40)],
    edges: [edge('ab', 'a', 'b')]
  })
)

// Radial: a cycle to break, wide boxes the second spread pass pulls apart, and a group.
HAND.push(
  input('radial', {
    direction: 'LR',
    boxes: [
      box('a', 100, 50),
      box('b', 200, 30),
      box('c', 30, 200),
      box('d', 80, 80)
    ],
    edges: [edge('ab', 'a', 'b'), edge('bc', 'b', 'c'), edge('cd', 'c', 'd'), edge('da', 'd', 'a')]
  }),
  input('radial', {
    direction: 'BT',
    boxes: [
      box('centre', 400, 80),
      box('left', 300, 40),
      box('right', 300, 40),
      box('top', 40, 300)
    ],
    edges: [edge('l', 'centre', 'left'), edge('r', 'centre', 'right'), edge('t', 'centre', 'top')]
  }),
  input('radial', {
    spacing: 0,
    groups: [group('g', { position: { x: 20, y: 30 } })],
    boxes: [box('a', 80, 40, { group: 'g' }), box('b', 120, 60, { group: 'g' })],
    edges: [edge('ab', 'a', 'b')]
  })
)

// Network: no direction; a star, a chain, repeated centres and wide boxes.
HAND.push(
  input('network', {
    boxes: [
      box('hub', 200, 200),
      box('u', 100, 40),
      box('v', 100, 40),
      box('w', 100, 40),
      box('long', 400, 20)
    ],
    edges: [edge('hu', 'hub', 'u'), edge('hv', 'hub', 'v'), edge('hw', 'hub', 'w'), edge('hl', 'hub', 'long')]
  }),
  input('network', {
    spacing: 10,
    boxes: [
      box('a', 100, 100, withPosition(0, 0)),
      box('b', 100, 100, withPosition(0, 0)),
      box('c', 100, 100, withPosition(0, 0))
    ],
    edges: [edge('ab', 'a', 'b'), edge('bc', 'b', 'c'), edge('ca', 'c', 'a')]
  }),
  input('network', {
    boxes: [box('a', 60, 30), box('b', 60, 30), box('c', 60, 30)],
    edges: [edge('ab', 'a', 'b')]
  })
)

// A few dozen boxes for the layouts that care about order.
for (const layout of ['pack', 'flow', 'network']) {
  const boxes = Array.from({ length: 40 }, (_, index) =>
    box(`n${index}`, 20 + ((index * 17) % 90), 20 + ((index * 29) % 60))
  )
  const edges = Array.from({ length: 39 }, (_, index) => edge(`e${index}`, `n${index}`, `n${index + 1}`))
  HAND.push(input(layout, { boxes, edges: layout === 'pack' ? [] : edges }))
}

const scripts = (list: Input[]) =>
  list.map((value) => JSON.stringify({ input: value }))

const generated: Input[] = []
for (let index = 0; index < GENERATED; index += 1) {
  const layout = pick(LAYOUTS)
  const count = Math.floor(random() * 9)
  const groups: Member[] = []
  const groupCount = Math.floor(random() * 3)
  for (let at = 0; at < groupCount; at += 1) {
    groups.push(
      group(`g${at}`, {
        ...(at > 0 && random() < 0.5 ? { group: `g${at - 1}` } : {}),
        ...(random() < 0.5 ? withPosition(random() * 200, random() * 200) : {})
      })
    )
  }
  const boxes: Box[] = []
  for (let at = 0; at < count; at += 1) {
    const inGroup = groups.length > 0 && random() < 0.5
    boxes.push(
      box(`b${at}`, random() * 150, random() * 100, {
        ...(inGroup ? { group: pick(groups).id } : {}),
        ...(random() < 0.4 ? withPosition(random() * 500, random() * 500) : {})
      })
    )
  }
  const edges: Edge[] = []
  const edgeCount = Math.floor(random() * 8)
  for (let at = 0; at < edgeCount && boxes.length > 0; at += 1) {
    const from = pick(boxes).id
    const to = random() < 0.85 ? pick(boxes).id : 'ghost'
    edges.push(
      edge(`e${at}`, from, to, {
        ...(random() < 0.4 ? { label: { width: random() * 80, height: random() * 30 } } : {})
      })
    )
  }
  generated.push(
    input(layout, {
      ...(layout === 'flow' || layout === 'tree' || layout === 'radial'
        ? { direction: pick(DIRECTIONS) }
        : {}),
      ...(random() < 0.6 ? { spacing: pick([0, 10.5, 40, 100]) } : {}),
      boxes,
      groups,
      edges
    })
  )
}

const ENCODED = [
  ...scripts(HAND),
  // Not a script, not JSON, and JSON of the wrong shape: the driver rejects each before elkjs.
  'not json',
  '"string"',
  '{}',
  '{"input":{}}',
  '{"input":{"layout":"bogus","boxes":[],"groups":[],"edges":[]}}',
  '{"input":{"layout":"pack","boxes":[{"id":"a","width":"10","height":10}],"groups":[],"edges":[]}}',
  ...scripts(generated)
]

const lines = ENCODED.map((script) =>
  JSON.stringify({ fn: 'runArrangeBoxesScript', args: [script] })
)
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${lines.join('\n')}\n`)
console.log(`wrote ${lines.length} inputs (${HAND.length} hand, ${GENERATED} generated)`)
