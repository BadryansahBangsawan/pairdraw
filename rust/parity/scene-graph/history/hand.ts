/**
 * Hand-written S7 driver scripts (`history.ts`): every `UndoManager` member with its edge cases
 * (coalescing, batches nested and rolled back, the limit, source marks, settling hooks, open
 * edits, parked histories, extending the last step, steps that fail while replayed, history
 * operations inside a replayed step) and the mutation-impact recorders, plus a fixed-seed
 * generator of undo scripts.
 */
import { prng } from '../core/generate.ts'

type Op = Record<string, unknown>

const create = (overrides: Op = {}): Op => ({ op: 'createNode', type: 'FRAME', parent: '0:2', ...overrides })
const entry = (label: string, forward: Op[], inverse: Op[], extra: Op = {}) => ({ label, forward, inverse, ...extra })
const move = (id: string, from: number, to: number) =>
  entry(`move ${id}`, [{ op: 'updateNode', id, changes: { x: to } }], [{ op: 'updateNode', id, changes: { x: from } }])
const STATE: Op = { op: 'undoState' }
const PEEKS: Op[] = [
  { op: 'undoPeek' },
  { op: 'undoPeek', depth: 1 },
  { op: 'undoPeek', depth: -1 },
  { op: 'undoPeek', depth: 0.5 },
  { op: 'undoPeek', depth: { $num: 'NaN' } },
  { op: 'undoPeek', redo: true },
  { op: 'undoPeek', redo: true, depth: 1 }
]

/** Frames 0:3 and 0:4 on the page, and an undo manager. */
const BASE: Op[] = [create({ overrides: { name: 'A' } }), create({ overrides: { name: 'B', x: 50 } }), { op: 'undoCreate' }]
const b = (name: string, ops: Op[]) => ({ name, ops: [...BASE, ...ops] })

