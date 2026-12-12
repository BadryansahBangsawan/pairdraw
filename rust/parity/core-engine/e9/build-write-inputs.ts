/**
 * The `.fig` writer scripts of `core-editor-e9-rs/inputs.jsonl` (slice E9d), appended by
 * `build-inputs.ts`: `ioWriteDocument` of a `.fig` over documents built by ops (every branch of
 * `export/setup.ts` and `export/index.ts` the Rust writer ports) and over the real fixtures
 * that open into a graph needing no text shaping. What the writer leaves to CanvasKit text
 * shaping, variable collections and images is not here; the driver answers those with
 * `Unported` (see `core-editor/src/e9/fig_write.rs`).
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

import { getCompiledSchema } from '../../../../packages/kiwi/src/fig/codec.ts'
import { b64, canvas } from './build-fig-inputs.ts'

type Op = Record<string, unknown>

export const writeLines: string[] = []
export const writeLabels: string[] = []

const FIXTURES = join(import.meta.dirname, '../../fixtures')
const ROOT_ID = '0:1'
const WRITE: Op = { op: 'ioWriteDocument', format: 'fig' }
const node = (id: string, type: string, parent: string | null, overrides: Record<string, unknown> = {}): Op => ({
  op: 'createNodeWithId',
  id,
  type,
  parent,
  overrides
})
const FIG = { rawSize: null, rawTransform: null, rawNodeFields: {}, layout: null, symbolOverrides: [], componentPropAssignments: [], derivedSymbolData: [], derivedSymbolDataLayoutVersion: null, uniformScaleFactor: null }
const imported = (id: string, extra: Record<string, unknown> = {}) => ({ format: 'fig', id, orderKey: null, editedFields: [], fig: { ...FIG, ...extra } })
const red = { type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, blendMode: 'NORMAL' }
const grad = {
  type: 'GRADIENT_LINEAR',
  color: { r: 0, g: 0, b: 0, a: 1 },
  opacity: 0.8,
  visible: true,
  gradientStops: [
    { color: { r: 1, g: 0, b: 0, a: 1 }, position: 0 },
    { color: { r: 0, g: 0, b: 1, a: 1 }, position: 1 }
  ],
  gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
}
const shadow = { type: 'DROP_SHADOW', color: { r: 0, g: 0, b: 0, a: 0.25 }, offset: { x: 0, y: 4 }, radius: 8, spread: 1, visible: true, blendMode: 'NORMAL' }

const add = (label: string, ...ops: Op[]) => {
  writeLabels.push(label)
  writeLines.push(JSON.stringify([{ op: 'editorCreate' }, ...ops]))
}

add('empty document', WRITE)
add('named document', { ...WRITE, documentName: 'My doc' })
add('empty name', { ...WRITE, documentName: '' })
add('unicode name', { ...WRITE, documentName: 'Café 😀 "x"\n' })
add('board kind', { op: 'ioSetDocumentFields', documentKind: 'board', figKiwiVersion: 105, documentColorSpace: 'srgb' }, node('f', 'FRAME', '0:2', { name: 'x' }), WRITE)
add('display-p3', { op: 'ioSetDocumentFields', documentColorSpace: 'display-p3', figKiwiVersion: 70 }, WRITE)
add('kiwi version', { op: 'ioSetDocumentFields', figKiwiVersion: 0 }, WRITE)
add(
  'shapes',
  node('f', 'FRAME', '0:2', { name: 'Frame', width: 100, height: 50, fills: [red, grad], effects: [shadow], cornerRadius: 4, clipsContent: true }),
  node('r', 'RECTANGLE', 'f', { name: 'R', x: 5, y: 6, width: 20, height: 10, fills: [red], strokes: [{ ...red, weight: 2, align: 'INSIDE' }] }),
  node('e', 'ELLIPSE', 'f', { name: 'E', width: 20, height: 20, opacity: 0.5, visible: false }),
  node('g', 'GROUP', 'f', { name: 'G' }),
  node('gr', 'RECTANGLE', 'g', {}),
  node('line', 'LINE', 'f', {}),
  node('star', 'STAR', '0:2', {}),
  node('poly', 'POLYGON', '0:2', {}),
  { ...WRITE, documentName: 'Shapes' }
)
add(
  'empty text and auto layout',
  node('f', 'FRAME', '0:2', { name: 'Auto', layoutMode: 'HORIZONTAL', itemSpacing: 8, paddingLeft: 4, paddingTop: 2 }),
  node('t', 'TEXT', 'f', { name: 'T', text: '' }),
  node('s', 'SECTION', '0:2', {}),
  WRITE
)
add(
  'several pages',
  node('p2', 'CANVAS', ROOT_ID, { name: 'Cover' }),
  node('p3', 'CANVAS', ROOT_ID, { name: 'Third' }),
  node('a', 'FRAME', '0:2', { name: 'A' }),
  node('b', 'FRAME', 'p2', { name: 'B' }),
  node('c', 'FRAME', 'p3', { name: 'C' }),
  WRITE,
  { ...WRITE, thumbnailPageId: 'p2', documentName: '' },
  { ...WRITE, thumbnailPageId: 'p3' },
  { ...WRITE, thumbnailPageId: 'missing' }
)
add(
  'internal page',
  node('hid', 'CANVAS', ROOT_ID, { name: 'Internal', internalOnly: true }),
  node('a', 'FRAME', '0:2', { name: 'A' }),
  node('b', 'FRAME', 'hid', { name: 'B' }),
  WRITE
)
add(
  'components and instances',
  node('comp', 'COMPONENT', '0:2', { name: 'Comp', width: 40, height: 40 }),
  node('cr', 'RECTANGLE', 'comp', { fills: [red] }),
  node('inst', 'INSTANCE', '0:2', { componentId: 'comp', name: 'Inst' }),
  node('set', 'COMPONENT_SET', '0:2', {}),
  node('v-a', 'COMPONENT', 'set', {}),
  node('v-b', 'COMPONENT', 'set', {}),
  node('inst2', 'INSTANCE', '0:2', { componentId: 'v-b' }),
  node('gone', 'INSTANCE', '0:2', { componentId: 'missing' }),
  WRITE
)
add(
  'shared styles',
  node('sty', 'RECTANGLE', '0:2', { sharedStyleType: 'FILL', name: 'Brand', fills: [red] }),
  node('sty2', 'RECTANGLE', '0:2', { sharedStyleType: 'FILL', name: 'Imported', source: imported('1:5') }),
  node('users', 'RECTANGLE', '0:2', { fillStyleId: 'sty' }),
  node('a', 'FRAME', '0:2', {}),
  WRITE
)
add(
  'imported page and layers',
  node('pg', 'CANVAS', ROOT_ID, {
    name: 'Imported',
    source: imported('0:7', { rawNodeFields: { backgroundColor: { r: 0.5, g: 0.25, b: 0.75, a: 1 }, strokeJoin: 'ROUND', strokeWeight: 3 } })
  }),
  node('x', 'FRAME', 'pg', { name: 'X', source: imported('0:9') }),
  node('y', 'RECTANGLE', 'x', { name: 'Y', source: imported('0:10') }),
  node('dup', 'FRAME', 'pg', { name: 'Dup', source: imported('0:9') }),
  { ...WRITE, thumbnailPageId: 'pg' }
)
add(
  'layer ids that are guids',
  node('0:20', 'FRAME', '0:2', { name: 'Own guid' }),
  node('0:21', 'FRAME', '0:20', {}),
  node('7:3', 'FRAME', '0:2', {}),
  node('plain', 'FRAME', '0:2', {}),
  WRITE
)

add(
  'component properties and slot content',
  { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Button', width: 100, height: 40, componentPropertyDefinitions: [{ id: 'prop:show', name: 'Show', type: 'BOOLEAN', defaultValue: 'true' }, { id: 'prop:size', name: 'Size', type: 'VARIANT', defaultValue: 'md' }] } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'Bg', width: 80, height: 20, componentPropertyReferences: [{ propertyId: 'prop:show', field: 'VISIBLE' }] } },
  { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { name: 'IconSlot', width: 20, height: 20 } },
  { op: 'createSlotProperty', id: '0:5', propertyId: 'prop:icon' },
  { op: 'createInstance', componentId: '0:3', parent: '0:2' },
  { op: 'updateNode', id: '0:7', changes: { opacity: 0.75 } },
  { op: 'updateNode', id: '0:6', changes: { componentPropertyAssignments: { 'prop:show': 'true', 'prop:icon': 'custom' } } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:8', overrides: { name: 'CustomIcon', width: 16, height: 16 } },
  WRITE
)
add(
  'slot content with an internal page',
  node('hid', 'CANVAS', ROOT_ID, { name: 'Internal', internalOnly: true }),
  { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Button', width: 100, height: 40 } },
  { op: 'createNode', type: 'FRAME', parent: '0:3', overrides: { name: 'IconSlot' } },
  { op: 'createSlotProperty', id: '0:4', propertyId: 'prop:icon' },
  { op: 'createInstance', componentId: '0:3', parent: '0:2' },
  { op: 'updateNode', id: '0:5', changes: { componentPropertyAssignments: { 'prop:icon': 'custom' } } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:6', overrides: { name: 'CustomIcon' } },
  WRITE
)

// The write reads a page's saved background paints and guides, a component behaviour's property
// ids (which follow the GUIDs the export gives them), annotation categories and image names.
add(
  'saved page background and guides kept as read',
  node('pg', 'CANVAS', ROOT_ID, {
    name: 'Saved',
    guides: [
      { id: 'fig-guide:1:2', axis: 'x', position: 10, figGuid: { sessionID: 1, localID: 2 } },
      { id: 'guide:1', axis: 'y', position: 24 }
    ],
    source: imported('0:9', {
      rawNodeFields: {
        backgroundPaints: [red],
        backgroundColor: { r: 0.1, g: 0.2, b: 0.3, a: 1 },
        guides: [
          { axis: 'X', offset: 10, guid: { sessionID: 1, localID: 2 } },
          { axis: 'Y', offset: 24 }
        ]
      }
    })
  }),
  { ...WRITE, thumbnailPageId: 'pg' }
)
add(
  'saved page guides that no longer match',
  node('pg2', 'CANVAS', ROOT_ID, {
    name: 'Changed',
    guides: [{ id: 'guide:0', axis: 'y', position: 99 }],
    source: imported('0:10', {
      rawNodeFields: {
        guides: [{ axis: 'X', offset: 10 }],
        backgroundPaints: [grad],
        backgroundColor: { r: 0, g: 0, b: 0, a: 1 }
      }
    })
  }),
  { ...WRITE, thumbnailPageId: 'pg2' }
)
add(
  'annotation categories',
  {
    op: 'ioSetAnnotationCategories',
    categories: [
      { id: '1:2', label: 'Accessibility', color: 'teal', isPreset: true, customColor: null },
      { id: '7:3', label: 'Mine', color: 'red', isPreset: false, customColor: { r: 1, g: 0, b: 0, a: 1 } },
      { id: '4:4', label: 'Purple', color: 'violet', isPreset: false }
    ]
  },
  WRITE
)
add(
  'a component behaviour follows its property guids',
  {
    op: 'createNode',
    type: 'COMPONENT',
    parent: '0:2',
    overrides: {
      name: 'Switch',
      width: 40,
      height: 40,
      componentPropertyDefinitions: [
        { id: 'prop:on', name: 'On', type: 'BOOLEAN', defaultValue: 'true' }
      ]
    }
  },
  {
    op: 'updateNode',
    id: '0:3',
    changes: {
      pluginData: [
        {
          pluginId: 'pairdraw',
          key: 'behaviour',
          value: JSON.stringify({
            kind: 'toggle',
            booleans: { value: { propertyId: 'prop:on' } },
            numbers: {},
            parts: {}
          })
        }
      ]
    }
  },
  WRITE
)
add(
  'images named by their sha-1',
  { op: 'ioSetImage', hash: 'aabbccdd', bytes: [1, 2, 3] },
  { op: 'ioSetImage', hash: '00112233', bytes: [9, 9, 9] },
  node('img', 'RECTANGLE', '0:2', {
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
  }),
  WRITE
)

for (const name of ['circle-text']) {
  const data = readFileSync(join(FIXTURES, `${name}.fig`)).toString('base64')
  add(`fixture ${name}`, { op: 'figOpenDocument', data, name: 'a' }, { ...WRITE, opened: 'a', documentName: 'Saved' })
  add(`fixture ${name} twice`, { op: 'figOpenDocument', data, name: 'a' }, { ...WRITE, opened: 'a' }, { ...WRITE, opened: 'a', thumbnailPageId: '0:2' })
}
// Saved glyphs that carry a resize scale or a rotation: `bakeGlyphScale` writes a scale into the outline.
const outline = { $bytes: [1, 0, 0, 128, 63, 0, 0, 0, 64, 2, 0, 0, 64, 64, 0, 0, 128, 64, 3, 0, 0, 160, 64, 0, 0, 192, 64, 0, 0, 224, 64, 0, 0, 0, 65, 4, 0, 0, 16, 65, 0, 0, 32, 65, 0, 0, 48, 65, 0, 0, 64, 65, 0, 0, 80, 65, 0, 0, 96, 65, 0, 9, 1, 2] }
const simple = { $bytes: [1, 0, 0, 128, 63, 0, 0, 0, 64, 2, 0, 0, 64, 64, 0, 0, 128, 64, 0] }
add(
  'saved glyphs with a scale or a rotation',
  {
    op: 'createNode',
    type: 'TEXT',
    parent: '0:2',
    overrides: {
      name: 'Glyphs',
      text: 'abcdef',
      width: 120,
      height: 40,
      fontSize: 16,
      derivedTextGlyphs: [
        { commandsBlob: outline, x: 0, y: 14, fontSize: 16, firstCharacter: 0, advance: 10, rotation: 0.5 },
        { commandsBlob: simple, x: 10, y: 14, fontSize: 16, firstCharacter: 1, advance: 10, scaleX: 2, scaleY: 1 },
        { commandsBlob: simple, x: 20, y: 14, fontSize: 16, firstCharacter: 2, advance: 10, scaleX: 2, scaleY: 0.5, rotation: 0.7 },
        { commandsBlob: simple, x: 30, y: 14, fontSize: 16, firstCharacter: 3, advance: 10, scaleX: 1, scaleY: 1, rotation: 1.2 },
        { commandsBlob: { $bytes: [1, 0, 0, 128, 63, 0, 0] }, x: 40, y: 14, fontSize: 16, firstCharacter: 4, advance: 10, scaleX: 3, scaleY: 3 },
        { commandsBlob: outline, x: 50, y: 14, fontSize: 16, firstCharacter: 5, advance: 10, scaleX: 0.5, scaleY: 2, rotation: -0.4 }
      ]
    }
  },
  WRITE
)

// Layers an instance shows in place of its component's are written as plugin data on its record.
add(
  'a replaced layer',
  { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Comp', width: 40, height: 40 } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'Bg', width: 10, height: 10 } },
  { op: 'createInstance', componentId: '0:3', parent: '0:2' },
  { op: 'createNode', type: 'ELLIPSE', parent: '0:2', overrides: { name: 'New', width: 5, height: 5 } },
  { op: 'replaceInstanceLayer', id: '0:6', replacement: '0:7' },
  WRITE
)
add(
  'replaced layers: two in one instance, one in a nested instance, a frame with children',
  { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Inner', width: 40, height: 40 } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'A', width: 10, height: 10 } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { name: 'B', width: 10, height: 10 } },
  { op: 'createNode', type: 'FRAME', parent: '0:2', overrides: { name: 'Frame', width: 8, height: 8, fills: [red] } },
  { op: 'createNode', type: 'ELLIPSE', parent: '0:6', overrides: { name: 'Dot', width: 3, height: 3 } },
  { op: 'createNode', type: 'RECTANGLE', parent: '0:2', overrides: { name: 'Plain', width: 4, height: 4 } },
  { op: 'createNode', type: 'COMPONENT', parent: '0:2', overrides: { name: 'Outer', width: 60, height: 60 } },
  { op: 'createInstance', componentId: '0:3', parent: '0:9' },
  { op: 'createInstance', componentId: '0:9', parent: '0:2' },
  { op: 'createInstance', componentId: '0:3', parent: '0:2' },
  { op: 'replaceInstanceLayer', id: '0:15', replacement: '0:6' },
  { op: 'replaceInstanceLayer', id: '0:16', replacement: '0:8' },
  { op: 'replaceInstanceLayer', id: '0:12', replacement: '0:8' },
  WRITE
)

// A page load that fails rolls the graph back (`load-transaction.ts`); the write reads what is left.
const G = (session: number, local: number) => ({ sessionID: session, localID: local })
const rec = (id: number, parent: number | null, type: string, extra: Record<string, unknown> = {}): Record<string, unknown> => ({
  guid: G(0, id),
  phase: 'CREATED',
  ...(parent === null ? {} : { parentIndex: { guid: G(0, parent), position: String.fromCharCode(33 + (id % 80)) } }),
  type,
  name: `n${id}`,
  ...extra
})
const rollbackBase = [rec(0, null, 'DOCUMENT'), rec(1, 0, 'CANVAS', { name: 'Page 1' }), rec(2, 0, 'CANVAS', { name: 'Page 2' }), rec(10, 1, 'FRAME'), rec(11, 10, 'RECTANGLE')]
const rollbackData = (extra: Record<string, unknown>[]) => b64(canvas([...rollbackBase, ...extra]))
const failing = rollbackData([rec(20, 2, 'FRAME'), rec(21, 20, 'RECTANGLE'), rec(22, 20, 'DOCUMENT')])
add(
  'a page load that fails rolls back',
  { op: 'figOpenDocument', data: failing, populate: 'first-page', name: 'a' },
  { ...WRITE, opened: 'a' },
  { op: 'figPopulatePage', name: 'a', sourceId: '0:2' },
  { ...WRITE, opened: 'a' },
  { op: 'figPopulatePage', name: 'a', sourceId: '0:1' },
  { ...WRITE, opened: 'a' }
)
const failingTwice = rollbackData([rec(20, 2, 'FRAME'), rec(22, 20, 'DOCUMENT')])
add(
  'a failing load twice, then a good page',
  { op: 'figOpenDocument', data: failingTwice, populate: 'none', name: 'a' },
  { op: 'figPopulatePage', name: 'a', sourceId: '0:2' },
  { op: 'figPopulatePage', name: 'a', sourceId: '0:2' },
  { ...WRITE, opened: 'a' },
  { op: 'figPopulatePage', name: 'a', sourceId: '0:1' },
  { ...WRITE, opened: 'a', documentName: 'After' }
)
const symbolUse = rollbackData([
  rec(12, 1, 'SYMBOL', { size: { x: 20, y: 20 } }),
  rec(13, 12, 'ROUNDED_RECTANGLE', { size: { x: 10, y: 10 } }),
  rec(20, 2, 'INSTANCE', { symbolData: { symbolID: G(0, 12) }, size: { x: 20, y: 20 } }),
  rec(21, 2, 'FRAME'),
  rec(22, 21, 'DOCUMENT')
])
add(
  'a failing load of instances of a component on another page',
  { op: 'figOpenDocument', data: symbolUse, populate: 'first-page', name: 'a' },
  { ...WRITE, opened: 'a' },
  { op: 'figPopulatePage', name: 'a', sourceId: '0:2' },
  { ...WRITE, opened: 'a' }
)
// Stored replaced layers (`applyStoredReplacedLayers`): an instance's record carries them as plugin data.
const stored = (records: Record<string, unknown>[]) => Buffer.from(getCompiledSchema().encodeMessage({ type: 'NODE_CHANGES', nodeChanges: records })).toString('base64')
const replacedEntry = (path: string[], records: string) => ({ pluginID: 'pairdraw', key: 'replacedLayers', value: JSON.stringify([{ path, records }]) })
const ellipse = rec(90, null, 'ELLIPSE', { size: { x: 5, y: 5 }, name: 'Replacement' })
const withChild = [rec(90, null, 'FRAME', { size: { x: 8, y: 8 }, name: 'Frame' }), rec(91, 90, 'ELLIPSE', { size: { x: 3, y: 3 }, name: 'Dot' })]
const symbol = [rec(12, 1, 'SYMBOL', { size: { x: 40, y: 40 } }), rec(13, 12, 'ROUNDED_RECTANGLE', { size: { x: 10, y: 10 } }), rec(14, 12, 'ROUNDED_RECTANGLE', { size: { x: 10, y: 10 } })]
const replacedDoc = (entry: Record<string, unknown>[], extra: Record<string, unknown>[] = []) =>
  b64(canvas([...rollbackBase.slice(0, 3), ...symbol, rec(20, 1, 'INSTANCE', { symbolData: { symbolID: G(0, 12) }, size: { x: 40, y: 40 }, pluginData: entry }), ...extra]))
const stage = (label: string, data: string) => add(label, { op: 'figOpenDocument', data, populate: 'all', name: 'a' }, { ...WRITE, opened: 'a' })
stage('a stored replaced layer', replacedDoc([replacedEntry(['0:13'], stored([ellipse]))]))
stage('a stored replaced layer with children', replacedDoc([replacedEntry(['0:14'], stored(withChild))]))
stage('two stored replaced layers', replacedDoc([replacedEntry(['0:13'], stored([ellipse])), { ...replacedEntry(['0:14'], stored(withChild)), key: 'replacedLayers' }]))
stage('a stored path no layer has', replacedDoc([replacedEntry(['0:99'], stored([ellipse]))]))
stage('stored records that are not base64', replacedDoc([replacedEntry(['0:13'], '***')]))
stage('stored records that are not a message', replacedDoc([replacedEntry(['0:13'], 'AAAA')]))
stage('stored records with no layers', replacedDoc([replacedEntry(['0:13'], stored([rec(0, null, 'DOCUMENT')]))]))
stage('stored plugin data that is not a list', replacedDoc([{ pluginID: 'pairdraw', key: 'replacedLayers', value: '{"a":1}' }]))
add('opened document that was never opened', { ...WRITE, opened: 'nobody' })
