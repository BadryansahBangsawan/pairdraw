/**
 * Writes `editor/inputs.jsonl` for the E1a driver (`../editor.ts`): one
 * `{"fn":"runEditorScript","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts, one or more per operation, with every error path the driver and the
 *    editor reach;
 * 2. generated scripts (mulberry32, seed `SEED`): a page of frames, groups and shapes, then random
 *    editor operations on random layers, each script ending with the editor's state and events.
 *
 * No script lays out an auto-layout parent: that is slice E2. The output is a pure function of
 * this file: two runs write the same bytes.
 *
 * Usage: node --import=<tsx loader> --import=<?raw loader> --conditions=bun \
 *   rust/parity/core-engine/editor/build-inputs.ts
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

const SEED = 20261211
const GENERATED = 220
const GENERATED_LENGTH = 30

type Op = Record<string, unknown>

const P = '0:2'
const rect = (x: number, y: number, extra: Op = {}): Op => ({
  op: 'createNode',
  type: 'RECTANGLE',
  parent: P,
  overrides: { x, y, width: 20, height: 10, ...extra }
})
const node = (type: string, parent: string, overrides: Op = {}): Op => ({ op: 'createNode', type, parent, overrides })
const END: Op[] = [{ op: 'editorState' }, { op: 'editorEvents' }]
const readOnly = {
  librarySource: {
    identity: { libraryId: 'lib\ud83d', assetKey: 'k', revisionId: 'r' },
    readOnly: true,
    sourceNodeId: null
  }
}

const HAND: Op[][] = [
  // the editor itself
  [{ op: 'select', ids: [] }, { op: 'editorState' }, { op: 'editorCreate' }, { op: 'editorCreate' }, ...END],
  [{ op: 'deleteNode', id: P }, { op: 'editorCreate' }, { op: 'editorState' }],
  [{ op: 'createPage', name: 'Second' }, { op: 'editorCreate' }, ...END],
  // argument errors
  [
    { op: 'editorCreate' },
    { op: 'select', ids: 'x' },
    { op: 'select', ids: [1] },
    { op: 'select', ids: null, additive: 'yes' },
    { op: 'reparentNodes', ids: [] },
    { op: 'setChildOrder', parentId: P, order: [], label: 4 },
    { op: 'setChildOrder', order: [] },
    { op: 'setChildOrder', parentId: P, order: 'a' },
    { op: 'toggleNodeLock' },
    { op: 'renameNode', id: P },
    { op: 'renameNode', name: 'x' },
    { op: 'enterContainer' },
    { op: 'nope' },
    ...END
  ],
  // selection
  [
    { op: 'editorCreate' },
    node('FRAME', P, { x: 0, y: 0, width: 100, height: 100 }),
    node('RECTANGLE', '0:3', { x: 5, y: 5, width: 10, height: 10 }),
    rect(200, 0),
    { op: 'select', ids: ['0:3', '0:4', '0:5', '0:4', 'missing'] },
    { op: 'select', ids: ['0:4'], additive: true },
    { op: 'select', ids: ['0:5'], additive: true },
    { op: 'select', ids: ['0:3'], additive: true },
    { op: 'select', ids: ['0:4'], additive: true },
    { op: 'selectAll' },
    { op: 'select', ids: ['0:5'] },
    { op: 'selectInverse' },
    { op: 'selectInverse' },
    { op: 'clearSelection' },
    { op: 'clearSelection' },
    { op: 'select', ids: ['\ud800'] },
    ...END
  ],
  [
    { op: 'editorCreate' },
    node('STICKY', P, { x: 0, y: 0, width: 100, height: 100 }),
    node('TEXT', '0:3', { text: 'hi' }),
    node('FRAME', '0:4', {}),
    { op: 'select', ids: ['0:4'] },
    { op: 'select', ids: ['0:5', '0:3'] },
    { op: 'renameNode', id: '0:3', name: '  Note  ' },
    { op: 'renameNode', id: '0:4', name: '﻿　' },
    { op: 'renameNode', id: '0:4', name: 'Text' },
    { op: 'renameNode', id: '0:4', name: '\u0085x' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    ...END,
    { op: 'getNode', id: '0:3' },
    { op: 'getNode', id: '0:4' }
  ],
  // group and frame, with undo and redo
  [
    { op: 'editorCreate' },
    rect(10, 10),
    rect(50, 5, { rotation: 30 }),
    rect(90, 90, { visible: false }),
    { op: 'groupSelected' },
    { op: 'frameSelection' },
    { op: 'select', ids: ['0:5', '0:3', '0:4'] },
    { op: 'groupSelected' },
    { op: 'renameNode', id: '0:6', name: 'Renamed' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'getNode', id: '0:6' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'getNode', id: '0:6' },
    { op: 'select', ids: ['0:3', '0:4'] },
    { op: 'frameSelection' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    ...END
  ],
  [
    { op: 'editorCreate' },
    node('GROUP', P, { name: 'Group 3' }),
    node('FRAME', P, { name: 'Group 007' }),
    node('FRAME', '0:4', { name: 'Group 12' }),
    node('FRAME', P, { name: 'Group 99999999999999999999999' }),
    node('FRAME', P, { name: 'Group 1e3' }),
    node('FRAME', P, { name: 'Group ٣٣' }),
    node('FRAME', P, { name: 'Frame 4' }),
    rect(0, 0),
    rect(30, 0),
    { op: 'select', ids: ['0:10'] },
    { op: 'groupSelected' },
    { op: 'select', ids: ['0:11'] },
    { op: 'frameSelection' },
    { op: 'createPage', name: 'Other' },
    node('RECTANGLE', '0:14', { x: 1, y: 1, width: 2, height: 2 }),
    { op: 'select', ids: ['0:15'] },
    { op: 'groupSelected' },
    ...END,
    { op: 'getNode', id: '0:12' },
    { op: 'getNode', id: '0:13' },
    { op: 'getNode', id: '0:16' }
  ],
  [
    { op: 'editorCreate' },
    { op: 'groupSelected' },
    node('FRAME', P, {}),
    rect(0, 0),
    node('RECTANGLE', '0:3', { x: 1, y: 1, width: 1, height: 1 }),
    { op: 'select', ids: ['0:4', '0:5'], additive: true },
    { op: 'groupSelected' },
    { op: 'frameSelection' },
    { op: 'ungroupSelected' },
    { op: 'select', ids: ['0:3'] },
    { op: 'ungroupSelected' },
    { op: 'select', ids: ['0:3', '0:4'], additive: true },
    { op: 'ungroupSelected' },
    ...END
  ],
  // ungroup
  [
    { op: 'editorCreate' },
    rect(0, 0),
    rect(40, 0),
    rect(80, 0),
    { op: 'select', ids: ['0:4', '0:5'] },
    { op: 'groupSelected' },
    { op: 'enterContainer', id: '0:6' },
    { op: 'ungroupSelected' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'editorState' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'editorState' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'undoAction' },
    { op: 'getNode', id: '0:6' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    ...END
  ],
  [
    { op: 'editorCreate' },
    node('GROUP', P, { x: 5, y: 5, width: 10, height: 10 }),
    { op: 'select', ids: ['0:3'] },
    { op: 'ungroupSelected' },
    { op: 'undoAction' },
    node('GROUP', '0:3', {}),
    node('RECTANGLE', '0:4', { width: 3, height: 3 }),
    { op: 'select', ids: ['0:4'] },
    { op: 'ungroupSelected' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    ...END
  ],
  // reparenting
  [
    { op: 'editorCreate' },
    node('SECTION', P, {}),
    node('FRAME', P, {}),
    node('SECTION', P, {}),
    rect(0, 0),
    { op: 'reparentNodes', ids: ['0:3'], parentId: '0:4' },
    { op: 'reparentNodes', ids: ['0:3', '0:6'], parentId: '0:5' },
    { op: 'reparentNodes', ids: ['0:6', '0:4'], parentId: '0:3' },
    { op: 'reparentNodes', ids: ['0:6'], parentId: 'missing' },
    { op: 'reparentNodes', ids: ['missing'], parentId: '0:4' },
    { op: 'reparentNodes', ids: [], parentId: '0:4' },
    { op: 'reparentNodes', ids: ['0:4'], parentId: '0:4' },
    ...END
  ],
  [
    { op: 'editorCreate' },
    node('COMPONENT', P, { width: 50, height: 50 }),
    { op: 'createInstance', componentId: '0:3', parent: P },
    node('FRAME', P, {}),
    { op: 'reparentNodes', ids: ['0:4'], parentId: '0:3' },
    { op: 'reparentNodes', ids: ['0:5'], parentId: '0:4' },
    node('RECTANGLE', '0:3', { width: 5, height: 5 }),
    { op: 'syncInstances', componentId: '0:3' },
    { op: 'getNode', id: '0:4' },
    { op: 'select', ids: ['0:4'] },
    { op: 'groupSelected' },
    ...END
  ],
  // child order and z-order
  [
    { op: 'editorCreate' },
    rect(0, 0),
    rect(1, 0),
    rect(2, 0),
    rect(3, 0),
    { op: 'setChildOrder', parentId: P, order: ['0:3', '0:4', '0:5', '0:6'] },
    { op: 'setChildOrder', parentId: 'missing', order: ['0:3'] },
    { op: 'setChildOrder', parentId: P, order: ['0:6', '0:5', '0:4', '0:3'] },
    { op: 'setChildOrder', parentId: P, order: ['0:3'], label: 'Custom' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'select', ids: ['0:4', '0:6'] },
    { op: 'bringForward' },
    { op: 'bringForward' },
    { op: 'bringForward' },
    { op: 'sendBackward' },
    { op: 'bringToFront' },
    { op: 'sendToBack' },
    { op: 'sendToBack' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'clearSelection' },
    { op: 'bringToFront' },
    ...END
  ],
  [
    { op: 'editorCreate' },
    node('FRAME', P, {}),
    node('RECTANGLE', '0:3', {}),
    node('RECTANGLE', '0:3', {}),
    rect(0, 0),
    rect(0, 0),
    { op: 'select', ids: ['0:5', '0:7'] },
    { op: 'sendBackward' },
    { op: 'bringToFront' },
    { op: 'select', ids: ['0:4', '0:6'] },
    { op: 'sendBackward' },
    { op: 'sendToBack' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    ...END
  ],
  // read-only library layers
  [
    { op: 'editorCreate' },
    node('FRAME', P, readOnly),
    node('RECTANGLE', '0:3', {}),
    node('RECTANGLE', '0:3', {}),
    rect(0, 0),
    { op: 'setChildOrder', parentId: '0:3', order: ['0:5', '0:4'] },
    { op: 'setChildOrder', parentId: P, order: ['0:6', '0:3'] },
    { op: 'setChildOrder', parentId: P, order: ['0:3', '0:6'] },
    { op: 'select', ids: ['0:4'] },
    { op: 'bringToFront' },
    { op: 'toggleLock' },
    { op: 'toggleNodeLock', id: '0:5' },
    { op: 'select', ids: ['0:6'] },
    { op: 'bringToFront' },
    { op: 'sendToBack' },
    { op: 'toggleLock' },
    ...END
  ],
  // lock
  [
    { op: 'editorCreate' },
    rect(0, 0),
    rect(0, 0, { locked: true }),
    { op: 'toggleNodeLock', id: '0:3' },
    { op: 'toggleNodeLock', id: 'missing' },
    { op: 'select', ids: ['0:3', '0:4', 'missing'] },
    { op: 'toggleLock' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'clearSelection' },
    { op: 'toggleLock' },
    ...END
  ],
  // rename
  [
    { op: 'editorCreate' },
    rect(0, 0, { name: 'Box' }),
    node('TEXT', P, { name: 'Label', autoRename: true }),
    node('BOOLEAN_OPERATION', P, {}),
    { op: 'renameNode', id: '0:3', name: 'Box' },
    { op: 'renameNode', id: '0:3', name: ' \n\t ' },
    { op: 'renameNode', id: '0:4', name: 'Title' },
    { op: 'renameNode', id: '0:5', name: '' },
    { op: 'renameNode', id: 'missing', name: 'x' },
    { op: 'renameNode', id: '0:3', name: '\udc00 a' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    ...END,
    { op: 'getNode', id: '0:3' },
    { op: 'getNode', id: '0:4' },
    { op: 'getNode', id: '0:5' }
  ],
  // undo with nothing, entered containers
  [
    { op: 'editorCreate' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    node('FRAME', P, {}),
    { op: 'enterContainer', id: '0:3' },
    { op: 'undoAction' },
    { op: 'enterContainer', id: 'gone' },
    { op: 'redoAction' },
    { op: 'enterContainer', id: '' },
    { op: 'undoAction' },
    ...END
  ],
  // nested scopes and S1 operations between editor operations
  [
    { op: 'editorCreate' },
    rect(0, 0),
    rect(10, 10),
    { op: 'withLayoutMutations', ops: [{ op: 'select', ids: ['0:3', '0:4'] }, { op: 'groupSelected' }] },
    { op: 'deleteNode', id: '0:5' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'undoAction' },
    ...END
  ]
]

/** mulberry32: a small deterministic PRNG. */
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