export const HISTORY_SCRIPTS: Array<{ name: string; ops: Op[] }> = [
  b('unknown variable mutators quote lone surrogates', [
    { op: 'createCollection', name: 'Theme' },
    { op: 'createVariable', name: 'brand', type: 'COLOR', collectionId: '0:5', value: { r: 0, g: 0, b: 1, a: 1 } },
    { op: 'updateVariable', id: '0:6', mutator: '\uD83D' },
    { op: 'updateVariable', id: '0:6', mutator: 'a\uDC00b \uFDD0' },
    { op: 'updateVariableCollection', id: '0:5', mutator: '\uDFFFx\uD800' },
    { op: 'updateVariableCollection', id: '0:5', mutator: '\uD83D\uDE00\uFDD0' }
  ]),
  {
    name: 'no manager',
    ops: [
      { op: 'undoUndo' },
      { op: 'undoState' },
      { op: 'undoExecute', entry: entry('x', [], []) },
      { op: 'undoPeek' },
      { op: 'undoCommitBatch' },
      { op: 'undoClear' },
      { op: 'undoOpenEdit', name: 'e' },
      { op: 'undoCloseEdit', name: 'e' },
      { op: 'undoParked', name: 'p' },
      { op: 'undoCreate', limit: 'x' },
      { op: 'undoCreate', marks: 1 },
      { op: 'undoCreate', limit: 3 },
      { op: 'undoCreate' }
    ]
  },
  b('execute, undo, redo', [
    { op: 'undoExecute', entry: entry('make', [create()], [{ op: 'deleteNode', id: '0:5' }], { name: 'make' }) },
    { op: 'undoExecute', entry: { ...move('0:3', 0, 10), name: 'm1' } },
    STATE,
    ...PEEKS,
    { op: 'undoStateOf', name: 'make' },
    { op: 'undoUndo' },
    STATE,
    ...PEEKS,
    { op: 'undoStateOf', name: 'm1' },
    { op: 'undoUndo' },
    { op: 'undoUndo' },
    { op: 'undoRedo' },
    { op: 'undoRedo' },
    { op: 'undoRedo' },
    { op: 'undoUndo' },
    { op: 'undoExecute', entry: move('0:4', 50, 60) },
    { op: 'undoStateOf', name: 'm1' },
    { op: 'undoStateOf', name: 'nope' },
    STATE
  ]),
  b('argument errors', [
    { op: 'undoExecute' },
    { op: 'undoExecute', entry: [] },
    { op: 'undoExecute', entry: { forward: [] } },
    { op: 'undoExecute', entry: { label: 'x', forward: 3 } },
    { op: 'undoExecute', entry: { label: 'x', inverse: {} } },
    { op: 'undoExecute', entry: { label: 'x', coalesceKey: 1 } },
    { op: 'undoExecute', entry: { label: 'x', name: false } },
    { op: 'undoExecute', entry: { label: 'x', forward: null, inverse: null } },
    { op: 'undoBeginBatch' },
    { op: 'undoBeginBatch', label: 'b', coalesceKey: 3 },
    { op: 'undoRunBatch', label: 'r', ops: 'no' },
    { op: 'undoRunBatch', ops: [] },
    { op: 'undoTakeHistory' },
    { op: 'undoAdoptHistory', name: 'nope' },
    { op: 'undoPushIntoParked', name: 'nope', entry: entry('x', [], []) },
    { op: 'undoOpenEdit' },
    { op: 'undoCloseEdit', name: 'nope' },
    { op: 'undoOnBeforeHistory', name: 'h', ops: 4 },
    { op: 'undoOffBeforeHistory', name: 'nope' },
    { op: 'undoPeek', depth: 'x' },
    { op: 'undoPeek', redo: 'x' },
    { op: 'undoStateOf' },
    { op: 'impactStart' },
    { op: 'impactRead', name: 'nope' },
    { op: 'impactPause', name: 'nope' },
    { op: 'impactStop', name: 'nope' },
    { op: 'impactLayoutScope', name: 'nope' },
    { op: 'impactStart', name: 'a' },
    { op: 'impactStart', name: 'a' },
    { op: 'impactPause', name: 'a', paused: 'x' },
    { op: 'undoOpenEdit', name: 'e' },
    { op: 'undoOpenEdit', name: 'e' },
    { op: 'undoOnBeforeHistory', name: 'h' },
    { op: 'undoOnBeforeHistory', name: 'h' },
    STATE
  ]),
  b('push and record without running', [
    { op: 'undoPush', entry: move('0:3', 0, 5) },
    { op: 'undoRecord', entry: move('0:3', 5, 7) },
    { op: 'undoApply', entry: move('0:3', 7, 9) },
    { op: 'undoUndo' },
    { op: 'undoUndo' },
    { op: 'undoUndo' },
    { op: 'undoUndo' },
    { op: 'getNode', id: '0:3' }
  ]),
  b('coalescing', [
    { op: 'undoExecute', entry: { ...move('0:3', 0, 1), coalesceKey: 'drag', name: 'd1' } },
    { op: 'undoExecute', entry: { ...move('0:3', 1, 2), coalesceKey: 'drag', name: 'd2' } },
    { op: 'undoExecute', entry: { ...move('0:3', 2, 3), coalesceKey: 'drag' } },
    { op: 'undoExecute', entry: { ...move('0:4', 50, 51), coalesceKey: 'other' } },
    { op: 'undoExecute', entry: { ...move('0:4', 51, 52), coalesceKey: '' } },
    { op: 'undoExecute', entry: { ...move('0:4', 52, 53), coalesceKey: '' } },
    STATE,
    ...PEEKS,
    { op: 'undoStateOf', name: 'd1' },
    { op: 'undoStateOf', name: 'd2' },
    { op: 'undoUndo' },
    { op: 'undoUndo' },
    { op: 'undoUndo' },
    { op: 'undoUndo' },
    { op: 'getNode', id: '0:3' },
    { op: 'undoRedo' },
    { op: 'undoExecute', entry: { ...move('0:3', 3, 4), coalesceKey: 'drag' } },
    STATE
  ]),
  b('batches', [
    { op: 'undoBeginBatch', label: 'outer', coalesceKey: 'k' },
    { op: 'undoExecute', entry: move('0:3', 0, 1) },
    { op: 'undoBeginBatch', label: 'inner' },
    { op: 'undoExecute', entry: move('0:4', 50, 51) },
    STATE,
    { op: 'undoCommitBatch' },
    { op: 'undoBeginBatch', label: 'empty' },
    { op: 'undoCommitBatch' },
    { op: 'undoCommitBatch' },
    { op: 'undoCommitBatch' },
    STATE,
    ...PEEKS,
    { op: 'undoUndo' },
    { op: 'getNode', id: '0:4' },
    { op: 'undoRedo' },
    { op: 'undoBeginBatch', label: 'rolled' },
    { op: 'undoExecute', entry: move('0:3', 1, 8) },
    { op: 'undoExecute', entry: move('0:4', 51, 9) },
    { op: 'undoRollbackBatch' },
    { op: 'undoRollbackBatch' },
    { op: 'undoBeginBatch', label: 'dropped' },
    { op: 'undoExecute', entry: move('0:3', 1, 99) },
    { op: 'undoDiscardBatches' },
    STATE,
    { op: 'undoRunBatch', label: 'run', ops: [{ op: 'undoExecute', entry: move('0:3', 99, 5) }, { op: 'undoExecute', entry: move('0:4', 51, 6) }] },
    { op: 'undoRunBatch', label: 'fails', ops: [{ op: 'undoExecute', entry: move('0:3', 5, 50) }, { op: 'deleteNode', id: '0:2' }] },
    { op: 'undoRunBatch', label: 'nothing', ops: [] },
    { op: 'undoRunBatch', label: 'k2', coalesceKey: 'k', ops: [{ op: 'undoExecute', entry: move('0:3', 5, 6) }] },
    { op: 'undoRunBatch', label: 'k3', coalesceKey: 'k', ops: [{ op: 'undoExecute', entry: move('0:3', 6, 7) }] },
    STATE,
    { op: 'undoUndo' },
    { op: 'undoUndo' },
    { op: 'getNode', id: '0:3' }
  ]),
  b('extending the last step', [
    { op: 'undoExtendLastStep', entry: move('0:4', 50, 70) },
    { op: 'undoExecute', entry: { ...move('0:3', 0, 1), name: 'base' } },
    { op: 'undoExtendLastStep', entry: { ...move('0:4', 50, 70), name: 'ext' } },
    { op: 'undoStateOf', name: 'base' },
    { op: 'undoStateOf', name: 'ext' },
    ...PEEKS,
    { op: 'undoUndo' },
    { op: 'undoExtendLastStep', entry: move('0:4', 50, 80) },
    { op: 'getNode', id: '0:4' },
    { op: 'undoRedo' },
    { op: 'undoBeginBatch', label: 'b' },
    { op: 'undoExtendLastStep', entry: move('0:4', 70, 71) },
    { op: 'undoCommitBatch' },
    { op: 'undoUndo' },
    { op: 'undoUndo' },
    { op: 'getNode', id: '0:4' }
  ]),
  {
    name: 'the limit',
    ops: [
      create(),
      { op: 'undoCreate', limit: 2.5 },
      ...[1, 2, 3, 4].map((x) => ({ op: 'undoExecute', entry: move('0:3', x - 1, x) })),
      STATE,
      ...PEEKS,
      { op: 'undoUndo' },
      { op: 'undoUndo' },
      { op: 'undoUndo' },
      { op: 'undoTakeHistory', name: 'p' },
      ...[1, 2, 3].map((x) => ({ op: 'undoPushIntoParked', name: 'p', entry: move('0:3', x, x + 1) })),
      { op: 'undoParked', name: 'p' }
    ]
  },
  ...[0, -1, { $num: 'Infinity' }, { $num: 'NaN' }, 1].map((limit) => ({
    name: `limit ${JSON.stringify(limit)}`,
    ops: [
      create(),
      { op: 'undoCreate', limit },
      ...[1, 2, 3].map((x) => ({ op: 'undoExecute', entry: move('0:3', x - 1, x) })),
      STATE,
      { op: 'undoTakeHistory', name: 'p' },
      { op: 'undoPushIntoParked', name: 'p', entry: move('0:3', 3, 4) },
      { op: 'undoParked', name: 'p' }
    ]
  })),
  b('source marks', [
    { op: 'undoClear' },
    { op: 'getNode', id: '0:3' }
  ]),
  {
    name: 'marks taken by steps',
    ops: [
      create({ overrides: { name: 'A' } }),
      { op: 'undoCreate', marks: true },
      { op: 'takeSourceMarks' },
      { op: 'undoExecute', entry: { ...move('0:3', 0, 12), name: 'm' } },
      { op: 'undoStateOf', name: 'm' },
      ...PEEKS,
      { op: 'getNode', id: '0:3' },
      { op: 'undoUndo' },
      { op: 'getNode', id: '0:3' },
      { op: 'undoRedo' },
      { op: 'getNode', id: '0:3' },
      { op: 'undoExecute', entry: entry('size', [{ op: 'updateNode', id: '0:3', changes: { width: 300, name: 'Wide' } }], [{ op: 'updateNode', id: '0:3', changes: { width: 100, name: 'A' } }]) },
      { op: 'undoBeginBatch', label: 'b' },
      { op: 'undoExecute', entry: entry('rot', [{ op: 'updateNode', id: '0:3', changes: { rotation: 30 } }], [{ op: 'updateNode', id: '0:3', changes: { rotation: 0 } }]) },
      { op: 'undoCommitBatch' },
      { op: 'undoUndo' },
      { op: 'undoUndo' },
      { op: 'getNode', id: '0:3' },
      { op: 'undoRedo' },
      { op: 'undoRedo' },
      { op: 'getNode', id: '0:3' },
      { op: 'updateNode', id: '0:3', changes: { opacity: 0.5 } },
      { op: 'undoClear' },
      { op: 'takeSourceMarks' },
      { op: 'undoPushStep', entry: move('0:3', 0, 1) },
      { op: 'undoUndo' },
      { op: 'getNode', id: '0:3' }
    ]
  },
  b('settling hooks', [
    { op: 'undoExecute', entry: move('0:3', 0, 1) },
    { op: 'undoBeginBatch', label: 'picker' },
    { op: 'undoExecute', entry: move('0:4', 50, 51) },
    STATE,
    { op: 'undoOnBeforeHistory', name: 'h', ops: [{ op: 'undoCommitBatch' }, { op: 'getNode', id: '0:4' }] },
    STATE,
    { op: 'undoUndo' },
    STATE,
    { op: 'undoRedo' },
    { op: 'undoOnBeforeHistory', name: 'h2', ops: [{ op: 'updateNode', id: '0:3', changes: { name: 'settled' } }] },
    { op: 'undoPushStep', entry: move('0:3', 1, 2) },
    { op: 'undoOffBeforeHistory', name: 'h' },
    { op: 'undoOffBeforeHistory', name: 'h' },
    { op: 'undoOnBeforeHistory', name: 'h', ops: [{ op: 'deleteNode', id: '0:2' }] },
    { op: 'undoUndo' },
    STATE,
    { op: 'undoOffBeforeHistory', name: 'h' },
    { op: 'undoUndo' },
    STATE
  ]),
  b('open edits', [
    { op: 'undoOpenEdit', name: 'a' },
    STATE,
    { op: 'undoOpenEdit', name: 'b' },
    { op: 'undoCloseEdit', name: 'a' },
    { op: 'undoCloseEdit', name: 'a' },
    STATE,
    { op: 'undoCloseEdit', name: 'b' },
    STATE
  ]),
  b('parked histories', [
    { op: 'undoExecute', entry: move('0:3', 0, 1) },
    { op: 'undoExecute', entry: move('0:3', 1, 2) },
    { op: 'undoUndo' },
    { op: 'undoBeginBatch', label: 'open' },
    { op: 'undoTakeHistory', name: 'doc1' },
    STATE,
    { op: 'undoParked', name: 'doc1' },
    { op: 'undoExecute', entry: move('0:4', 50, 1) },
    { op: 'undoPushIntoParked', name: 'doc1', entry: move('0:3', 1, 3) },
    { op: 'undoParked', name: 'doc1' },
    { op: 'undoTakeHistory', name: 'doc2' },
    { op: 'undoAdoptHistory', name: 'doc1' },
    STATE,
    { op: 'undoUndo' },
    { op: 'undoUndo' },
    { op: 'undoUndo' },
    { op: 'undoAdoptHistory' },
    STATE,
    { op: 'undoAdoptHistory', name: 'doc2' },
    STATE
  ]),
  b('failing steps', [
    { op: 'undoExecute', entry: entry('bad forward', [{ op: 'deleteNode', id: '0:2' }], []) },
    STATE,
    { op: 'undoExecute', entry: entry('bad inverse', [{ op: 'updateNode', id: '0:3', changes: { x: 4 } }], [{ op: 'reparentNode', id: '0:3', parent: '0:3' }]) },
    { op: 'undoUndo' },
    STATE,
    { op: 'undoPush', entry: entry('bad redo', [{ op: 'deleteNode', id: '0:2' }], [{ op: 'getNode', id: '0:3' }]) },
    { op: 'undoUndo' },
    { op: 'undoRedo' },
    STATE
  ]),
  b('history inside a replayed step', [
    { op: 'undoPush', entry: entry('nested', [STATE, { op: 'undoPush', entry: move('0:4', 50, 51) }], [STATE, { op: 'undoPeek' }, { op: 'undoExecute', entry: move('0:3', 0, 2) }]) },
    { op: 'undoUndo' },
    STATE,
    { op: 'undoRedo' },
    STATE,
    { op: 'undoUndo' },
    { op: 'undoRedo' },
    STATE
  ]),
  b('mutation impact', [
    { op: 'impactStart', name: 'all' },
    create({ overrides: { name: 'C' } }),
    { op: 'reparentNode', id: '0:4', parent: '0:3' },
    { op: 'insertChildAt', id: '0:5', parent: '0:2', index: 0 },
    { op: 'insertChildAt', id: '0:4', parent: '0:2', index: 0 },
    { op: 'insertChildAt', id: '0:5', parent: '0:3', index: 0 },
    { op: 'updateNode', id: '0:3', changes: { x: 3 } },
    { op: 'updateNodePreview', id: '0:3', changes: { x: 4 } },
    { op: 'impactRead', name: 'all' },
    { op: 'impactStart', name: 'late' },
    { op: 'impactPause', name: 'late' },
    { op: 'deleteNode', id: '0:5' },
    { op: 'impactPause', name: 'late', paused: false },
    { op: 'withLayoutMutations', ops: [{ op: 'updateNode', id: '0:4', changes: { width: 5 } }, { op: 'impactPause', name: 'late' }] },
    { op: 'impactPause', name: 'late', paused: false },
    { op: 'deleteNode', id: '0:3' },
    { op: 'impactStop', name: 'all' },
    { op: 'impactStop', name: 'all' },
    create(),
    { op: 'impactRead', name: 'all' },
    { op: 'impactLayoutScope', name: 'all' },
    { op: 'impactRead', name: 'late' },
    { op: 'impactLayoutScope', name: 'late' }
  ]),
  b('impact through undo', [
    { op: 'impactStart', name: 'i' },
    { op: 'undoExecute', entry: entry('make', [create({ parent: '0:3' })], [{ op: 'deleteNode', id: '0:5' }]) },
    { op: 'undoUndo' },
    { op: 'undoRedo' },
    { op: 'impactRead', name: 'i' },
    { op: 'impactLayoutScope', name: 'i' }
  ])
]

