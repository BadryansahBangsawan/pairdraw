/**
 * Patched `.fig` write scripts for `core-editor-e9-rs/inputs.jsonl` (slice E9i), appended by
 * `build-inputs.ts`:
 * 1. Real `.fig` fixtures (`circle-text`, `slots`, `design-system`) opened with archive
 *    registration (`figOpenPatchable`), saved unchanged (archive reuse + `renameFigArchive`),
 *    and edited (rename, move, resize, recolor, delete, add, reparent, reorder, text, variables,
 *    instances, multi-page component-use load, pending page loaded after edit, document settings)
 *    then saved with `reopen: true` (comparing both decoded archive contents per ADR-031 and the
 *    reopened graph).
 * 2. Hand cases for every branch and thrown error of `packages/fig/src/record-patch/**`,
 *    `renameFigArchive`, and `encodeFigFilePayload`.
 * 3. Seeded edit generator (mulberry32) over `circle-text.fig` and `slots.fig`.
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

import { deflateSync, unzipSync, zipSync } from 'fflate'

import { writeFigArchive } from '../../../../../packages/fig/src/archive.ts'
import { getCompiledSchema, getSchemaBytes } from '../../../../../packages/kiwi/src/fig/codec.ts'
import { computeImageHash } from '../../../../../packages/scene-graph/src/images.ts'
import { b64, canvas } from './fig-inputs.ts'

type Op = Record<string, unknown>

export const patchLines: string[] = []
export const patchLabels: string[] = []

const FIXTURES = join(import.meta.dirname, '../../../fixtures')
const add = (label: string, ...ops: Op[]) => {
  patchLabels.push(label)
  patchLines.push(JSON.stringify([{ op: 'editorCreate' }, ...ops]))
}

const circleTextB64 = readFileSync(join(FIXTURES, 'circle-text.fig')).toString('base64')
const slotsB64 = readFileSync(join(FIXTURES, 'slots.fig')).toString('base64')
const designSystemB64 = readFileSync(join(FIXTURES, 'design-system.fig')).toString('base64')

const RED = { type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, blendMode: 'NORMAL' }
const BLUE = { type: 'SOLID', color: { r: 0, g: 0.3, b: 1, a: 1 }, opacity: 0.9, visible: true, blendMode: 'NORMAL' }

const open = (file: string, extra: Op = {}): Op => ({ op: 'figOpenPatchable', file, name: 'a', ...extra })
const edit = (...ops: Op[]): Op => ({ op: 'figPatchEdit', name: 'a', ops })
const save = (extra: Op = {}): Op => ({ op: 'figPatchSave', name: 'a', reopen: true, ...extra })

// --- 1. Unchanged archive reuse & renameFigArchive on real fixtures ----------------------------
add('patch unchanged circle-text', { op: 'figFile', name: 'f', data: circleTextB64 }, open('f'), save())
add('patch unchanged circle-text rename', { op: 'figFile', name: 'f', data: circleTextB64 }, open('f'), save({ documentName: 'Renamed Circle' }))
add('patch unchanged slots', { op: 'figFile', name: 'f', data: slotsB64 }, open('f'), save())
add('patch unchanged slots rename', { op: 'figFile', name: 'f', data: slotsB64 }, open('f'), save({ documentName: 'Renamed Slots' }))
add('patch unchanged design-system', { op: 'figFile', name: 'f', data: designSystemB64 }, open('f'), save({ reopen: false }))
add('patch unchanged design-system rename', { op: 'figFile', name: 'f', data: designSystemB64 }, open('f'), save({ reopen: false, documentName: 'DS Copy' }))

// --- 1b. Images: `writePatchedFigFile` names every image reference by its SHA-1 and writes the
// images the archive lacks (`nameImagesForFigma` / `figImageEntries` / the archived-name filter) ---
const archivedImageBytes = new Uint8Array([7, 8, 9])
const archivedImageHash = computeImageHash(archivedImageBytes)
const circleTextParts = unzipSync(new Uint8Array(readFileSync(join(FIXTURES, 'circle-text.fig'))))
const withArchivedImage = Buffer.from(
  zipSync({ ...circleTextParts, [`images/${archivedImageHash}`]: archivedImageBytes })
).toString('base64')
add(
  'patch new image and shader paint',
  { op: 'figFile', name: 'f', data: circleTextB64 },
  open('f'),
  edit(
    { op: 'ioSetImage', hash: 'aabbccdd', bytes: [1, 2, 3] },
    { op: 'ioSetImage', hash: 'unreferenced', bytes: [4, 5, 6] },
    {
      op: 'createNode',
      type: 'RECTANGLE',
      parent: '0:3',
      overrides: {
        name: 'Img',
        width: 10,
        height: 10,
        fills: [
          {
            type: 'IMAGE',
            imageHash: 'aabbccdd',
            imageScaleMode: 'FILL',
            color: { r: 1, g: 1, b: 1, a: 1 },
            opacity: 1,
            visible: true
          }
        ],
        pluginData: [
          {
            pluginId: 'pairdraw',
            key: 'shader',
            value: JSON.stringify({
              image: 'aabbccdd',
              preset: { components: [{ type: 'Swirl', props: {} }] }
            })
          }
        ]
      }
    }
  ),
  save()
)
add(
  'patch image already in the archive',
  { op: 'figFile', name: 'f', data: withArchivedImage },
  open('f'),
  edit(
    { op: 'ioSetImage', hash: 'old-name', bytes: [7, 8, 9] },
    {
      op: 'updateNode',
      id: '0:3',
      changes: {
        fills: [
          {
            type: 'IMAGE',
            imageHash: 'old-name',
            imageScaleMode: 'FILL',
            color: { r: 1, g: 1, b: 1, a: 1 },
            opacity: 1,
            visible: true
          }
        ]
      }
    }
  ),
  save()
)

// --- 2. Real fixture edits: circle-text.fig ----------------------------------------------------
add(
  'circle-text rename and move',
  { op: 'figFile', name: 'f', data: circleTextB64 },
  open('f'),
  edit(
    { op: 'updateNode', id: '0:4', changes: { name: 'Back Renamed', x: 12, y: 34 } },
    { op: 'updateNode', id: '0:3', changes: { width: 500, height: 400 } }
  ),
  save({ documentName: 'Circle Moved' })
)
add(
  'circle-text recolor and delete',
  { op: 'figFile', name: 'f', data: circleTextB64 },
  open('f'),
  edit(
    { op: 'updateNode', id: '0:4', changes: { fills: [RED] } },
    { op: 'deleteNode', id: '0:6' }
  ),
  save()
)
add(
  'circle-text add and reparent and reorder',
  { op: 'figFile', name: 'f', data: circleTextB64 },
  open('f'),
  edit(
    { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'Added', width: 50, height: 30, fills: [BLUE] } },
    { op: 'reparentNode', id: '0:4', parent: '0:5' }
  ),
  save()
)
add(
  'circle-text change text with saved glyphs and empty text',
  { op: 'figFile', name: 'f', data: circleTextB64 },
  open('f'),
  edit(
    { op: 'updateNode', id: '0:7', changes: { text: '', name: 'ClearedText' } }
  ),
  save()
)
add(
  'circle-text add variables and bind',
  { op: 'figFile', name: 'f', data: circleTextB64 },
  open('f'),
  edit(
    { op: 'addCollection', collection: { id: 'col:1', name: 'Theme', modes: [{ modeId: 'm:1', name: 'Light' }, { modeId: 'm:2', name: 'Dark' }], defaultModeId: 'm:1', variableIds: [] } },
    { op: 'addVariable', variable: { id: 'var:c', name: 'Brand', type: 'COLOR', collectionId: 'col:1', valuesByMode: { 'm:1': { r: 0.2, g: 0.4, b: 0.8, a: 1 }, 'm:2': { r: 0.8, g: 0.2, b: 0.4, a: 1 } }, description: 'Primary', hiddenFromPublishing: false } },
    { op: 'addVariable', variable: { id: 'var:n', name: 'Radius', type: 'FLOAT', collectionId: 'col:1', valuesByMode: { 'm:1': 8, 'm:2': 16 }, description: '', hiddenFromPublishing: true } },
    { op: 'addVariable', variable: { id: 'var:s', name: 'Title', type: 'STRING', collectionId: 'col:1', valuesByMode: { 'm:1': 'Hi', 'm:2': 'Bye' }, description: '', hiddenFromPublishing: false } },
    { op: 'addVariable', variable: { id: 'var:b', name: 'Show', type: 'BOOLEAN', collectionId: 'col:1', valuesByMode: { 'm:1': true, 'm:2': false }, description: '', hiddenFromPublishing: false } },
    { op: 'addVariable', variable: { id: 'var:alias', name: 'AliasBrand', type: 'COLOR', collectionId: 'col:1', valuesByMode: { 'm:1': { aliasId: 'var:c' }, 'm:2': { expression: 'COMPOSE_COLOR', color: { aliasId: 'var:c' }, opacity: 0.5 } }, description: '', hiddenFromPublishing: false } },
    { op: 'addVariable', variable: { id: 'var:formula', name: 'DoubleRadius', type: 'FLOAT', collectionId: 'col:1', valuesByMode: { 'm:1': { expression: 'FORMULA', type: 'FLOAT', value: { operator: 'multiply', operands: [{ aliasId: 'var:n' }, 2] } }, 'm:2': 32 }, description: '', hiddenFromPublishing: false } },
    { op: 'bindVariable', nodeId: '0:4', field: 'fills/0/color', variableId: 'var:c' },
    { op: 'updateNode', id: '0:3', changes: { variableModes: { 'col:1': 'm:2' } } }
  ),
  save()
)
add(
  'circle-text document settings change',
  { op: 'figFile', name: 'f', data: circleTextB64 },
  open('f'),
  edit({ op: 'setDocumentSettings', documentColorSpace: 'display-p3', documentKind: 'board' }),
  save({ documentName: 'Board' })
)

// --- 3. Real fixture edits: slots.fig (variables, components, instances, multi-page) -----------
add(
  'slots edit variable value',
  { op: 'figFile', name: 'f', data: slotsB64 },
  open('f'),
  edit(
    { op: 'updateVariable', id: '13:3', mutator: 'rename', name: 'Label Renamed' },
    { op: 'updateVariable', id: '13:3', mutator: 'setValue', modeId: '13:0', value: 'Updated' }
  ),
  save()
)
add(
  'slots edit component updates instances',
  { op: 'figFile', name: 'f', data: slotsB64 },
  open('f'),
  edit({ op: 'updateNode', id: '13:5', changes: { fills: [RED], opacity: 0.8 } }),
  save()
)
add(
  'slots edit instance override',
  { op: 'figFile', name: 'f', data: slotsB64 },
  open('f'),
  edit({ op: 'updateNode', id: '13:9', changes: { x: 250, opacity: 0.7 } }),
  save()
)
add(
  'slots create new instance and delete existing instance',
  { op: 'figFile', name: 'f', data: slotsB64 },
  open('f'),
  edit(
    { op: 'createInstance', componentId: '13:5', parent: '0:1' },
    { op: 'deleteNode', id: '13:9' }
  ),
  save()
)
add(
  'slots first-page edit then populate second page (loadedAfterEdits)',
  { op: 'figFile', name: 'f', data: slotsB64 },
  open('f', { populate: 'first-page' }),
  edit(
    { op: 'updateNode', id: '13:9', changes: { name: 'Edited Direct' } },
    { op: 'populatePage', sourceId: '13:14' },
    { op: 'updateNode', id: '14:15', changes: { opacity: 0.9 } }
  ),
  save()
)

add(
  'slots populate second page without prior edit then edit symbol',
  { op: 'figFile', name: 'f', data: slotsB64 },
  open('f', { populate: 'first-page' }),
  edit(
    { op: 'populatePage', sourceId: '13:14' },
    { op: 'updateNode', id: '14:15', changes: { opacity: 0.9 } }
  ),
  save()
)

// --- 4. Direct unit cases for packages/fig/src/record-patch/**, renameFigArchive, payload ------
const G = (sessionID: number, localID: number) => ({ sessionID, localID })
const rec = (id: number, parent: number | null, type: string, extra: Record<string, unknown> = {}) => ({
  guid: G(0, id),
  phase: 'CREATED',
  ...(parent === null ? {} : { parentIndex: { guid: G(0, parent), position: String.fromCharCode(33 + (id % 80)) } }),
  type,
  name: `n${id}`,
  ...extra
})

// patchFigRecords: field patch (set, unset, symbolOverrides add/update/remove, derivedSymbolData),
// removed subtree + moved child out of removed parent, new parent before child, replaceVariables,
// releasedSlotContent & placeNewSlotContent.
const patchArchiveRecords = [
  rec(0, null, 'DOCUMENT'),
  rec(1, 0, 'CANVAS', { name: 'Page 1' }),
  rec(2, 0, 'CANVAS', { name: 'Internal', internalOnly: true }),
  rec(10, 1, 'FRAME', { opacity: 0.5, visible: true }),
  rec(11, 10, 'RECTANGLE'),
  rec(12, 10, 'RECTANGLE'),
  rec(20, 1, 'INSTANCE', {
    symbolData: {
      symbolID: G(0, 30),
      symbolOverrides: [
        { guidPath: { guids: [G(0, 31)] }, name: 'OldA', opacity: 0.5 },
        { guidPath: { guids: [G(0, 32)] }, name: 'RemoveMe' }
      ]
    },
    derivedSymbolData: [{ guidPath: { guids: [G(0, 31)] }, size: { x: 10, y: 10 } }],
    componentPropAssignments: [{ defID: G(0, 99), value: { slotContentIdValue: { guid: G(0, 40) } } }]
  }),
  rec(40, 2, 'FRAME', { isSlotContent: true }),
  rec(41, 40, 'RECTANGLE'),
  rec(50, 2, 'VARIABLE_SET', { name: 'SetA' }),
  rec(51, 2, 'VARIABLE', { name: 'VarKeep' }),
  rec(52, 2, 'VARIABLE', { name: 'VarDrop' })
]

add('record-patch patchFigRecords comprehensive', {
  op: 'figRecordPatch',
  kind: 'patchFigRecords',
  archive: patchArchiveRecords,
  patch: {
    records: [
      rec(61, 60, 'RECTANGLE', { name: 'ChildBeforeParent' }),
      rec(60, 1, 'FRAME', { name: 'NewParent' }),
      rec(53, 2, 'VARIABLE', { name: 'VarNew' }),
      rec(45, 2, 'FRAME', { isSlotContent: true, name: 'NewSlotFrame' })
    ],
    fields: [
      {
        guid: G(0, 12),
        set: { parentIndex: { guid: G(0, 1), position: 'z' }, name: 'Rescued' },
        unset: []
      },
      {
        guid: G(0, 20),
        set: { name: 'InstPatched', componentPropAssignments: [{ defID: G(0, 99), value: { slotContentIdValue: { guid: G(0, 45) } } }] },
        unset: ['visible'],
        symbolOverrides: {
          entries: [
            { path: [G(0, 31)], set: { name: 'NewA' }, unset: ['opacity'] },
            { path: [G(0, 33)], set: { name: 'AddedOv' }, unset: [] }
          ],
          removed: [[G(0, 32)]]
        },
        derivedSymbolData: {
          entries: [{ path: [G(0, 31)], set: { size: { x: 20, y: 30 } }, unset: [] }],
          removed: []
        }
      },
      { guid: G(0, 50), set: {}, unset: [] },
      { guid: G(0, 51), set: { name: 'VarKeepRenamed' }, unset: [] }
    ],
    blobs: [],
    removed: [G(0, 10)],
    replaceVariables: true
  }
})

// Hand cases: negative sessionID, non-integer slotContentIdValue GUID (JS parseInt parity),
// and invalid non-numeric GUID validation at the driver seam.
add(
  'record-patch patchFigRecords negative sessionID and float slotContentIdValue and invalid GUID',
  {
    op: 'figRecordPatch',
    kind: 'patchFigRecords',
    archive: [
      { ...rec(0, null, 'DOCUMENT'), guid: G(-7, 0) },
      rec(1, 0, 'CANVAS', { name: 'Page 1' }),
      rec(2, 0, 'CANVAS', { name: 'Internal', internalOnly: true }),
      rec(20, 1, 'INSTANCE', {
        componentPropAssignments: [
          { value: { slotContentIdValue: { guid: G(0, 1.5) } } }
        ]
      })
    ],
    patch: { records: [], fields: [], blobs: [], removed: [G(0, 20)] }
  },
  {
    op: 'figRecordPatch',
    kind: 'patchFigRecords',
    archive: [{ ...rec(0, null, 'DOCUMENT'), guid: { sessionID: null, localID: 0 } }],
    patch: { records: [], fields: [], blobs: [], removed: [] }
  },
  {
    op: 'figRecordPatch',
    kind: 'patchFigRecords',
    archive: [rec(0, null, 'DOCUMENT')],
    patch: { records: [], fields: [], blobs: [], removed: [{ sessionID: 0, localID: 'x' }] }
  }
)

// figComponentUsePages: direct, nested symbol-in-symbol, overriddenSymbolID, cycle
const compPagesRecords = [
  rec(0, null, 'DOCUMENT'),
  rec(1, 0, 'CANVAS'),
  rec(2, 0, 'CANVAS'),
  rec(3, 0, 'CANVAS'),
  rec(10, 1, 'SYMBOL'),
  rec(11, 1, 'SYMBOL'),
  rec(12, 11, 'INSTANCE', { symbolData: { symbolID: G(0, 10) } }),
  rec(20, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 11) } }),
  rec(30, 3, 'INSTANCE', { symbolData: { symbolID: G(0, 99), symbolOverrides: [{ overriddenSymbolID: G(0, 10) }] } })
]
add('record-patch figComponentUsePages', {
  op: 'figRecordPatch',
  kind: 'figComponentUsePages',
  records: compPagesRecords,
  componentIds: ['0:10']
})
add('record-patch figArchiveComponentUsePages slots', {
  op: 'figFile',
  name: 's',
  data: slotsB64
}, {
  op: 'figRecordPatch',
  kind: 'figArchiveComponentUsePages',
  file: 's',
  componentIds: ['13:5']
})

// figRecordBytes, appendFigRecordBytes, patchFigMessage + error branches
const schemaDeflated = deflateSync(getSchemaBytes())
const validMsg = getCompiledSchema().encodeMessage({
  type: 'NODE_CHANGES',
  sessionID: 0,
  ackID: 0,
  nodeChanges: [rec(0, null, 'DOCUMENT'), rec(1, 0, 'CANVAS'), rec(10, 1, 'RECTANGLE')]
})
const emptyMsg = getCompiledSchema().encodeMessage({ type: 'NODE_CHANGES', sessionID: 0, ackID: 0, nodeChanges: [] })
const noRecordsMsg = getCompiledSchema().encodeMessage({ type: 'NODE_CHANGES', sessionID: 0, ackID: 0 })

add('record-patch figRecordBytes and appendFigRecordBytes',
  { op: 'figRecordPatch', kind: 'figRecordBytes', schemaDeflated: { $bytes: [...schemaDeflated] }, dataRaw: { $bytes: [...validMsg] }, ids: ['0:10'] },
  { op: 'figRecordPatch', kind: 'figRecordBytes', schemaDeflated: { $bytes: [...schemaDeflated] }, dataRaw: { $bytes: [...validMsg] }, ids: [] },
  { op: 'figRecordPatch', kind: 'appendFigRecordBytes', schemaDeflated: { $bytes: [...schemaDeflated] }, message: { $bytes: [...validMsg] }, chunks: [] },
  { op: 'figRecordPatch', kind: 'appendFigRecordBytes', schemaDeflated: { $bytes: [...schemaDeflated] }, message: { $bytes: [...noRecordsMsg] }, chunks: [{ $bytes: [0] }] },
  { op: 'figRecordPatch', kind: 'appendFigRecordBytes', schemaDeflated: { $bytes: [...schemaDeflated] }, message: { $bytes: [99, 0] }, chunks: [{ $bytes: [0] }] }
)

add('record-patch patchFigMessage success and errors',
  {
    op: 'figRecordPatch',
    kind: 'patchFigMessage',
    schemaDeflated: { $bytes: [...schemaDeflated] },
    dataRaw: { $bytes: [...validMsg] },
    patch: {
      records: [rec(11, 1, 'ELLIPSE')],
      fields: [{ guid: G(0, 10), set: { name: 'PatchedRect' }, unset: [] }],
      blobs: [{ $bytes: [1, 2, 3, 4] }],
      removed: [],
      replaceVariables: false
    }
  },
  {
    op: 'figRecordPatch',
    kind: 'patchFigMessage',
    schemaDeflated: { $bytes: [...schemaDeflated] },
    dataRaw: { $bytes: [...emptyMsg] },
    patch: { records: [], fields: [], blobs: [], removed: [], replaceVariables: false }
  },
  {
    op: 'figRecordPatch',
    kind: 'patchFigMessage',
    schemaDeflated: { $bytes: [...schemaDeflated] },
    dataRaw: { $bytes: [99, 0] },
    patch: { records: [], fields: [], blobs: [], removed: [], replaceVariables: false }
  }
)

// renameFigArchive: same name, new name, raw fig-kiwi container (null), missing meta.json (null)
const synthArchive = writeFigArchive({
  schemaDeflated,
  kiwiData: validMsg,
  thumbnailPNG: new Uint8Array([137, 80, 78, 71]),
  metaJSON: JSON.stringify({ file_name: 'Original', exported_at: '2026-01-01T00:00:00.000Z' })
})
const rawContainer = canvas([rec(0, null, 'DOCUMENT'), rec(1, 0, 'CANVAS')])
add('record-patch renameFigArchive branches',
  { op: 'figFile', name: 'z', data: b64(synthArchive) },
  { op: 'figFile', name: 'r', data: b64(rawContainer) },
  { op: 'figRecordPatch', kind: 'renameFigArchive', file: 'z', fileName: 'Original' },
  { op: 'figRecordPatch', kind: 'renameFigArchive', file: 'z', fileName: 'Renamed!' },
  { op: 'figRecordPatch', kind: 'renameFigArchive', file: 'r', fileName: 'X' }
)

// encodeFigFilePayload: empty & populated
add('record-patch encodeFigFilePayload',
  {
    op: 'figRecordPatch',
    kind: 'encodeFigFilePayload',
    schemaDeflated: { $bytes: [1, 2, 3] },
    kiwiData: { $bytes: [4, 5] },
    thumbnailPNG: { $bytes: [6] },
    metaJSON: '{"file_name":"A"}',
    images: [],
    fonts: []
  },
  {
    op: 'figRecordPatch',
    kind: 'encodeFigFilePayload',
    schemaDeflated: { $bytes: [10, 20] },
    kiwiData: { $bytes: [30, 40, 50] },
    thumbnailPNG: { $bytes: [60, 70] },
    metaJSON: '{"file_name":"Café"}',
    fontsJSON: '[{"family":"Inter"}]',
    images: [{ name: 'images/abc', data: { $bytes: [1, 2] } }],
    fonts: [{ name: 'fonts/0.ttf', data: { $bytes: [9, 8, 7] } }]
  }
)

// --- 5. Seeded edit generator (mulberry32) -----------------------------------------------------
function mulberry32(seed: number): () => number {
  let a = seed
  return () => {
    a = (a + 0x6d2b79f5) | 0
    let t = Math.imul(a ^ (a >>> 15), 1 | a)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}
const rand = mulberry32(20261219)
const pick = <T>(items: readonly T[]): T => items[Math.floor(rand() * items.length)]

for (let i = 0; i < 12; i++) {
  const ops: Op[] = []
  const count = 1 + Math.floor(rand() * 4)
  for (let step = 0; step < count; step++) {
    const roll = rand()
    if (roll < 0.25) {
      ops.push({ op: 'updateNode', id: pick(['0:3', '0:4', '0:5']), changes: { name: `N${i}_${step}` } })
    } else if (roll < 0.5) {
      ops.push({ op: 'updateNode', id: pick(['0:3', '0:4']), changes: { x: Math.floor(rand() * 100), y: Math.floor(rand() * 100) } })
    } else if (roll < 0.75) {
      ops.push({ op: 'updateNode', id: '0:4', changes: { fills: [pick([RED, BLUE])], opacity: pick([0.25, 0.5, 1]) } })
    } else {
      ops.push({ op: 'createNode', type: pick(['RECTANGLE', 'ELLIPSE', 'FRAME']), parent: '0:3', overrides: { name: `Gen${step}`, width: 20 + step * 5, height: 15 } })
    }
  }
  add(`gen circle-text #${i}`, { op: 'figFile', name: 'f', data: circleTextB64 }, open('f'), edit(...ops), save({ documentName: `GenC${i}` }))
}

for (let i = 0; i < 12; i++) {
  const ops: Op[] = []
  const count = 1 + Math.floor(rand() * 3)
  for (let step = 0; step < count; step++) {
    const roll = rand()
    if (roll < 0.3) {
      ops.push({ op: 'updateNode', id: pick(['13:5', '13:8', '13:9', '13:11']), changes: { opacity: pick([0.4, 0.7, 1]) } })
    } else if (roll < 0.6) {
      ops.push({ op: 'updateVariable', id: '13:3', mutator: 'setValue', modeId: '13:0', value: `V${i}_${step}` })
    } else if (roll < 0.8) {
      ops.push({ op: 'createInstance', componentId: pick(['13:5', '13:8']), parent: '0:1' })
    } else {
      ops.push({ op: 'createNode', type: 'RECTANGLE', parent: '0:1', overrides: { name: `SR${step}`, width: 30, height: 20 } })
    }
  }
  add(`gen slots #${i}`, { op: 'figFile', name: 'f', data: slotsB64 }, open('f'), edit(...ops), save())
}