function generated(seed: number): Op[][] {
  const random = mulberry32(seed)
  const pick = <T>(list: readonly T[]): T => list[Math.floor(random() * list.length)]
  const scripts: Op[][] = []
  for (let n = 0; n < GENERATED; n++) {
    let next = 2
    const ids: string[] = []
    const containers: string[] = [P]
    const ops: Op[] = [{ op: 'editorCreate' }]
    const make = (type: string, parent: string) => {
      ops.push(
        node(type, parent, {
          x: Math.round(random() * 200 - 50),
          y: Math.round(random() * 200 - 50),
          width: 1 + Math.round(random() * 80),
          height: 1 + Math.round(random() * 80),
          ...(random() < 0.2 ? { rotation: Math.round(random() * 360) } : {}),
          ...(random() < 0.1 ? { visible: false } : {}),
          ...(random() < 0.1 ? { locked: true } : {}),
          ...(random() < 0.2 ? { name: `Group ${Math.floor(random() * 5)}` } : {})
        })
      )
      const id = `0:${++next}`
      ids.push(id)
      if (type !== 'RECTANGLE' && type !== 'ELLIPSE') containers.push(id)
    }
    const count = 3 + Math.floor(random() * 6)
    for (let i = 0; i < count; i++) make(pick(['RECTANGLE', 'ELLIPSE', 'FRAME', 'GROUP', 'SECTION']), pick(containers))
    const anyId = () => (random() < 0.08 ? 'missing' : pick([...ids, ...containers]))
    const some = () => Array.from({ length: Math.floor(random() * 4) }, anyId)
    for (let i = 0; i < GENERATED_LENGTH; i++) {
      const r = random()
      if (r < 0.2) ops.push({ op: 'select', ids: some(), ...(random() < 0.3 ? { additive: true } : {}) })
      else if (r < 0.3) ops.push({ op: pick(['groupSelected', 'frameSelection']) })
      else if (r < 0.36) ops.push({ op: 'ungroupSelected' })
      else if (r < 0.42) ops.push({ op: 'reparentNodes', ids: some(), parentId: anyId() })
      else if (r < 0.47) ops.push({ op: 'setChildOrder', parentId: pick(containers), order: some() })
      else if (r < 0.57) ops.push({ op: pick(['bringForward', 'sendBackward', 'bringToFront', 'sendToBack']) })
      else if (r < 0.62) ops.push({ op: pick(['toggleLock', 'selectAll', 'selectInverse', 'clearSelection']) })
      else if (r < 0.66) ops.push({ op: 'toggleNodeLock', id: anyId() })
      else if (r < 0.7) ops.push({ op: 'renameNode', id: anyId(), name: pick(['', ' A ', 'Group 9', 'x']) })
      else if (r < 0.74) ops.push({ op: 'enterContainer', id: anyId() })
      else if (r < 0.88) ops.push({ op: 'undoAction' })
      else if (r < 0.96) ops.push({ op: 'redoAction' })
      else ops.push({ op: 'editorState' })
    }
    ops.push(...END)
    scripts.push(ops)
  }
  return scripts
}

const lines = [...HAND, ...generated(SEED)].map((ops) =>
  JSON.stringify({ fn: 'runEditorScript', args: [JSON.stringify(ops)] })
)
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${lines.join('\n')}\n`)