const NODES = ['0:3', '0:4', '0:5', '0:6', 'nope']

/** Random steps, batches, undos and redos on two frames, with readers between them. */
export function generateHistoryScripts(seed: number, count: number, length: number): Op[][] {
  const random = prng(seed)
  const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
  const step = (i: number): Op => {
    const id = pick(NODES)
    const from = Math.floor(random() * 50)
    const to = Math.floor(random() * 50)
    const kind = random()
    if (kind < 0.6)
      return entry(`s${i}`, [{ op: 'updateNode', id, changes: { x: to } }], [{ op: 'updateNode', id, changes: { x: from } }], {
        ...(random() < 0.3 ? { coalesceKey: pick(['a', 'b']) } : {}),
        ...(random() < 0.3 ? { name: `n${i}` } : {})
      })
    if (kind < 0.8) return entry(`c${i}`, [create({ parent: pick(['0:2', '0:3']) })], [{ op: 'deleteNode', id: pick(NODES) }])
    return entry(`r${i}`, [{ op: 'reparentNode', id, parent: pick(['0:2', '0:3', '0:4']) }], [{ op: 'reparentNode', id, parent: '0:2' }])
  }
  const scripts: Op[][] = []
  for (let n = 0; n < count; n++) {
    const ops: Op[] = [
      ...BASE.slice(0, 2),
      { op: 'undoCreate', ...(random() < 0.3 ? { limit: pick([1, 3, 5]) } : {}), ...(random() < 0.5 ? { marks: true } : {}) },
      { op: 'impactStart', name: 'i' }
    ]
    for (let i = 0; i < length; i++) {
      const roll = random()
      if (roll < 0.35) ops.push({ op: pick(['undoExecute', 'undoExecute', 'undoPush', 'undoPushStep']), entry: step(i) })
      else if (roll < 0.5) ops.push({ op: 'undoUndo' })
      else if (roll < 0.6) ops.push({ op: 'undoRedo' })
      else if (roll < 0.66) ops.push({ op: 'undoBeginBatch', label: `b${i}`, ...(random() < 0.3 ? { coalesceKey: 'a' } : {}) })
      else if (roll < 0.72) ops.push({ op: pick(['undoCommitBatch', 'undoCommitBatch', 'undoRollbackBatch', 'undoDiscardBatches']) })
      else if (roll < 0.76) ops.push({ op: 'undoExtendLastStep', entry: step(i) })
      else if (roll < 0.8) ops.push({ op: 'undoRunBatch', label: `rb${i}`, ops: [{ op: 'undoExecute', entry: step(i) }, { op: 'undoExecute', entry: step(i + 1000) }] })
      else if (roll < 0.83) ops.push({ op: 'impactPause', name: 'i', paused: random() < 0.5 })
      else if (roll < 0.86) ops.push({ op: 'undoStateOf', name: `n${Math.floor(random() * i)}` })
      else if (roll < 0.9) ops.push({ op: 'undoPeek', depth: Math.floor(random() * 3), redo: random() < 0.5 })
      else if (roll < 0.93) ops.push({ op: 'takeSourceMarks' })
      else ops.push(STATE)
    }
    ops.push(STATE, { op: 'impactRead', name: 'i' }, { op: 'impactLayoutScope', name: 'i' })
    scripts.push(ops)
  }
  return scripts
}
