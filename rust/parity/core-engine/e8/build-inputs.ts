/**
 * Writes `e8/inputs.jsonl` for the E8 driver (`../e8.ts`): one
 * `{"fn":"runEditorE8Script","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts: the driver's own argument errors, then one group per accessor family
 *    this slice ports (`figma-api/index.ts` API members, `accessors/basic.ts` reads and the x/y
 *    setters, `accessors/visual.ts` opacity/visible/locked, `proxy.ts` tree members,
 *    `plugin-data.ts`, `pending-layout.ts` flushes), each reaching its thrown errors;
 * 2. generated scripts (mulberry32, seed `SEED`): random API and proxy operations over a page of
 *    rectangles, frames, groups and auto layout stacks.
 *
 * Scripts make components and instances (section 8j and the generator), but no connectors or
 * edited text layers: their routing and auto resize are not ported in Rust yet. Auto layout stacks
 * hug plain rectangles, clear of the Yoga/taffy list in `rust/research/layout-diffs-e2.md`. The
 * output is a pure function of this file.
 *
 * Usage: node --import=<tsx loader> rust/parity/core-engine/e8/build-inputs.ts
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { prng } from '../../scene-graph/core/generate.ts'

const SEED = 20261218
const GENERATED = 320
const GENERATED_LENGTH = 22

type Op = Record<string, unknown>

const ROOT = '0:1'
const P = '0:2'
const START: Op[] = [{ op: 'editorCreate' }, { op: 'figmaCreate' }]
const END: Op[] = [{ op: 'figmaEvents' }, { op: 'editorEvents' }]

const node = (type: string, parent: string, overrides: Op = {}): Op => ({
  op: 'createNode',
  type,
  parent,
  overrides
})
const get = (prop: string, id?: string): Op => (id === undefined ? { op: 'figmaGet', prop } : { op: 'figmaGet', node: id, prop })
const set = (prop: string, value: unknown, id?: string): Op =>
  id === undefined ? { op: 'figmaSet', prop, value } : { op: 'figmaSet', node: id, prop, value }
const call = (method: string, args: unknown[] = [], id?: string): Op =>
  id === undefined ? { op: 'figmaCall', method, args } : { op: 'figmaCall', node: id, method, args }
const ref = (id: string) => ({ $node: id })

const scripts: Op[][] = []
const add = (...ops: Op[]) => scripts.push([...START, ...ops, ...END])

// 1. The driver's own errors and API creation options.
scripts.push([{ op: 'figmaCreate' }, get('root'), set('theme', 1), call('createFrame'), { op: 'figmaEvents' }])
scripts.push([{ op: 'editorCreate' }, get('root'), call('createRectangle'), { op: 'figmaEvents' }, { op: 'figmaCreate' }, { op: 'figmaCreate' }])
scripts.push([{ op: 'editorCreate' }, { op: 'figmaCreate', pageId: 5 }, { op: 'figmaCreate', selection: 'x' }, { op: 'figmaCreate', selection: [1] }, { op: 'figmaCreate', viewport: 3 }, { op: 'figmaCreate', viewport: { center: { x: 1 }, zoom: 2 } }, { op: 'figmaCreate', viewport: { center: 4, zoom: 2 } }, { op: 'figmaCreate', viewport: { center: { x: 1, y: 2 } } }, get('currentPageId')])
scripts.push([{ op: 'editorCreate' }, node('RECTANGLE', P), node('CANVAS', ROOT, { name: 'Two' }), node('ELLIPSE', '0:4'), { op: 'figmaCreate', pageId: '0:4', selection: ['0:5', '0:3', '9:9', '0:5'], viewport: { center: { x: 10, y: -20 }, zoom: 2.5 } }, get('currentPageId'), get('viewport'), get('currentPage'), get('selection', '0:4'), get('selection', '0:2'), call('createRectangle'), get('parent', '0:6'), END[0]])
scripts.push([{ op: 'editorCreate' }, { op: 'figmaCreate', pageId: '7:7' }, get('currentPageId'), get('currentPage'), call('createFrame'), END[0]])
add(
  get('nope'),
  set('nope', 1),
  call('nope'),
  call('toString', [], 5 as unknown as string),
  get('nope', '0:2'),
  call('nope', [], '0:2'),
  call('createFrame', 'x' as unknown as unknown[]),
  { op: 'figmaCall', method: 'createFrame', args: { a: 1 } },
  { op: 'figmaGet' },
  { op: 'figmaSet', value: 1 },
  { op: 'figmaCall' },
  call('getNodeById', []),
  call('getNodeById', [5]),
  call('appendChild', ['0:2'], '0:2'),
  call('insertChild', ['1', ref('0:2')], '0:2'),
  call('insertChild', [0, 1], '0:2'),
  call('getPluginData', [1], '0:2'),
  call('setPluginData', ['a', 1], '0:2'),
  call('getSharedPluginData', ['a'], '0:2'),
  call('setSharedPluginData', ['a', 'b'], '0:2'),
  call('getSharedPluginDataKeys', [null], '0:2'),
  set('name', 1, '0:2'),
  set('visible', 'yes', '0:2'),
  set('locked', 0, '0:2'),
  set('expanded', null, '0:2'),
  set('currentPage', '0:2'),
  { op: 'figmaSet', node: '0:2', prop: 'name' }
)

// 1b. Values the JSON transport cannot make host objects: markers and plain objects.
add(
  node('FRAME', P, { name: 'Host' }),
  call('findAll', [{ $function: true }], '0:3'),
  call('findChildren', [5], '0:3'),
  call('findAllWithCriteria', [{ types: { $bigint: '1' } }], '0:3'),
  call('group', [[{ $bigint: '1' }]], '0:3'),
  call('flatten', [[{ $bigint: '1' }]], '0:3'),
  call('ungroup', [{ $bigint: '1' }], '0:3'),
  call('combineAsVariants', [[{ $bigint: '1' }], '0:2'], '0:3'),
  set('paints', [{ $bigint: '1' }], '0:3'),
  set('effects', [{ $bigint: '1' }], '0:3'),
  set('annotations', [{ $bigint: '1' }], '0:3'),
  set('relativeTransform', [[{ $bigint: '1' }, 0, 0], [0, 1, 0]], '0:3'),
  set('fontName', { family: { $bigint: '1' }, style: 'Regular' }, '0:3'),
  set('selection', [{ $bigint: '1' }]),
  get('characters', '0:3'),
  set('opacity', { $bigint: '1' }, '0:3')
)

// 1c. Plain-data arguments on paths the port had refused.
const base = () => [node('FRAME', P, { name: 'Data' }), node('TEXT', P, { name: 'Words', width: 20, height: 20 }), node('VECTOR', P, { name: 'Vec' })]
add(...base(), call('resize', [{ $num: 'Infinity' }, 10], '0:3'))
add(...base(), call('resize', [10, 10], '0:5'))
add(...base(), call('group', [[1], ref('0:2')]))
add(...base(), call('group', [[ref('0:3')], 5]))
add(...base(), call('group', [[ref('0:3')], ref('0:2')]))
add(...base(), call('flatten', [[1]]))
add(...base(), call('ungroup', [5]))
add(...base(), call('combineAsVariants', [[1], ref('0:2')]))
add(...base(), call('combineAsVariants', [5, ref('0:2')]))
add(...base(), set('selection', [5]))
add(...base(), set('selection', 5))
add(...base(), set('fontName', { family: 'A', style: 'Regular' }, '0:4'))
add(...base(), set('paragraphSpacing', 'x', '0:4'))
add(...base(), call('createPage', [{ theme: 'x' }]))

// 1d. Review round: host values the JSON transport carries (`$set`, `$map`, `$date`, `$bigint`)
// reaching branches that had refused them or read the wrong member.
const solid = { r: 0, g: 0, b: 0, a: 1 }
const transform = { m00: 1, m01: 0, m02: 1, m10: 0, m11: 1, m12: 2 }
add(
  node('FRAME', P, { name: 'Criteria' }),
  node('RECTANGLE', P, { name: 'Rect' }),
  call('findAllWithCriteria', [{ $set: ['RECTANGLE'] }], '0:3'),
  call('findAllWithCriteria', [{ types: { $set: ['RECTANGLE'] } }], '0:3'),
  call('findAllWithCriteria', [{ types: 42 }], '0:3'),
  call('findAllWithCriteria', [{ types: true }], '0:3'),
  call('findAllWithCriteria', [{ types: {} }], '0:3'),
  call('findAllWithCriteria', [{ $bigint: '1' }], '0:3'),
  call('findAllWithCriteria', [{ types: 'FRAME' }], '0:3')
)
add(
  node('FRAME', P, {
    name: 'Stored paints',
    fills: [
      { type: 'PATTERN', color: solid, opacity: 1, visible: true, sourceNodeId: '0:3', patternTileType: 'HEXAGONS', scale: 2, patternSpacing: { x: 3, y: 4 }, horizontalAlignment: 'CENTER' },
      { type: 'NOISE', color: solid, opacity: 1, visible: true, noiseType: 'MONOTONE', density: 0.5, noiseSize: { x: 2, y: 3 } },
      { type: 'MESH', color: solid, opacity: 1, visible: true, meshColumns: 1, meshRows: 1, meshPoints: [], gradientTransform: transform },
      { type: 'CUSTOM', color: solid, opacity: 1, visible: true, customEffectId: 'halftone', imageTransform: transform }
    ]
  }),
  get('fills', '0:3')
)
add(
  node('FRAME', P, { name: 'Paint sets' }),
  set('fills', { $set: [] }, '0:3'),
  set('fills', { $bigint: '1' }, '0:3'),
  set('fills', [{ type: 'GRADIENT_LINEAR', gradientStops: [{ position: 0, color: solid }, { position: 1, color: { r: 1, g: 1, b: 1, a: 1 } }], gradientTransform: { $set: [] } }], '0:3')
)
add(
  node('RECTANGLE', P, { name: 'Transform' }),
  set('relativeTransform', { $set: [] }, '0:3'),
  set('relativeTransform', { $bigint: '1' }, '0:3'),
  set('relativeTransform', [[1, 0, 0], { $set: [] }], '0:3'),
  set('relativeTransform', [['bad'], [0, 1, 0]], '0:3'),
  set('relativeTransform', [[1, 0], [0, 1, 0]], '0:3'),
  set('relativeTransform', [[1, 0, 0], {}], '0:3'),
  get('relativeTransform', '0:3')
)
add(
  node('RECTANGLE', P, { name: 'Boolean' }),
  call('flatten', [42]),
  call('flatten', ['']),
  call('flatten', [[], 42]),
  call('flatten', [null]),
  call('flatten', [{ $set: [] }]),
  call('union', [[], { $undefined: true }]),
  call('union', [null, ref('0:2')]),
  call('union', [42, ref('0:2')]),
  call('union', [[], ref('0:2')])
)
add(
  node('TEXT', P, { name: 'Spacing' }),
  set('paragraphSpacing', '', '0:3'),
  get('paragraphSpacing', '0:3'),
  set('paragraphSpacing', [], '0:3'),
  set('paragraphSpacing', [5], '0:3'),
  set('paragraphSpacing', [1, 2], '0:3'),
  set('paragraphSpacing', { $date: '1970-01-01T00:00:00.000Z' }, '0:3'),
  set('paragraphIndent', '', '0:3')
)
add(
  node('FRAME', P, { name: 'Hosts' }),
  node('RECTANGLE', P, { name: 'Rect' }),
  node('TEXT', P, { name: 'Words' }),
  node('ELLIPSE', P, { name: 'Arc' }),
  set('selection', [{ $set: [] }], '0:2'),
  set('selection', { $set: [] }, '0:2'),
  call('group', [{ $set: [] }], '0:2'),
  call('ungroup', { $set: [] }),
  call('combineAsVariants', [[{ $set: [] }], ref('0:2')]),
  set('arcData', { $set: [] }, '0:6'),
  set('lineHeight', { $set: [] }, '0:5')
)
// 2. figma's own members.
add(
  get('root'),
  get('currentPage'),
  get('currentPageId'),
  get('mixed'),
  get('theme'),
  get('viewport'),
  set('root', 1),
  set('currentPageId', 'x'),
  set('mixed', 7),
  get('mixed'),
  set('theme', 'dark'),
  get('theme'),
  call('commitUndo'),
  call('triggerUndo'),
  call('showUI', ['<b>x</b>', { width: 3 }]),
  call('closePlugin'),
  call('getNodeById', ['0:1']),
  call('getNodeById', ['0:2']),
  call('getNodeById', ['9:9']),
  call('getNodeById', ['']),
  get('selection', '0:2')
)
add(
  set('viewport', null),
  set('viewport', undefined),
  set('viewport', 5),
  set('viewport', 'text'),
  set('viewport', [1, 2]),
  set('viewport', { center: null, zoom: 2 }),
  set('viewport', { zoom: 2 }),
  set('viewport', { center: { x: 0, y: 0 }, zoom: 1 }),
  set('viewport', { center: { x: 1, y: 2 }, zoom: 3 }),
  set('viewport', { center: { x: 1, y: 2 }, zoom: 3 }),
  set('viewport', { center: { x: 'a', y: null }, zoom: { $num: 'NaN' } }),
  set('viewport', { center: { x: 'a', y: null }, zoom: { $num: 'NaN' } }),
  set('viewport', { center: { x: [1], y: { a: 1 } }, zoom: true }),
  set('viewport', { center: { x: [1], y: { a: 1 } }, zoom: true }),
  set('viewport', { center: { x: ref('0:2') }, zoom: { $undefined: true } }),
  get('viewport')
)
add(
  node('CANVAS', ROOT, { name: 'Second' }),
  set('currentPage', ref('0:2')),
  set('currentPage', ref('0:3')),
  get('currentPageId'),
  call('createRectangle'),
  get('parent', '0:4'),
  set('currentPage', ref('0:3')),
  set('currentPage', ref('0:4')),
  get('currentPageId'),
  call('createEllipse'),
  get('currentPage'),
  get('selection', '0:4'),
  set('currentPage', ref('9:9')),
  call('createFrame')
)
// Page selection: only the current page's proxy has it.
add(
  call('createRectangle'),
  call('createEllipse'),
  get('selection', '0:2'),
  set('selection', [ref('0:3')], '0:2'),
  get('currentPage'),
  get('selection', '0:2'),
  set('selection', [ref('0:3')], '0:2'),
  set('selection', [ref('0:3')], '0:2'),
  set('selection', [ref('0:4'), ref('0:3')], '0:2'),
  set('selection', [], '0:2'),
  set('selection', [ref('9:9')], '0:2'),
  get('selection', '0:2')
)

// 3. Creating layers.
for (const method of [
  'createFrame',
  'createSlice',
  'createRectangle',
  'createEllipse',
  'createLine',
  'createPolygon',
  'createStar',
  'createVector',
  'createSection'
])
  add(
    call(method),
    get('type', '0:3'),
    get('name', '0:3'),
    get('width', '0:3'),
    get('height', '0:3'),
    get('x', '0:3'),
    get('parent', '0:3'),
    get('children', '0:3'),
    call('toString', [], '0:3'),
    call(method),
    get('name', '0:4')
  )
add(set('theme', 'dark'), call('createRectangle'), set('theme', 'light'), call('createSection'), get('name', '0:4'))

// 4. Reads of the basic and visual families.
add(
  node('FRAME', P, { x: 10, y: 20, width: 200, height: 100, name: 'Card' }),
  node('RECTANGLE', '0:3', { x: 5, y: 6, width: 30, height: 40, rotation: 30, opacity: 0.5, visible: false, locked: true, expanded: false }),
  node('GROUP', P, { name: 'G' }),
  ...['id', 'type', 'name', 'removed', 'x', 'y', 'width', 'height', 'parent', 'children', 'opacity', 'visible', 'locked', 'expanded', 'isMask', 'maskType'].flatMap((prop) => [get(prop, '0:3'), get(prop, '0:4'), get(prop, '0:1'), get(prop, '9:9')]),
  get('children', '0:2'),
  get('parent', '0:2'),
  call('toString', [], '0:4'),
  call('toString', [], '9:9'),
  get('removed', '0:5'),
  get('children', '0:5')
)
add(
  node('STICKY', P, { name: 'Note' }),
  node('SHAPE_WITH_TEXT', P),
  get('children', '0:3'),
  get('children', '0:4'),
  get('type', '0:3'),
  node('RECTANGLE', P, { componentPropertyReferences: [{ field: 'SLOT_CONTENT', propertyId: 'p' }] }),
  get('type', '0:5')
)

// 5. Setters.
add(
  call('createRectangle'),
  set('name', 'Box', '0:3'),
  get('name', '0:3'),
  set('name', '', '0:3'),
  set('name', 'a\ud800b', '0:3'),
  call('toString', [], '0:3'),
  set('visible', false, '0:3'),
  set('visible', true, '0:3'),
  set('locked', true, '0:3'),
  set('expanded', false, '0:3'),
  get('expanded', '0:3'),
  set('opacity', 0.25, '0:3'),
  set('opacity', 'a', '0:3'),
  set('opacity', { $num: 'NaN' }, '0:3'),
  set('opacity', { $num: 'Infinity' }, '0:3'),
  set('opacity', null, '0:3'),
  set('opacity', [1, null, [2, 3]], '0:3'),
  set('opacity', { a: 1 }, '0:3'),
  set('opacity', true, '0:3'),
  set('opacity', ref('0:3'), '0:3'),
  set('opacity', 3, '0:3'),
  get('opacity', '0:3'),
  ...['id', 'type', 'removed', 'width', 'height', 'parent', 'children'].map((prop) => set(prop, 1, '0:3'))
)
add(
  node('TEXT', P, { text: 'Hello', width: 50, height: 14 }),
  get('name', '0:3'),
  set('name', 'Greeting', '0:3'),
  get('name', '0:3'),
  set('visible', false, '0:3'),
  set('opacity', 0.5, '0:3'),
  set('locked', true, '0:3')
)
add(
  node('FRAME', P, { x: 100, y: 50, width: 200, height: 100 }),
  node('RECTANGLE', '0:3', { x: 10, y: 10, width: 20, height: 20, rotation: 45 }),
  node('ELLIPSE', P, { x: 1, y: 2, width: 3, height: 4, flipX: true }),
  set('x', 25, '0:4'),
  set('y', -5.5, '0:4'),
  get('x', '0:4'),
  get('y', '0:4'),
  set('x', 'a', '0:4'),
  set('x', [1, 2], '0:4'),
  set('y', { a: 1 }, '0:4'),
  set('y', { $num: '-Infinity' }, '0:4'),
  set('x', ref('0:5'), '0:4'),
  set('x', ref('9:9'), '0:4'),
  set('x', 7, '0:5'),
  get('x', '0:5'),
  set('x', 3, '9:9'),
  set('x', { $num: '-0' }, '0:3'),
  get('x', '0:3')
)
add(
  node('RECTANGLE', P, { x: 0, y: 0, width: 10, height: 10 }),
  node('RECTANGLE', P, { x: 30, y: 40, width: 10, height: 10 }),
  node('GROUP', P),
  { op: 'reparentNode', id: '0:3', parent: '0:5' },
  { op: 'reparentNode', id: '0:4', parent: '0:5' },
  set('x', 100, '0:4'),
  get('width', '0:5'),
  set('visible', false, '0:3'),
  get('x', '0:5'),
  set('y', 80, '0:3')
)
add(
  node('FRAME', P, { librarySource: { identity: { libraryId: 'lib', assetKey: 'k', revisionId: 'r1' }, sourceNodeId: null, readOnly: true } }),
  node('RECTANGLE', '0:3'),
  set('name', 'x', '0:4'),
  set('x', 1, '0:4'),
  set('expanded', false, '0:4'),
  call('setPluginData', ['a', 'b'], '0:4'),
  call('remove', [], '0:4'),
  call('appendChild', [ref('0:4')], '0:2'),
  call('appendChild', [ref('0:2')], '0:4'),
  get('name', '0:4')
)

// 6. Plugin data.
add(
  call('createRectangle'),
  call('getPluginData', ['k'], '0:3'),
  call('setPluginData', ['k', 'v'], '0:3'),
  call('setPluginData', ['k2', 'v2'], '0:3'),
  call('getPluginData', ['k'], '0:3'),
  call('getPluginDataKeys', [], '0:3'),
  call('setPluginData', ['k', 'w'], '0:3'),
  call('setPluginData', ['k2', ''], '0:3'),
  call('getPluginDataKeys', [], '0:3'),
  call('setSharedPluginData', ['ns', 'a', '1'], '0:3'),
  call('setSharedPluginData', ['pairdraw', 'b', '2'], '0:3'),
  call('setSharedPluginData', ['ns', 'c', '3'], '0:3'),
  call('getSharedPluginData', ['ns', 'a'], '0:3'),
  call('getSharedPluginData', ['pairdraw', 'b'], '0:3'),
  call('getSharedPluginData', ['ns', 'zz'], '0:3'),
  call('getSharedPluginDataKeys', ['ns'], '0:3'),
  call('getSharedPluginDataKeys', ['pairdraw'], '0:3'),
  call('getPluginDataKeys', [], '0:3'),
  call('setSharedPluginData', ['ns', 'a', ''], '0:3'),
  call('getSharedPluginDataKeys', ['ns'], '0:3'),
  call('getPluginData', ['k'], '9:9'),
  call('setPluginData', ['k', 'v'], '9:9')
)
add(
  node('RECTANGLE', P, {
    pluginData: [
      { pluginId: 'ns', key: 'plain', value: 'p' },
      { pluginId: 'ns', key: 'ns/enc', value: 'e' },
      { pluginId: 'pairdraw', key: 'own', value: 'o' },
      { pluginId: 'pairdraw', key: 'pairdraw/shared', value: 's' },
      { pluginId: 'other', key: 'ns/x', value: 'q' }
    ]
  }),
  call('getPluginDataKeys', [], '0:3'),
  call('getSharedPluginDataKeys', ['ns'], '0:3'),
  call('getSharedPluginDataKeys', ['pairdraw'], '0:3'),
  call('getSharedPluginDataKeys', ['other'], '0:3'),
  call('getSharedPluginData', ['ns', 'plain'], '0:3'),
  call('getSharedPluginData', ['ns', 'enc'], '0:3'),
  call('getSharedPluginData', ['pairdraw', 'own'], '0:3'),
  call('getSharedPluginData', ['pairdraw', 'shared'], '0:3'),
  call('getPluginData', ['pairdraw/shared'], '0:3'),
  call('setSharedPluginData', ['ns', 'plain', ''], '0:3'),
  call('setPluginData', ['own', ''], '0:3'),
  call('getPluginDataKeys', [], '0:3')
)

// 7. Tree members.
add(
  node('FRAME', P, { x: 100, y: 100, width: 300, height: 200 }),
  node('RECTANGLE', P, { x: 150, y: 120, width: 20, height: 20, rotation: 20 }),
  node('FRAME', '0:3', { x: 50, y: 50, width: 100, height: 100, rotation: 90 }),
  call('appendChild', [ref('0:4')], '0:3'),
  get('x', '0:4'),
  get('y', '0:4'),
  get('children', '0:3'),
  call('appendChild', [ref('0:4')], '0:5'),
  get('x', '0:4'),
  call('insertChild', [0, ref('0:4')], '0:3'),
  get('children', '0:3'),
  call('insertChild', [5, ref('0:4')], '0:3'),
  call('insertChild', [-1, ref('0:5')], '0:3'),
  call('insertChild', [{ $num: 'NaN' }, ref('0:4')], '0:3'),
  get('children', '0:3'),
  call('appendChild', [ref('0:3')], '0:5'),
  call('appendChild', [ref('9:9')], '0:3'),
  call('appendChild', [ref('0:4')], '9:9'),
  call('appendChild', [ref('0:2')], '0:3'),
  call('remove', [], '0:5'),
  get('removed', '0:5'),
  call('remove', [], '0:5'),
  get('children', '0:3'),
  call('remove', [], '9:9')
)
add(
  node('RECTANGLE', P, { x: 0, y: 0, width: 10, height: 10 }),
  node('RECTANGLE', P, { x: 50, y: 50, width: 10, height: 10 }),
  node('GROUP', P),
  { op: 'reparentNode', id: '0:3', parent: '0:5' },
  node('RECTANGLE', P, { x: 90, y: 5, width: 5, height: 5 }),
  call('appendChild', [ref('0:4')], '0:5'),
  get('width', '0:5'),
  get('height', '0:5'),
  call('insertChild', [0, ref('0:6')], '0:5'),
  get('x', '0:5'),
  call('remove', [], '0:6'),
  get('width', '0:5'),
  call('appendChild', [ref('0:3')], '0:2'),
  call('appendChild', [ref('0:4')], '0:2'),
  get('removed', '0:5')
)

// 8. Auto layout: reads lay out the edits recorded before them.
add(
  node('FRAME', P, { x: 0, y: 0, width: 50, height: 50, layoutMode: 'HORIZONTAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 10, paddingLeft: 5, paddingRight: 5, paddingTop: 5, paddingBottom: 5 }),
  call('createRectangle'),
  call('createEllipse'),
  get('width', '0:3'),
  call('appendChild', [ref('0:4')], '0:3'),
  call('appendChild', [ref('0:5')], '0:3'),
  get('width', '0:3'),
  get('x', '0:5'),
  get('height', '0:3'),
  set('visible', false, '0:4'),
  get('x', '0:5'),
  get('width', '0:3'),
  call('remove', [], '0:5'),
  get('width', '0:3'),
  call('getNodeById', ['0:3'])
)
add(
  node('FRAME', P, { x: 0, y: 0, width: 50, height: 50, layoutMode: 'VERTICAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 4 }),
  node('RECTANGLE', '0:3', { width: 20, height: 10 }),
  node('RECTANGLE', '0:3', { width: 30, height: 15 }),
  get('y', '0:5'),
  { op: 'updateNode', id: '0:4', changes: { height: 40 } },
  get('y', '0:5'),
  get('height', '0:3'),
  set('x', 12, '0:4'),
  get('x', '0:4'),
  call('insertChild', [0, ref('0:5')], '0:3'),
  get('y', '0:4'),
  node('RECTANGLE', P, { width: 8, height: 8, horizontalConstraint: 'MAX' }),
  call('appendChild', [ref('0:6')], '0:3'),
  set('y', 3, '0:6'),
  get('height', '0:3')
)
add(
  node('FRAME', P, { x: 0, y: 0, width: 100, height: 100 }),
  node('RECTANGLE', '0:3', { x: 10, y: 10, width: 20, height: 20, horizontalConstraint: 'MAX', verticalConstraint: 'STRETCH' }),
  { op: 'updateNode', id: '0:3', changes: { width: 200 } },
  set('x', 5, '0:4'),
  get('x', '0:4'),
  get('width', '0:4')
)

// 8b. Visual, shape and transform members.
const figSource = (rawTransform: Op, editedFields: string[]): Op => ({
  format: null,
  id: null,
  orderKey: null,
  editedFields,
  fig: { rawSize: null, rawTransform, rawNodeFields: {}, layout: null, symbolOverrides: [], componentPropAssignments: [], derivedSymbolData: [], derivedSymbolDataLayoutVersion: null, uniformScaleFactor: null },
  drawio: null
})
const VISUAL_READS = ['blendMode', 'clipsContent', 'cornerRadius', 'topLeftRadius', 'topRightRadius', 'bottomLeftRadius', 'bottomRightRadius', 'cornerSmoothing', 'rotation', 'relativeTransform', 'absoluteTransform', 'absoluteBoundingBox', 'annotations', 'fillStyleId', 'overflowDirection', 'scrollBehavior', 'booleanOperation', 'pointCount', 'innerRadius', 'arcData']
add(
  node('FRAME', P, { x: 10, y: 20, width: 200, height: 100, rotation: 30, cornerRadius: 6, annotations: [{ label: 'A', labelMarkdown: '', properties: ['width'], categoryId: null }, { label: '', labelMarkdown: '**b**', properties: [], categoryId: 'c' }] }),
  node('RECTANGLE', '0:3', { x: 5, y: 6, width: 30, height: 40, rotation: -45, flipX: true, fillStyleId: 'S:1', independentCorners: true, topLeftRadius: 1, topRightRadius: 1, bottomLeftRadius: 1, bottomRightRadius: 2 }),
  node('STAR', P, { pointCount: 7, starInnerRadius: 0.25 }),
  node('ELLIPSE', P, { arcData: { startingAngle: 1, endingAngle: 2, innerRadius: 0.5 } }),
  node('ELLIPSE', P),
  node('POLYGON', P, { source: figSource({ m00: 0, m01: -1, m02: 7, m10: 1, m11: 0, m12: 8 }, []) }),
  node('POLYGON', P, { source: figSource({ m00: 0.6, m01: -0.8, m02: 7, m10: 0.8, m11: 0.6, m12: 8 }, ['x']) }),
  node('GROUP', P),
  { op: 'reparentNode', id: '0:5', parent: '0:10' },
  ...VISUAL_READS.flatMap((prop) => ['0:3', '0:4', '0:5', '0:6', '0:7', '0:8', '0:9', '0:10'].map((id) => get(prop, id))),
  get('rotation', '9:9')
)
add(
  call('createRectangle'),
  call('createFrame'),
  set('blendMode', 'MULTIPLY', '0:3'),
  set('blendMode', 'FOO', '0:3'),
  set('blendMode', 3, '0:3'),
  set('clipsContent', true, '0:3'),
  set('clipsContent', 1, '0:3'),
  set('cornerRadius', 8, '0:3'),
  set('cornerRadius', 'x', '0:3'),
  set('topLeftRadius', 4, '0:3'),
  get('cornerRadius', '0:3'),
  set('topLeftRadius', { $num: 'NaN' }, '0:3'),
  set('topRightRadius', 4, '0:3'),
  set('bottomLeftRadius', 4, '0:3'),
  set('bottomRightRadius', 4, '0:3'),
  get('cornerRadius', '0:3'),
  set('cornerSmoothing', 0.6, '0:3'),
  set('cornerSmoothing', null, '0:3'),
  set('overflowDirection', 'VERTICAL', '0:4'),
  set('overflowDirection', 'DIAGONAL', '0:4'),
  set('overflowDirection', 'VERTICAL', '0:3'),
  set('scrollBehavior', 'FIXED', '0:3'),
  set('scrollBehavior', ref('0:3'), '0:3'),
  set('fillStyleId', 'S:2', '0:3'),
  get('fillStyleId', '0:3'),
  set('fillStyleId', '', '0:3'),
  get('fillStyleId', '0:3'),
  set('isMask', true, '0:3'),
  set('isMask', 'yes', '0:3'),
  set('maskType', 'LUMINANCE', '0:3'),
  set('maskType', 'X', '0:3'),
  set('booleanOperation', 'UNION', '0:3'),
  set('booleanOperation', 'X', '0:3'),
  get('booleanOperation', '0:3'),
  ...['blendMode', 'clipsContent', 'cornerRadius', 'cornerSmoothing', 'overflowDirection', 'scrollBehavior', 'isMask', 'maskType'].map((prop) => get(prop, '0:3')),
  set('cornerRadius', 1, '9:9'),
  set('blendMode', 'SCREEN', '9:9')
)
add(
  node('FRAME', P, { x: 100, y: 50, width: 200, height: 100 }),
  node('RECTANGLE', '0:3', { x: 10, y: 10, width: 20, height: 20 }),
  set('rotation', 45, '0:4'),
  get('rotation', '0:4'),
  get('relativeTransform', '0:4'),
  get('absoluteTransform', '0:4'),
  get('absoluteBoundingBox', '0:4'),
  set('rotation', 'a', '0:4'),
  set('rotation', -90.5, '0:4'),
  get('x', '0:4'),
  set('relativeTransform', [[1, 0, 5], [0, 1, 6]], '0:4'),
  get('rotation', '0:4'),
  set('relativeTransform', [[0.5, -0.5, 1], [0.5, 0.5, 2]], '0:4'),
  get('relativeTransform', '0:4'),
  set('relativeTransform', 3, '0:4'),
  set('relativeTransform', [[1, 0, 5]], '0:4'),
  set('relativeTransform', [[1, 0, 'a'], [0, 1, 0]], '0:4'),
  set('relativeTransform', [[1, 0, 5], 'row'], '0:4'),
  set('relativeTransform', [[1, 0, 5, null], [0, 1, 6]], '0:4'),
  set('relativeTransform', { 0: [1, 0, 2], 1: { 0: 0, 1: 1, 2: 3 } }, '0:4'),
  get('relativeTransform', '0:4'),
  set('relativeTransform', null, '0:4'),
  set('rotation', 10, '9:9')
)
add(
  node('RECTANGLE', P, { x: 0, y: 0, width: 10, height: 10 }),
  node('RECTANGLE', P, { x: 30, y: 40, width: 10, height: 10 }),
  node('GROUP', P),
  { op: 'reparentNode', id: '0:3', parent: '0:5' },
  { op: 'reparentNode', id: '0:4', parent: '0:5' },
  set('rotation', 30, '0:4'),
  get('width', '0:5'),
  get('relativeTransform', '0:4'),
  set('isMask', true, '0:3'),
  get('absoluteBoundingBox', '0:5'),
  set('relativeTransform', [[2, 0, 1], [0, 2, 1]], '0:3'),
  get('height', '0:5')
)
add(
  call('createStar'),
  call('createEllipse'),
  call('createPolygon'),
  call('createRectangle'),
  set('pointCount', 5, '0:3'),
  get('pointCount', '0:3'),
  set('pointCount', 2.5, '0:3'),
  set('pointCount', 2, '0:3'),
  set('pointCount', 100, '0:3'),
  get('pointCount', '0:3'),
  set('pointCount', 'x', '0:3'),
  set('pointCount', { $num: 'NaN' }, '0:3'),
  set('pointCount', { $num: 'Infinity' }, '0:3'),
  set('pointCount', null, '0:3'),
  { op: 'figmaSet', node: '0:3', prop: 'pointCount' },
  set('innerRadius', 0.3, '0:3'),
  get('innerRadius', '0:3'),
  set('innerRadius', 2, '0:3'),
  set('innerRadius', -1, '0:3'),
  set('innerRadius', [1], '0:3'),
  set('pointCount', 8, '0:5'),
  get('pointCount', '0:5'),
  set('innerRadius', 'plain', '0:5'),
  get('innerRadius', '0:5'),
  set('pointCount', 7, '0:6'),
  get('pointCount', '0:6'),
  get('arcData', '0:6'),
  set('arcData', { startingAngle: 0, endingAngle: 3, innerRadius: 0.5, extra: 1 }, '0:4'),
  get('arcData', '0:4'),
  set('arcData', 5, '0:4'),
  set('arcData', [], '0:4'),
  set('arcData', null, '0:4'),
  set('arcData', { startingAngle: 'a', innerRadius: 2 }, '0:4'),
  set('arcData', { startingAngle: { $num: 'NaN' }, endingAngle: 1, innerRadius: -0.5 }, '0:4'),
  set('arcData', {}, '0:4'),
  set('arcData', { startingAngle: 1, endingAngle: 2, innerRadius: 0 }, '0:6'),
  get('arcData', '0:6'),
  set('pointCount', 4, '9:9')
)
add(
  node('RECTANGLE', P, {
    fills: [
      { type: 'SOLID', color: { r: 1, g: 0.5, b: 0, a: 0.8 }, opacity: 0.5, visible: true },
      { type: 'GRADIENT_LINEAR', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: false, blendMode: 'MULTIPLY', gradientStops: [{ position: 0, color: { r: 1, g: 0, b: 0, a: 1 } }, { position: 1, color: { r: 0, g: 0, b: 1, a: 0.5 } }] },
      { type: 'GRADIENT_RADIAL', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, gradientTransform: { m00: 0.5, m01: 0, m02: 0.25, m10: 0, m11: 0.5, m12: 0.25 } },
      { type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, blendMode: 'SCREEN' }
    ],
    strokes: [{ type: 'SOLID', color: { r: 0.1, g: 0.2, b: 0.3, a: 1 }, opacity: 1, visible: true, weight: 2, align: 'INSIDE' }],
    boundVariables: { 'fills/0/color': 'VariableID:1', 'fills/03/color': 'VariableID:2', 'fills/3/color': 'VariableID:3', 'strokes/0/color': 'VariableID:4', 'fills/x/color': 'VariableID:5', opacity: 'VariableID:6' }
  }),
  node('ELLIPSE', P, { fills: [{ type: 'GRADIENT_ANGULAR', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }, { type: 'GRADIENT_DIAMOND', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, gradientStops: [] }] }),
  call('createLine'),
  call('createFrame'),
  ...['0:3', '0:4', '0:5', '0:6', '0:2', '0:1', '9:9'].flatMap((id) => [get('fills', id), get('strokes', id)])
)
add(
  call('createRectangle'),
  call('createLine'),
  node('RECTANGLE', P, { strokes: [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, weight: 3, align: 'OUTSIDE', cap: 'ROUND' }], strokeWeight: 1, strokeAlign: 'CENTER', dashPattern: [2, 1] }),
  ...['strokeWeight', 'strokeAlign', 'dashPattern', 'strokeCap', 'strokeJoin', 'strokeMiterLimit', 'strokeTopWeight', 'strokeBottomWeight', 'strokeLeftWeight', 'strokeRightWeight'].flatMap((prop) => ['0:3', '0:4', '0:5', '9:9'].map((id) => get(prop, id))),
  set('strokeWeight', 4, '0:4'),
  get('strokeWeight', '0:4'),
  set('strokeWeight', 'x', '0:4'),
  set('strokeWeight', 2, '0:5'),
  get('strokeWeight', '0:5'),
  set('strokeAlign', 'OUTSIDE', '0:3'),
  get('strokeAlign', '0:3'),
  set('strokeAlign', 'MIDDLE', '0:3'),
  set('dashPattern', [4, 2.5], '0:4'),
  get('dashPattern', '0:4'),
  set('dashPattern', [], '0:4'),
  set('dashPattern', 3, '0:4'),
  set('dashPattern', null, '0:4'),
  set('dashPattern', [1, 'a'], '0:4'),
  set('dashPattern', [1, { $num: 'Infinity' }], '0:4'),
  { op: 'figmaSet', node: '0:4', prop: 'dashPattern' },
  set('strokeCap', 'ROUND', '0:5'),
  get('strokes', '0:5'),
  set('strokeCap', 'BUTT', '0:5'),
  set('strokeJoin', 'BEVEL', '0:5'),
  set('strokeJoin', 'BEVEL', '0:3'),
  get('strokes', '0:5'),
  set('strokeJoin', 1, '0:5'),
  set('strokeMiterLimit', 8, '0:3'),
  set('strokeMiterLimit', 'x', '0:3'),
  set('strokeTopWeight', 5, '0:3'),
  set('strokeLeftWeight', { $num: 'NaN' }, '0:3'),
  set('strokeRightWeight', 1, '9:9'),
  ...['strokeMiterLimit', 'strokeTopWeight', 'strokeBottomWeight', 'strokeCap', 'strokeJoin'].map((prop) => get(prop, '0:3')),
  set('strokeWeight', 1, '9:9'),
  set('strokeBottomWeight', 1, '0:2')
)

add(
  node('RECTANGLE', P, {
    effects: [
      { type: 'DROP_SHADOW', color: { r: 0, g: 0, b: 0, a: 0.25 }, offset: { x: 0, y: 4 }, radius: 8, spread: 1, visible: true },
      { type: 'DROP_SHADOW', color: { r: 1, g: 0, b: 0, a: 1 }, offset: { x: 2, y: 2 }, radius: 0, spread: 0, visible: false, blendMode: 'MULTIPLY', showShadowBehindNode: false },
      { type: 'INNER_SHADOW', color: { r: 0, g: 1, b: 0, a: 1 }, offset: { x: -1, y: 1 }, radius: 3, spread: 2, visible: true },
      { type: 'LAYER_BLUR', color: { r: 0, g: 0, b: 0, a: 1 }, offset: { x: 0, y: 0 }, radius: 5, spread: 0, visible: true },
      { type: 'FOREGROUND_BLUR', color: { r: 0, g: 0, b: 0, a: 1 }, offset: { x: 0, y: 0 }, radius: 6, spread: 0, visible: true },
      { type: 'BACKGROUND_BLUR', color: { r: 0, g: 0, b: 0, a: 1 }, offset: { x: 0, y: 0 }, radius: 7, spread: 0, visible: false },
      { type: 'SHADER', source: 'half4 main(float2 p) { return half4(1); }', visible: true },
      { type: 'NOISE', color: { r: 0, g: 0, b: 0, a: 0.5 }, visible: true, noise: { noiseType: 'MONOTONE', noiseSize: { x: 2, y: 3 }, density: 0.4 } },
      { type: 'NOISE', color: { r: 0, g: 0, b: 1, a: 1 }, visible: true, noise: { noiseType: 'DUOTONE', noiseSize: { x: 1, y: 1 }, density: 0.2 } },
      { type: 'NOISE', color: { r: 0, g: 0, b: 1, a: 1 }, visible: true, noise: { noiseType: 'DUOTONE', noiseSize: { x: 1, y: 1 }, density: 0.2, secondaryColor: { r: 1, g: 1, b: 0, a: 1 } } },
      { type: 'NOISE', color: { r: 0, g: 0, b: 1, a: 1 }, visible: true, noise: { noiseType: 'MULTITONE', noiseSize: { x: 4, y: 4 }, density: 1 } },
      { type: 'NOISE', color: { r: 0, g: 0, b: 1, a: 1 }, visible: true, noise: { noiseType: 'MULTITONE', noiseSize: { x: 4, y: 4 }, density: 1, opacity: 0.3 } },
      { type: 'TEXTURE', color: { r: 0, g: 0, b: 0, a: 1 }, radius: 2, visible: true, texture: { noiseSize: { x: 5, y: 6 }, clipToShape: true } }
    ]
  }),
  call('createFrame'),
  get('effects', '0:3'),
  get('effects', '0:4'),
  get('effects', '0:2'),
  get('effects', '9:9')
)

// 8c. Layout members.
const LAYOUT_READS = ['layoutMode', 'primaryAxisAlignItems', 'counterAxisAlignItems', 'itemSpacing', 'counterAxisSpacing', 'paddingTop', 'paddingRight', 'paddingBottom', 'paddingLeft', 'layoutWrap', 'primaryAxisSizingMode', 'counterAxisSizingMode', 'counterAxisAlignContent', 'itemReverseZIndex', 'strokesIncludedInLayout', 'layoutPositioning', 'layoutGrow', 'layoutAlign', 'layoutSizingHorizontal', 'layoutSizingVertical', 'constraints', 'minWidth', 'maxWidth', 'minHeight', 'maxHeight', 'targetAspectRatio', 'constrainProportions', 'layoutGrids']
add(
  node('FRAME', P, { width: 200, height: 100, layoutMode: 'HORIZONTAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'FIXED', itemSpacing: 8, paddingTop: 4, layoutAlignSelf: 'STRETCH', minWidth: 10, targetAspectRatio: { x: 2, y: 1 }, layoutGrids: [{ pattern: 'GRID', sectionSize: 8 }, { pattern: 'COLUMNS', alignment: 'CENTER', count: 4, gutterSize: 10, sectionSize: 50, visible: false, color: { r: 0, g: 0, b: 1, a: 0.2 } }, { axis: 'Y', type: 'MIN', numSections: 3, offset: 5 }, { pattern: 'ROWS', count: null }, { count: 2147483647 }, {}] }),
  node('RECTANGLE', '0:3', { width: 20, height: 20, layoutGrow: 1, layoutPositioning: 'ABSOLUTE' }),
  node('RECTANGLE', P, { horizontalConstraint: 'CENTER', verticalConstraint: 'SCALE' }),
  ...LAYOUT_READS.flatMap((prop) => ['0:3', '0:4', '0:5', '9:9'].map((id) => get(prop, id)))
)
add(
  call('createFrame'),
  call('createRectangle'),
  call('appendChild', [ref('0:4')], '0:3'),
  set('layoutMode', 'VERTICAL', '0:3'),
  get('height', '0:3'),
  set('layoutMode', 'SIDEWAYS', '0:3'),
  set('itemSpacing', 12, '0:3'),
  set('itemSpacing', 'x', '0:3'),
  set('counterAxisSpacing', 3, '0:3'),
  set('paddingTop', 10, '0:3'),
  set('paddingLeft', 'x', '0:3'),
  get('height', '0:3'),
  set('primaryAxisAlignItems', 'CENTER', '0:3'),
  set('counterAxisAlignItems', 'MAX', '0:3'),
  set('primaryAxisAlignItems', 'MIDDLE', '0:3'),
  set('layoutWrap', 'WRAP', '0:3'),
  set('counterAxisAlignContent', 'SPACE_BETWEEN', '0:3'),
  set('counterAxisAlignContent', 1, '0:3'),
  set('itemReverseZIndex', true, '0:3'),
  set('strokesIncludedInLayout', 'yes', '0:3'),
  set('primaryAxisSizingMode', 'FIXED', '0:3'),
  set('counterAxisSizingMode', 'AUTO', '0:3'),
  set('counterAxisSizingMode', 'HUG', '0:3'),
  set('primaryAxisSizingMode', ref('0:4'), '0:3'),
  set('layoutGrow', 1, '0:4'),
  set('layoutGrow', 2, '0:4'),
  set('layoutPositioning', 'ABSOLUTE', '0:4'),
  set('layoutPositioning', 'AUTO', '0:4'),
  set('layoutSizingHorizontal', 'FILL', '0:4'),
  set('layoutSizingVertical', 'HUG', '0:4'),
  set('layoutSizingVertical', 'GROW', '0:4'),
  set('layoutSizingHorizontal', 'HUG', '0:3'),
  set('layoutSizingVertical', 'FILL', '0:3'),
  set('minWidth', 5, '0:4'),
  set('maxWidth', null, '0:4'),
  set('maxHeight', 'x', '0:4'),
  set('constrainProportions', true, '0:4'),
  get('targetAspectRatio', '0:4'),
  set('constrainProportions', 0, '0:4'),
  set('layoutMode', 'GRID', '0:3'),
  ...LAYOUT_READS.flatMap((prop) => ['0:3', '0:4'].map((id) => get(prop, id))),
  get('width', '0:3'),
  set('itemSpacing', 1, '9:9'),
  set('constrainProportions', true, '9:9')
)

add(
  node('FRAME', P, { x: 10, y: 10, width: 100, height: 100 }),
  node('RECTANGLE', '0:3', { x: 10, y: 10, width: 20, height: 20, horizontalConstraint: 'MAX', verticalConstraint: 'STRETCH' }),
  node('RECTANGLE', '0:3', { x: 50, y: 50, width: 10, height: 10, horizontalConstraint: 'CENTER', verticalConstraint: 'SCALE' }),
  call('resize', [200, 150], '0:3'),
  get('x', '0:4'),
  get('height', '0:4'),
  get('x', '0:5'),
  get('width', '0:5'),
  call('resizeWithoutConstraints', [50, 50], '0:3'),
  get('x', '0:4'),
  call('resize', [0, 0], '0:4'),
  get('width', '0:4'),
  call('resizeWithoutConstraints', [0, 0], '0:5'),
  get('width', '0:5'),
  call('resize', [{ $num: 'NaN' }, 1], '0:4'),
  call('resize', [-1, 1], '0:4'),
  call('resize', [1, 'x'], '0:4'),
  call('resize', [1], '0:4'),
  call('resize', [null, [1]], '0:4'),
  call('resizeWithoutConstraints', [ref('0:4'), true], '0:4'),
  call('resize', [5, 5], '9:9'),
  call('resize', [5, 5], '0:2'),
  call('createVector'),
  call('resize', [0, 0], '0:6'),
  call('resizeWithoutConstraints', [0, 0], '0:6'),
  call('resize', [10, 0], '0:6'),
  get('width', '0:6'),
  call('resize', [30, 12], '0:6'),
  get('height', '0:6')
)
add(
  node('FRAME', P, { width: 100, height: 40, layoutMode: 'HORIZONTAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 5 }),
  node('RECTANGLE', '0:3', { width: 20, height: 20 }),
  node('LINE', P, { width: 30, height: 0 }),
  node('STAR', P, { width: 30, height: 30, pointCount: 5 }),
  node('ELLIPSE', P, { width: 30, height: 30, targetAspectRatio: { x: 1, y: 1 } }),
  node('TEXT', P, { text: 'Hi', width: 20, height: 14, textAutoResize: 'WIDTH_AND_HEIGHT' }),
  node('TEXT', P, { text: 'Hi', width: 20, height: 14, textAutoResize: 'HEIGHT' }),
  node('RECTANGLE', P, { x: 0, y: 0, width: 10, height: 10 }),
  node('GROUP', P),
  { op: 'reparentNode', id: '0:10', parent: '0:11' },
  call('resize', [80, 30], '0:3'),
  get('primaryAxisSizingMode', '0:3'),
  get('counterAxisSizingMode', '0:3'),
  call('resize', [60, 0], '0:5'),
  get('height', '0:5'),
  call('resizeWithoutConstraints', [60, 0], '0:5'),
  call('resize', [40, 20], '0:6'),
  call('resize', [40, 20], '0:7'),
  get('targetAspectRatio', '0:7'),
  call('resize', [40, 20], '0:8'),
  get('width', '0:8'),
  call('resize', [40, 30], '0:9'),
  call('resize', [30, 30], '0:9'),
  call('resize', [20, 40], '0:10'),
  get('width', '0:11'),
  call('resize', [20, 40], '0:4'),
  get('width', '0:3')
)

add(
  node('FRAME', P),
  node('RECTANGLE', P, { componentId: '0:3', variableModes: { 'VariableCollectionId:1': 'mode:2', 'VariableCollectionId:0': 'mode:1' } }),
  node('RECTANGLE', P, { componentId: '7:7' }),
  node('RECTANGLE', P, { componentId: '' }),
  ...['0:3', '0:4', '0:5', '0:6', '9:9'].flatMap((id) => [get('mainComponent', id), get('explicitVariableModes', id)])
)

add(
  call('createFrame'),
  call('createRectangle'),
  set('annotations', [{ label: 'Hi', properties: [{ type: 'width' }, { type: 'fills' }] }, { labelMarkdown: '**x**', categoryId: 'c1' }, {}, 5], '0:4'),
  get('annotations', '0:4'),
  set('annotations', [], '0:4'),
  get('annotations', '0:4'),
  set('annotations', null, '0:4'),
  { op: 'figmaSet', node: '0:4', prop: 'annotations' },
  set('annotations', 'x', '0:4'),
  set('annotations', { a: 1 }, '0:4'),
  set('annotations', [null], '0:4'),
  set('annotations', [{ label: 'a' }], '9:9'),
  set('constraints', { horizontal: 'CENTER', vertical: 'STRETCH' }, '0:4'),
  get('constraints', '0:4'),
  set('constraints', { horizontal: 'MAX' }, '0:4'),
  get('constraints', '0:4'),
  set('constraints', null, '0:4'),
  { op: 'figmaSet', node: '0:4', prop: 'constraints' },
  set('constraints', 3, '0:4'),
  set('layoutAlign', 'STRETCH', '0:4'),
  get('layoutAlign', '0:4'),
  set('layoutAlign', 'INHERIT', '0:4'),
  get('layoutAlign', '0:4'),
  set('layoutGrids', [{ pattern: 'COLUMNS', count: null, gutterSize: 4 }, { pattern: 'ROWS', count: { $num: 'Infinity' } }, { pattern: 'GRID', sectionSize: 12, count: 3 }], '0:3'),
  get('layoutGrids', '0:3'),
  set('layoutGrids', [], '0:3'),
  set('layoutGrids', 'x', '0:3'),
  set('layoutGrids', null, '0:3'),
  get('layoutGrids', '0:3')
)

add(
  node('RECTANGLE', P, { boundVariables: { width: 'VariableID:1', opacity: 'VariableID:2', cornerRadius: 'VariableID:3', topLeftRadius: 'VariableID:4', 'strokes/0/color': 'VariableID:5', 'fills/2/color': 'VariableID:6', 'fills/0/color': 'VariableID:7', borderTopWeight: 'VariableID:8', text: 'VariableID:9', unknownField: 'VariableID:10' } }),
  node('FRAME', P, { boundVariables: { itemSpacing: 'VariableID:1', 'fills/0/color': 'VariableID:2', 'fills/00/color': 'VariableID:3' } }),
  call('createEllipse'),
  ...['0:3', '0:4', '0:5', '9:9'].map((id) => get('boundVariables', id))
)

add(
  call('createComponent'),
  get('type', '0:3'),
  get('fills', '0:3'),
  get('primaryAxisSizingMode', '0:3'),
  call('createRectangle'),
  call('appendChild', [ref('0:4')], '0:3'),
  get('children', '0:3'),
  set('x', 30, '0:4'),
  get('width', '0:3'),
  set('name', 'Card', '0:3'),
  get('name', '0:3'),
  call('remove', [], '0:4'),
  get('children', '0:3')
)

add(
  set('theme', 'dark'),
  call('createSection'),
  get('fills', '0:3'),
  get('strokes', '0:3'),
  call('createFrame'),
  get('fills', '0:4'),
  set('theme', 'neon'),
  call('createRectangle'),
  get('fills', '0:5')
)

// A clone's proxy lays out the edits so far, the clone included.
add(
  call('createStar'),
  node('FRAME', P, { x: 133, y: 57, width: 60, height: 60, layoutMode: 'HORIZONTAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 4 }),
  set('opacity', 0.5, '0:3'),
  call('clone', [], '0:4'),
  call('appendChild', [ref('0:3')], '0:4'),
  get('width', '0:5'),
  get('width', '0:4'),
  call('createFrame'),
  set('layoutMode', 'VERTICAL', '0:6'),
  call('createRectangle'),
  get('height', '0:6')
)

add(
  call('createRectangle'),
  call('group', [[ref('0:3'), { $node: null }], ref(P)]),
  call('group', [[ref('0:3'), 'x'], ref(P)]),
  call('group', [[ref('0:3'), 5], ref(P)]),
  call('group', [[ref('0:3'), null], ref(P)]),
  call('group', [[ref('0:3'), { $undefined: true }], ref(P)]),
  call('ungroup', [{ $noZe: '9:9' }]),
  call('ungroup', ['0:3']),
  call('ungroup', [7]),
  call('ungroup', [null]),
  call('ungroup', []),
  call('group', [[ref('0:3')], ref('9:9')]),
  call('group', []),
  call('group', [[ref('0:3')]]),
  call('group', [[ref('0:3')], null]),
  call('group', [undefined, ref(P)]),
  call('group', [null, ref(P)]),
  call('group', ['x', ref(P)]),
  call('group', [{ a: 1 }, ref(P)]),
  set('selection', [ref('0:3'), { a: 1 }, 'x'], P),
  get('selection', P),
  set('selection', [ref('0:3'), 5, 'y'], P),
  set('selection', [ref('0:3')], P),
  get('selection', P),
  set('selection', [null], P),
  set('selection', null, P),
  { op: 'figmaSet', node: P, prop: 'selection' },
  set('selection', 'x', P),
  set('selection', { a: 1 }, P),
  get('selection', P),
  call('group', [[], ref('9:9'), 0]),
  get('children', P)
)

// 8f. rescale.
add(
  node('FRAME', P, { x: 0, y: 0, width: 100, height: 80, layoutMode: 'VERTICAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 6, paddingTop: 3, strokeWeight: 2 }),
  node('RECTANGLE', '0:3', { width: 20, height: 30, cornerRadius: 4 }),
  node('ELLIPSE', '0:3', { width: 10, height: 10 }),
  node('FRAME', P, { x: 200, y: 0, width: 50, height: 50 }),
  node('RECTANGLE', '0:6', { x: 10, y: 10, width: 20, height: 20, horizontalConstraint: 'MAX' }),
  get('height', '0:3'),
  call('rescale', [2], '0:3'),
  ...['width', 'height', 'itemSpacing', 'paddingTop', 'strokeWeight'].map((prop) => get(prop, '0:3')),
  get('cornerRadius', '0:4'),
  get('y', '0:5'),
  set('itemSpacing', 1, '0:3'),
  get('height', '0:3'),
  call('rescale', [0.5], '0:6'),
  ...['x', 'width'].map((prop) => get(prop, '0:7')),
  set('width', 80, '0:6'),
  get('x', '0:7'),
  call('rescale', [0], '0:4'),
  call('rescale', [-1], '0:4'),
  call('rescale', ['x'], '0:4'),
  call('rescale', [{ $num: 'NaN' }], '0:4'),
  call('rescale', [], '0:4'),
  call('rescale', [1e-9], '0:4'),
  call('rescale', [2], '9:9'),
  call('rescale', [2], P),
  call('rescale', [2], ROOT),
  call('createSlice'),
  call('rescale', [3], '0:8'),
  call('createLine'),
  call('rescale', [3], '0:9'),
  get('width', '0:9'),
  get('strokeWeight', '0:9')
)

// 8g. createPage.
add(
  call('createPage'),
  ...['type', 'name', 'children', 'parent', 'width', 'removed'].map((prop) => get(prop, '0:3')),
  get('children', ROOT),
  set('currentPage', ref('0:3')),
  call('createRectangle'),
  get('parent', '0:4'),
  get('currentPage'),
  set('theme', 'dark'),
  call('createPage'),
  get('name', '0:5'),
  call('remove', [], '0:3'),
  get('children', ROOT)
)

// 8h. Paint setters.
const RED = { type: 'SOLID', color: { r: 1, g: 0, b: 0 } }
add(
  call('createRectangle'),
  call('createFrame'),
  set('fills', [RED, { type: 'SOLID', color: { r: 0, g: 0.5, b: 1, a: 0.5 }, opacity: 0.25, visible: false, blendMode: 'MULTIPLY' }, { type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 0.3 } }], '0:3'),
  get('fills', '0:3'),
  set('fills', [], '0:3'),
  get('fills', '0:3'),
  set('fills', [{ ...RED, boundVariables: { color: { type: 'VARIABLE_ALIAS', id: 'VariableID:9' } } }], '0:3'),
  get('fills', '0:3'),
  set('fills', null, '0:3'),
  { op: 'figmaSet', node: '0:3', prop: 'fills' },
  set('fills', 'x', '0:3'),
  set('fills', { $num: 'NaN' }, '0:3'),
  set('fills', { a: 1 }, '0:3'),
  set('fills', [{ type: 'SHADER' }], '0:3'),
  set('fills', [RED, { type: 'NOPE' }], '0:3'),
  set('fills', [5, { type: 7 }], '0:3'),
  set('fills', [RED], '9:9'),
  set('strokes', [RED], '0:3'),
  ...['strokes', 'strokeWeight', 'strokeAlign'].map((prop) => get(prop, '0:3')),
  set('strokeWeight', 4, '0:3'),
  set('strokeAlign', 'OUTSIDE', '0:3'),
  set('strokes', [RED, { type: 'SOLID', color: { r: 0, g: 1, b: 0 }, opacity: 0.5 }], '0:3'),
  ...['strokes', 'strokeWeight', 'strokeAlign'].map((prop) => get(prop, '0:3')),
  set('strokes', [], '0:3'),
  ...['strokes', 'strokeWeight'].map((prop) => get(prop, '0:3')),
  set('strokes', [RED], '0:3'),
  get('strokeWeight', '0:3'),
  set('strokes', 'x', '0:3'),
  set('strokes', [{ type: 'SHADER' }], '0:3'),
  set('fills', [RED], '0:4'),
  get('fills', '0:4')
)

add(
  call('createRectangle'),
  ...[
    [{ type: 'SOLID', color: { r: 10, g: -1, b: 0.5, a: 2 }, opacity: 0.5 }],
    [{ type: 'SOLID' }],
    [{ type: 'SOLID', color: 5 }],
    [{ type: 'SOLID', color: { r: 'x', g: { $num: 'NaN' } }, extra: 1, visible: 'no' }],
    [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, z: 1 }, blendMode: 'NOPE' }],
    [{ type: 'SOLID', color: { r: 0, g: 0, b: 0 }, blendMode: 3, opacity: -0.5 }],
    [{ type: 'SOLID', color: { r: 0, g: 0, b: 0 }, boundVariables: { color: { type: 'X', id: 3 }, other: 1 } }],
    [{ type: 'SOLID', color: { r: 0, g: 0, b: 0 }, boundVariables: { color: {} } }],
    [{ type: 'SOLID', color: { r: 0, g: 0, b: 0 }, boundVariables: 'x' }],
    [{ type: 'SOLID', color: { r: 0, g: 0, b: 0 }, boundVariables: { color: 'x' } }],
    [5, null, 'x', true],
    [{ type: 'SOLID', color: { r: 1, g: 1, b: 1 } }, { type: 'SOLID', color: null }],
    [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: null }, opacity: { $num: 'NaN' } }],
    [{ type: 'SOLID', color: { r: 0, g: 0, b: 0 }, blendMode: 'PASS_THROUGH' }]
  ].flatMap((paints) => [set('fills', paints, '0:3'), set('strokes', paints, '0:3')]),
  get('fills', '0:3'),
  get('strokes', '0:3')
)

const ROWS = [[1, 0, 0], [0, 1, 0]]
const STOPS = [{ position: 0, color: { r: 1, g: 0, b: 0, a: 1 } }, { position: 1, color: { r: 0, g: 0, b: 1, a: 0.5 } }]
add(
  call('createRectangle'),
  node('RECTANGLE', P, { strokes: [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, weight: 7, align: 'OUTSIDE' }], strokeWeight: 2 }),
  set('strokes', [RED], '0:4'),
  ...['strokes', 'strokeWeight', 'strokeAlign'].map((prop) => get(prop, '0:4')),
  set('fills', [{ type: 'GRADIENT_LINEAR', gradientTransform: ROWS, gradientStops: STOPS }, RED, { type: 'GRADIENT_RADIAL', gradientTransform: [[0.5, 0, 0.25], [0, 0.5, 0.25]], gradientStops: STOPS, opacity: 0.5, blendMode: 'SCREEN', visible: false }], '0:3'),
  get('fills', '0:3'),
  ...[
    [{ type: 'GRADIENT_LINEAR', gradientStops: STOPS }],
    [{ type: 'GRADIENT_LINEAR', gradientTransform: [[1, 0, 0]], gradientStops: STOPS }],
    [{ type: 'GRADIENT_LINEAR', gradientTransform: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], gradientStops: STOPS }],
    [RED, { type: 'GRADIENT_ANGULAR', gradientTransform: [[1, 0, 'x'], [0, 1, 0]], gradientStops: STOPS }],
    [{ type: 'GRADIENT_DIAMOND', gradientTransform: 'x', gradientStops: STOPS }],
    [{ type: 'GRADIENT_DIAMOND', gradientTransform: null, gradientStops: STOPS }],
    [{ type: 'GRADIENT_LINEAR', gradientTransform: ROWS }],
    [{ type: 'GRADIENT_LINEAR', gradientTransform: ROWS, gradientStops: 'x' }],
    [{ type: 'GRADIENT_LINEAR', gradientTransform: ROWS, gradientStops: [5, { position: 2, color: { r: 0, g: 0, b: 0 } }, { color: 'x', extra: 1, boundVariables: { color: { type: 'VARIABLE_ALIAS', id: 'v' } } }], opacity: 3, nope: 1 }],
    [{ type: 'GRADIENT_LINEAR', gradientTransform: { $num: 'NaN' }, gradientStops: [] }]
  ].flatMap((paints) => [set('fills', paints, '0:3'), set('strokes', paints, '0:4')]),
  get('fills', '0:3'),
  get('strokes', '0:4')
)

// 8i. Effect setters.
const SHADOW_COLOR = { r: 0, g: 0, b: 0, a: 0.5 }
const SHADOW = { type: 'DROP_SHADOW', color: SHADOW_COLOR, offset: { x: 1, y: 2 }, radius: 4, visible: true, blendMode: 'NORMAL' }
add(
  call('createRectangle'),
  set('effects', [SHADOW, { ...SHADOW, type: 'INNER_SHADOW', spread: 3, blendMode: 'PASS_THROUGH' }, { type: 'LAYER_BLUR', radius: 3, visible: false }, { type: 'BACKGROUND_BLUR', radius: 0, visible: true, blurType: 'NORMAL', boundVariables: {} }, { ...SHADOW, showShadowBehindNode: true }], '0:3'),
  get('effects', '0:3'),
  set('effects', [], '0:3'),
  get('effects', '0:3'),
  ...[
    'x', null, 5, {}, [5], [null], [{}], [{ type: 'NOPE' }], [{ type: 5 }],
    [{ ...SHADOW, radius: 'x' }], [{ ...SHADOW, radius: -1 }], [{ ...SHADOW, radius: { $num: 'Infinity' } }], [{ ...SHADOW, radius: { $num: 'NaN' } }],
    [{ ...SHADOW, color: { r: 2, g: 0, b: 0, a: 1 } }], [{ ...SHADOW, color: { r: 0, g: 0, b: 0 } }], [{ ...SHADOW, color: 'x' }],
    [{ ...SHADOW, offset: { x: 1 } }], [{ ...SHADOW, blendMode: 'X' }], [{ ...SHADOW, visible: 1 }], [{ ...SHADOW, extra: 1 }],
    [{ type: 'DROP_SHADOW' }], [{ ...SHADOW, spread: 'x' }], [{ ...SHADOW, showShadowBehindNode: 1 }], [{ ...SHADOW, boundVariables: { a: 1 } }],
    [{ ...SHADOW, type: 'INNER_SHADOW', showShadowBehindNode: true }], [{ type: 'LAYER_BLUR', radius: 3, visible: true, blurType: 'X' }],
    [{ type: 'LAYER_BLUR', radius: 3 }], [{ type: 'BACKGROUND_BLUR', radius: 3, visible: true, blurType: 'PROGRESSIVE' }],
    [{ type: 'GLASS' }], [SHADOW, { type: 'SHADER' }], [SHADOW, { ...SHADOW, radius: 'y' }], [{ ...SHADOW, color: { r: 'a', g: 'b', b: 0, a: 1 }, radius: 'z' }],
    [{ ...SHADOW, offset: 'x' }], [{ ...SHADOW, color: { ...SHADOW_COLOR, z: 1 } }], [{ ...SHADOW, radius: { $undefined: true } }],
    [{ ...SHADOW, boundVariables: 'x' }], [{ ...SHADOW, radius: -0.5, color: { r: -1, g: 0, b: 0, a: 1 } }]
  ].map((effects) => set('effects', effects, '0:3')),
  { op: 'figmaSet', node: '0:3', prop: 'effects' },
  set('effects', [SHADOW], '9:9'),
  get('effects', '0:3')
)

// 8e. figma.group and figma.ungroup.
const groupReads = (id: string) => ['type', 'name', 'x', 'y', 'width', 'height', 'children', 'parent'].map((prop) => get(prop, id))
add(
  node('RECTANGLE', P, { x: 10, y: 20, width: 30, height: 40 }),
  node('ELLIPSE', P, { x: 50, y: 5, width: 20, height: 20, rotation: 30 }),
  node('RECTANGLE', P, { x: 0, y: 0, width: 5, height: 5 }),
  call('group', [[ref('0:4'), ref('0:3')], ref(P)]),
  ...groupReads('0:6'),
  get('children', P),
  get('x', '0:3'),
  call('ungroup', [ref('0:6')]),
  get('children', P),
  get('removed', '0:6'),
  get('x', '0:3'),
  call('group', [[ref('0:3'), ref('0:5')], ref(P), 0]),
  get('children', P),
  call('group', [[ref('0:4')], ref(P), 7]),
  get('children', P),
  call('group', [[ref('0:3'), ref('9:9')], ref(P)]),
  call('group', [[], ref(P)]),
  call('ungroup', [ref('9:9')]),
  call('ungroup', [ref('0:4')]),
  get('children', P)
)
add(
  node('FRAME', P, { x: 0, y: 0, width: 100, height: 100, layoutMode: 'HORIZONTAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 8, paddingLeft: 4 }),
  node('RECTANGLE', '0:3', { width: 20, height: 30 }),
  node('RECTANGLE', '0:3', { width: 10, height: 10 }),
  node('RECTANGLE', '0:3', { width: 15, height: 5 }),
  set('width', 50, '0:5'),
  call('group', [[ref('0:4'), ref('0:6')], ref('0:3'), 1]),
  ...groupReads('0:7'),
  get('width', '0:3'),
  get('x', '0:5'),
  call('ungroup', [ref('0:7')]),
  get('children', '0:3'),
  get('x', '0:6'),
  call('group', [[ref('0:4')], ref(P)]),
  ...groupReads('0:8'),
  get('width', '0:3')
)
add(
  node('FRAME', P, { x: 100, y: 100, width: 200, height: 200 }),
  node('RECTANGLE', '0:3', { x: 10, y: 10, width: 20, height: 20 }),
  node('RECTANGLE', P, { x: 5, y: 5, width: 10, height: 10, visible: false }),
  call('group', [[ref('0:4'), ref('0:5')], ref('0:3')]),
  ...groupReads('0:6'),
  call('createRectangle'),
  call('group', [[ref('0:7')], ref('0:6')]),
  get('children', '0:6'),
  call('group', [[ref('0:4')], ref('0:4')])
)

// 8d. Finders, clone and the aspect ratio lock.
add(
  node('FRAME', P, { name: 'Outer' }),
  node('RECTANGLE', '0:3'),
  node('FRAME', '0:3'),
  node('ELLIPSE', '0:5'),
  node('STICKY', P),
  node('TEXT', '0:7', { text: 'note' }),
  call('findAll', [], '0:2'),
  call('findAll', [null], '0:3'),
  call('findAll', [0], '0:3'),
  call('findChildren', [], '0:3'),
  call('findChildren', [''], '0:2'),
  call('findAll', [], '0:7'),
  call('findChildren', [], '0:4'),
  call('findAll', [], '9:9'),
  call('findAllWithCriteria', [{ types: ['ELLIPSE', 'FRAME', 3] }], '0:2'),
  call('findAllWithCriteria', [{ types: [] }], '0:2'),
  call('findAllWithCriteria', [{}], '0:3'),
  call('findAllWithCriteria', [{ types: 'FRAME' }], '0:3'),
  call('findAllWithCriteria', [{ types: '' }], '0:3'),
  call('findAllWithCriteria', [{ types: null }], '0:3'),
  call('findAllWithCriteria', [5], '0:3'),
  call('findAllWithCriteria', ['x'], '0:3'),
  call('findAllWithCriteria', [[1]], '0:3'),
  call('findAllWithCriteria', [], '0:3'),
  call('findAllWithCriteria', [null], '0:3'),
  call('findAllWithCriteria', [{ types: ['RECTANGLE'] }], '9:9')
)
add(
  node('FRAME', P, { x: 10, y: 10, width: 100, height: 100 }),
  node('RECTANGLE', '0:3', { x: 5, y: 5, width: 10, height: 10, name: 'Inner' }),
  call('clone', [], '0:3'),
  get('children', '0:5'),
  get('parent', '0:5'),
  call('clone', [], '0:4'),
  get('children', '0:3'),
  call('clone', [], '0:2'),
  get('children', '0:1'),
  call('clone', [], '9:9'),
  call('lockAspectRatio', [], '0:4'),
  get('targetAspectRatio', '0:4'),
  get('constrainProportions', '0:4'),
  call('unlockAspectRatio', [], '0:4'),
  get('constrainProportions', '0:4'),
  call('lockAspectRatio', [], '9:9')
)
add(
  node('FRAME', P, { width: 100, height: 40, layoutMode: 'HORIZONTAL', primaryAxisSizing: 'HUG', itemSpacing: 5 }),
  node('RECTANGLE', '0:3', { width: 20, height: 20 }),
  call('clone', [], '0:4'),
  get('width', '0:3'),
  call('findChildren', [], '0:3'),
  call('remove', [], '0:5'),
  call('findAll', [], '0:3'),
  get('width', '0:3')
)

// 8j. Instances and components: createInstance, detachInstance, swapComponent, resetOverrides,
// and the pending instance sync a read of a layer in an instance runs (pending-sync.ts).
const READ_ONLY = { librarySource: { identity: { libraryId: 'lib', assetKey: 'k', revisionId: 'r1' }, sourceNodeId: null, readOnly: true } }
add(
  call('createComponent'),
  call('createRectangle'),
  call('appendChild', [ref('0:4')], '0:3'),
  call('createInstance', [], '0:3'),
  ...['type', 'mainComponent', 'children', 'parent', 'name', 'width'].map((prop) => get(prop, '0:5')),
  set('name', 'Inner', '0:4'),
  get('children', '0:5'),
  get('name', '0:6'),
  set('fills', [RED], '0:4'),
  get('fills', '0:6'),
  call('resize', [30, 40], '0:4'),
  get('width', '0:6'),
  get('width', '0:5'),
  call('createInstance', [], '0:4'),
  call('createInstance', [], '9:9'),
  call('createInstance', [], '0:5'),
  set('currentPage', ref(P)),
  call('createInstance', [], '0:3'),
  get('parent', '0:7'),
  call('remove', [], '0:4'),
  get('children', '0:5'),
  get('children', '0:7'),
  call('remove', [], '0:3'),
  get('mainComponent', '0:5'),
  get('children', '0:5')
)
add(
  call('createComponent'),
  call('createEllipse'),
  call('appendChild', [ref('0:4')], '0:3'),
  call('createInstance', [], '0:3'),
  call('detachInstance', [], '0:3'),
  call('detachInstance', [], '0:4'),
  call('detachInstance', [], '0:5'),
  ...['type', 'mainComponent', 'children'].map((prop) => get(prop, '0:5')),
  set('name', 'After', '0:4'),
  get('name', '0:6'),
  call('detachInstance', [], '0:5'),
  call('detachInstance', [], '9:9'),
  node('INSTANCE', P, READ_ONLY),
  call('detachInstance', [], '0:7'),
  call('resetOverrides', [], '0:7'),
  call('swapComponent', [ref('0:3')], '0:7'),
  call('swapComponent', [ref('0:4')], '0:7'),
  get('type', '0:7')
)
add(
  call('createComponent'),
  call('createComponent'),
  set('name', 'B', '0:4'),
  call('createRectangle'),
  call('appendChild', [ref('0:5')], '0:4'),
  call('createInstance', [], '0:3'),
  call('swapComponent', [], '0:6'),
  call('swapComponent', [null], '0:6'),
  call('swapComponent', [ref('0:5')], '0:6'),
  call('swapComponent', ['x'], '0:6'),
  call('swapComponent', [{}], '0:6'),
  call('swapComponent', [3], '0:6'),
  call('swapComponent', [ref('9:9')], '0:6'),
  call('swapComponent', [ref('0:4')], '0:3'),
  call('swapComponent', [ref('0:4')], '0:5'),
  call('swapComponent', [ref('0:4')], '0:6'),
  ...['mainComponent', 'children', 'name', 'width'].map((prop) => get(prop, '0:6')),
  call('swapComponent', [ref('0:6')], '0:6'),
  call('swapComponent', [ref('0:3')], '0:6'),
  get('children', '0:6'),
  call('swapComponent', [ref('0:3')], '9:9')
)
add(
  call('createComponent'),
  call('createRectangle'),
  call('appendChild', [ref('0:4')], '0:3'),
  call('createInstance', [], '0:3'),
  set('name', 'Edited', '0:6'),
  set('opacity', 0.5, '0:6'),
  set('name', 'Mine', '0:5'),
  ...['name', 'opacity'].map((prop) => get(prop, '0:6')),
  call('resetOverrides', [], '0:6'),
  call('resetOverrides', [], '0:3'),
  call('resetOverrides', [], '9:9'),
  call('resetOverrides', [], '0:5'),
  ...['name', 'opacity'].map((prop) => get(prop, '0:6')),
  get('name', '0:5'),
  set('fills', [RED], '0:4'),
  get('fills', '0:6'),
  call('resetOverrides', [], '0:5'),
  get('children', '0:5')
)
// Nested components sync inner first; an instance of the outer one shows the inner edit.
add(
  call('createComponent'),
  call('createRectangle'),
  call('appendChild', [ref('0:4')], '0:3'),
  call('createComponent'),
  call('createInstance', [], '0:3'),
  call('appendChild', [ref('0:6')], '0:5'),
  call('createInstance', [], '0:5'),
  get('children', '0:8'),
  set('fills', [RED], '0:4'),
  set('name', 'Deep', '0:4'),
  get('children', '0:9'),
  ...['name', 'fills'].map((prop) => get(prop, '0:10')),
  ...['name', 'fills'].map((prop) => get(prop, '0:7')),
  call('resize', [10, 10], '0:4'),
  get('width', '0:10'),
  call('detachInstance', [], '0:6'),
  get('children', '0:8'),
  get('type', '0:9')
)
// A hugging component: the sync's edits are laid out in the same read.
add(
  node('COMPONENT', P, { width: 50, height: 20, layoutMode: 'HORIZONTAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 4 }),
  node('RECTANGLE', '0:3', { width: 10, height: 10 }),
  node('RECTANGLE', '0:3', { width: 10, height: 10 }),
  call('createInstance', [], '0:3'),
  get('width', '0:6'),
  call('resize', [30, 10], '0:4'),
  get('width', '0:3'),
  get('width', '0:6'),
  get('x', '0:8'),
  call('remove', [], '0:5'),
  get('children', '0:6'),
  get('width', '0:6'),
  call('createEllipse'),
  call('appendChild', [ref('0:9')], '0:3'),
  get('width', '0:6'),
  get('children', '0:6'),
  set('itemSpacing', 20, '0:3'),
  get('x', '0:7'),
  get('absoluteBoundingBox', '0:6'),
  set('x', 300, '0:6'),
  get('x', '0:6')
)
// The editor's own ops edit the component; the next API read syncs and lays out.
add(
  node('COMPONENT', P, { width: 50, height: 20, layoutMode: 'VERTICAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG' }),
  node('RECTANGLE', '0:3', { width: 10, height: 10 }),
  call('createInstance', [], '0:3'),
  { op: 'updateNode', id: '0:4', changes: { height: 33, name: 'Tall' } },
  get('height', '0:5'),
  get('name', '0:6'),
  { op: 'createNode', type: 'RECTANGLE', parent: '0:3', overrides: { width: 5, height: 5 } },
  get('height', '0:5'),
  { op: 'deleteNode', id: '0:4' },
  get('children', '0:5'),
  get('height', '0:5')
)

// createComponentFromNode: a frame or group becomes a component, any other layer is wrapped.
add(
  node('FRAME', P, { x: 10, y: 20, width: 100, height: 60, name: 'Card', layoutMode: 'HORIZONTAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 5 }),
  node('RECTANGLE', '0:3', { width: 20, height: 20 }),
  node('ELLIPSE', '0:3', { width: 10, height: 30 }),
  node('RECTANGLE', P, { x: 200, y: 5, width: 40, height: 40, name: 'Box' }),
  call('createComponentFromNode', []),
  call('createComponentFromNode', [null]),
  call('createComponentFromNode', ['x']),
  call('createComponentFromNode', [ref('9:9')]),
  call('createComponentFromNode', [ref('0:3')]),
  ...['type', 'name', 'children', 'parent', 'x', 'y', 'width', 'height', 'layoutMode', 'itemSpacing'].map((prop) => get(prop, '0:7')),
  get('removed', '0:3'),
  get('children', P),
  call('createComponentFromNode', [ref('0:6')]),
  ...['type', 'name', 'children', 'x', 'y', 'width', 'height', 'fills'].map((prop) => get(prop, '0:8')),
  ...['x', 'y', 'parent'].map((prop) => get(prop, '0:6')),
  get('children', P),
  call('createComponentFromNode', [ref('0:4')]),
  call('createComponentFromNode', [ref('0:8')]),
  call('createInstance', [], '0:8'),
  call('createComponentFromNode', [ref('0:9')]),
  call('createComponentFromNode', [ref('0:10')]),
  call('createComponentFromNode', [ref(P)]),
  get('children', ROOT),
  call('createComponentFromNode', [ref(ROOT)])
)
add(
  node('FRAME', P, { x: 0, y: 0, width: 200, height: 100, layoutMode: 'VERTICAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 4 }),
  node('RECTANGLE', '0:3', { width: 20, height: 20 }),
  node('GROUP', '0:3', { width: 30, height: 30 }),
  node('RECTANGLE', '0:5', { width: 30, height: 30 }),
  node('TEXT', '0:3', { width: 30, height: 10 }),
  set('itemSpacing', 10, '0:3'),
  call('createComponentFromNode', [ref('0:4')]),
  ...['type', 'parent', 'x', 'y', 'width'].map((prop) => get(prop, '0:8')),
  get('children', '0:3'),
  call('resize', [50, 50], '0:4'),
  call('createComponentFromNode', [ref('0:5')]),
  ...['type', 'children', 'x', 'y', 'height'].map((prop) => get(prop, '0:9')),
  get('height', '0:3'),
  get('children', '0:3'),
  call('createComponentFromNode', [ref('0:7')]),
  get('children', '0:3'),
  get('height', '0:3')
)

// 8k. Variable members: modes per collection and setBoundVariable (accessors/variables.ts).
const COLL = '0:3'
add(
  { op: 'createCollection', name: 'C' },
  { op: 'createMode', collectionId: COLL, name: 'Dark' },
  { op: 'createVariable', name: 'gap', type: 'FLOAT', collectionId: COLL, value: 12 },
  { op: 'createVariable', name: 'shown', type: 'BOOLEAN', collectionId: COLL, value: false },
  { op: 'createVariable', name: 'label', type: 'STRING', collectionId: COLL, value: 'x' },
  node('FRAME', P, { width: 100, height: 50, layoutMode: 'HORIZONTAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG' }),
  node('RECTANGLE', '0:9', { width: 10, height: 10, cornerRadius: 3 }),
  node('RECTANGLE', '0:9', { width: 10, height: 10 }),
  node('RECTANGLE', P, { ...READ_ONLY, width: 10, height: 10 }),
  ...['resolvedVariableModes', 'explicitVariableModes', 'width', 'boundVariables'].map((prop) => get(prop, '0:9')),
  call('setExplicitVariableModeForCollection', [], '0:9'),
  call('setExplicitVariableModeForCollection', [null, '0:4'], '0:9'),
  call('setExplicitVariableModeForCollection', [COLL, 'nope'], '0:9'),
  call('setExplicitVariableModeForCollection', ['nope', '0:4'], '0:9'),
  call('setExplicitVariableModeForCollection', [3, '0:4'], '0:9'),
  call('setExplicitVariableModeForCollection', [{ id: COLL }, 7], '0:9'),
  call('setExplicitVariableModeForCollection', [COLL, '0:4'], '9:9'),
  call('setExplicitVariableModeForCollection', [COLL, '0:4'], '0:12'),
  call('setExplicitVariableModeForCollection', [{ id: COLL }, '0:6'], '0:9'),
  call('setExplicitVariableModeForCollection', [COLL, '0:5'], '0:9'),
  call('setExplicitVariableModeForCollection', [COLL, '0:4'], '0:10'),
  ...['resolvedVariableModes', 'explicitVariableModes'].map((prop) => get(prop, '0:9')),
  ...['resolvedVariableModes', 'explicitVariableModes'].map((prop) => get(prop, '0:10')),
  get('resolvedVariableModes', '0:11'),
  call('setBoundVariable', [], '0:9'),
  call('setBoundVariable', ['fills', '0:6'], '0:9'),
  call('setBoundVariable', ['strokes', null], '0:9'),
  call('setBoundVariable', ['nope', '0:6'], '0:9'),
  call('setBoundVariable', [3, '0:6'], '0:9'),
  call('setBoundVariable', ['itemSpacing', 'nope'], '0:9'),
  call('setBoundVariable', ['itemSpacing', '0:7'], '0:9'),
  call('setBoundVariable', ['visible', '0:6'], '0:9'),
  call('setBoundVariable', ['characters', '0:6'], '0:9'),
  call('setBoundVariable', ['fontFamily', '0:8'], '0:9'),
  call('setBoundVariable', ['itemSpacing'], '0:9'),
  call('setBoundVariable', ['itemSpacing', 4], '0:9'),
  call('setBoundVariable', ['itemSpacing', '0:6'], '9:9'),
  call('setBoundVariable', ['width', '0:6'], '0:12'),
  call('setBoundVariable', ['itemSpacing', { id: '0:6' }], '0:9'),
  ...['itemSpacing', 'width', 'boundVariables'].map((prop) => get(prop, '0:9')),
  call('setBoundVariable', ['itemSpacing', '0:6'], '0:10'),
  call('setBoundVariable', ['paddingLeft', '0:6'], '0:10'),
  call('setBoundVariable', ['width', '0:6'], '0:10'),
  ...['width', 'boundVariables'].map((prop) => get(prop, '0:10')),
  get('width', '0:9'),
  call('setBoundVariable', ['visible', '0:7'], '0:11'),
  call('setBoundVariable', ['opacity', '0:6'], '0:11'),
  call('setBoundVariable', ['strokeTopWeight', '0:6'], '0:11'),
  call('setBoundVariable', ['minWidth', '0:6'], '0:11'),
  ...['visible', 'opacity', 'strokeTopWeight', 'minWidth', 'boundVariables'].map((prop) => get(prop, '0:11')),
  get('width', '0:9'),
  call('setBoundVariable', ['cornerRadius', '0:6'], '0:10'),
  ...['cornerRadius', 'topLeftRadius', 'boundVariables'].map((prop) => get(prop, '0:10')),
  call('setBoundVariable', ['cornerRadius', null], '0:10'),
  call('setBoundVariable', ['topLeftRadius', null], '0:10'),
  call('setBoundVariable', ['bottomRightRadius', '0:6'], '0:11'),
  ...['cornerRadius', 'topLeftRadius', 'bottomRightRadius', 'boundVariables'].map((prop) => get(prop, '0:11')),
  call('setBoundVariable', ['width', null], '0:10'),
  call('setBoundVariable', ['height', null], '0:10'),
  ...['width', 'boundVariables'].map((prop) => get(prop, '0:10')),
  call('clearExplicitVariableModeForCollection', [], '0:9'),
  call('clearExplicitVariableModeForCollection', [COLL], '9:9'),
  call('clearExplicitVariableModeForCollection', ['nope'], '0:9'),
  call('clearExplicitVariableModeForCollection', [{ id: COLL }], '0:12'),
  call('clearExplicitVariableModeForCollection', [{ id: COLL }], '0:9'),
  call('clearExplicitVariableModeForCollection', [COLL], '0:10'),
  ...['resolvedVariableModes', 'explicitVariableModes'].map((prop) => get(prop, '0:10')),
  call('setBoundVariable', ['width', '0:6'], ROOT),
  call('setBoundVariable', ['width', '0:6'], P),
  call('setExplicitVariableModeForCollection', [COLL, '0:5'], P),
  get('resolvedVariableModes', '0:11')
)
// Modes and bindings inside components and instances.
add(
  { op: 'createCollection', name: 'C' },
  { op: 'createMode', collectionId: COLL, name: 'Dark' },
  { op: 'createVariable', name: 'gap', type: 'FLOAT', collectionId: COLL, value: 8 },
  node('COMPONENT', P, { width: 40, height: 40, layoutMode: 'VERTICAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG' }),
  node('RECTANGLE', '0:7', { width: 10, height: 10 }),
  call('createInstance', [], '0:7'),
  call('setBoundVariable', ['height', '0:6'], '0:8'),
  get('height', '0:9'),
  get('height', '0:10'),
  call('setBoundVariable', ['width', '0:6'], '0:10'),
  get('width', '0:10'),
  get('width', '0:9'),
  call('setExplicitVariableModeForCollection', [COLL, '0:5'], '0:9'),
  get('resolvedVariableModes', '0:10'),
  call('resetOverrides', [], '0:9'),
  ...['width', 'boundVariables'].map((prop) => get(prop, '0:10')),
  get('explicitVariableModes', '0:9')
)

// Setters that map their value before storing it: a stored value outside the field's type fails as
// InvalidField in both drivers (`storedFields` in e8.ts), after the setter's own type errors.
add(
  call('createRectangle'),
  set('constraints', { horizontal: 'héllo', vertical: 'MIN' }, '0:3'),
  set('constraints', { horizontal: 'MAX', vertical: 7 }, '0:3'),
  set('constraints', { horizontal: 'MAX' }, '0:3'),
  set('constraints', 3, '0:3'),
  set('constraints', null, '0:3'),
  set('constraints', ref('0:3'), '0:3'),
  get('constraints', '0:3'),
  set('layoutAlign', 'SIDEWAYS', '0:3'),
  set('layoutAlign', 4, '0:3'),
  set('layoutAlign', 'INHERIT', '0:3'),
  get('layoutAlign', '0:3'),
  set('annotations', [{ label: 'a', properties: [{ type: 'nope' }] }], '0:3'),
  set('annotations', [{ label: 3 }], '0:3'),
  set('annotations', [{ label: 'a', labelMarkdown: null, categoryId: 5 }], '0:3'),
  set('annotations', [{ properties: 'x' }], '0:3'),
  set('annotations', [{ properties: [null] }], '0:3'),
  set('annotations', [7, 'x'], '0:3'),
  set('annotations', [ref('0:3')], '0:3'),
  get('annotations', '0:3'),
  set('annotations', [{ label: 'ok', properties: [{ type: 'width' }, 'fills'] }], '0:3'),
  get('annotations', '0:3'),
  set('constraints', { horizontal: 'x' }, '9:9')
)

// 8l. Text accessors. The driver loads no font, so a setter that lays text out again fails on the
// unloaded font after its own argument checks; getters read the text's own style.
const TEXT_READS = ['characters', 'fontSize', 'fontName', 'fontWeight', 'textAlignHorizontal', 'textAlignVertical', 'textAutoResize', 'letterSpacing', 'lineHeight', 'textCase', 'hyperlink', 'textStyleId', 'textDecoration', 'openTypeFeatures', 'maxLines', 'listSpacing', 'paragraphSpacing', 'paragraphIndent', 'hangingList', 'textTruncation', 'autoRename']
const TEXT_FONT_SETTERS = ['characters', 'fontSize', 'textAlignHorizontal', 'textAlignVertical', 'textAutoResize', 'maxLines', 'hangingList', 'textTruncation', 'textCase', 'textDecoration']
add(
  call('createText'),
  ...TEXT_READS.map((prop) => get(prop, '0:3')),
  ...['width', 'height', 'fills', 'name'].map((prop) => get(prop, '0:3')),
  ...TEXT_FONT_SETTERS.map((prop) => set(prop, prop === 'characters' ? 'Hi' : 3, '0:3')),
  set('hangingList', 'x', '0:3'),
  set('autoRename', false, '0:3'),
  set('autoRename', 3, '0:3'),
  get('autoRename', '0:3'),
  set('letterSpacing', 2, '0:3'),
  set('letterSpacing', { unit: 'PERCENT', value: 5 }, '0:3'),
  set('letterSpacing', { unit: 'AUTO' }, '0:3'),
  set('letterSpacing', { value: 'x', unit: 'EM' }, '0:3'),
  set('letterSpacing', { value: { $num: 'NaN' } }, '0:3'),
  set('letterSpacing', [], '0:3'),
  set('letterSpacing', null, '0:3'),
  set('letterSpacing', 'x', '0:3'),
  set('letterSpacing', true, '0:3'),
  set('lineHeight', null, '0:3'),
  set('lineHeight', 20, '0:3'),
  set('lineHeight', { unit: 'AUTO' }, '0:3'),
  set('lineHeight', { unit: 'EM', value: 1 }, '0:3'),
  set('lineHeight', { unit: 'PIXELS' }, '0:3'),
  set('lineHeight', { unit: 'PERCENT', value: null }, '0:3'),
  set('lineHeight', { unit: 'PIXELS', value: 12 }, '0:3'),
  set('lineHeight', 'x', '0:3'),
  ...['listSpacing', 'paragraphSpacing', 'paragraphIndent'].flatMap((prop) => [0, 4, -1, null, true, false, { $num: 'NaN' }].map((value) => set(prop, value, '0:3'))),
  set('fontWeight', 700, '0:3'),
  set('fontWeight', 350, '0:3'),
  set('fontWeight', 0, '0:3'),
  set('fontWeight', { $num: 'NaN' }, '0:3'),
  ...TEXT_READS.map((prop) => get(prop, '0:3')),
  call('remove', [], '0:3'),
  get('characters', '0:3'),
  set('characters', 'x', '0:3'),
  set('fontWeight', 400, '0:3'),
  set('autoRename', true, '0:3')
)
add(
  node('TEXT', P, { text: 'Hello\nWorld', width: 50, height: 28, fontFamily: '', fontWeight: 700, italic: true, fontStyle: null, textCase: 'UPPER', textDecoration: 'UNDERLINE', maxLines: 2 }),
  node('TEXT', P, { text: 'Hi', width: 20, height: 14, fontFamily: 'Roboto', fontStyle: 'Semi Bold', fontWeight: 600, fontVariations: [{ axis: 'wdth', value: 80 }, { axis: 'wght', value: 550 }], fontFeatures: [{ tag: 'liga', enabled: false }, { tag: 'ss01', enabled: true }, { tag: 'liga', enabled: true }], lineHeight: { unit: 'PIXELS', value: 20 }, letterSpacing: { unit: 'PERCENT', value: -2 }, textStyleId: 'S:1', paragraphSpacing: 6, listSpacing: 2, paragraphIndent: 3, hangingList: true, textTruncation: 'ENDING', autoRename: false }),
  node('TEXT', P, { text: '', fontWeight: 0, italic: true, fontStyle: '' }),
  node('RECTANGLE', P),
  ...['0:3', '0:4', '0:5', '0:6'].flatMap((id) => TEXT_READS.map((prop) => get(prop, id))),
  ...['0:3', '0:4', '0:5', '0:6'].flatMap((id) => [set('characters', 'x', id), set('fontSize', 9, id), set('fontWeight', 500, id)]),
  set('paragraphSpacing', -2, '0:4'),
  set('lineHeight', { unit: 'PERCENT', value: 120 }, '0:4'),
  call('createText'),
  set('autoRename', false, '0:7'),
  call('appendChild', [ref('0:7')], '0:6'),
  get('parent', '0:7')
)

// Text layers through other accessors: bindings of text with no characters, fills, and edits that
// size auto-sizing text again.
add(
  { op: 'createCollection', name: 'C' },
  { op: 'createVariable', name: 'size', type: 'FLOAT', collectionId: '0:3', value: 18 },
  { op: 'createVariable', name: 'family', type: 'STRING', collectionId: '0:3', value: 'Roboto' },
  call('createText'),
  call('setBoundVariable', ['fontSize', '0:5'], '0:7'),
  call('setBoundVariable', ['paragraphSpacing', '0:5'], '0:7'),
  call('setBoundVariable', ['fontFamily', '0:6'], '0:7'),
  call('setBoundVariable', ['visible', null], '0:7'),
  call('setBoundVariable', ['opacity', '0:5'], '0:7'),
  ...['boundVariables', 'fontSize', 'fontName', 'width', 'height', 'fills', 'opacity'].map((prop) => get(prop, '0:7')),
  call('setBoundVariable', ['fontSize', null], '0:7'),
  get('boundVariables', '0:7'),
  set('fills', [{ type: 'SOLID', color: { r: 1, g: 0, b: 0 } }], '0:7'),
  node('TEXT', P, { text: 'Wide text here', width: 40, height: 14, textAutoResize: 'HEIGHT', fills: [{ type: 'SOLID', color: { r: 0, g: 0, b: 1, a: 1 }, opacity: 0.5, visible: true }] }),
  get('fills', '0:9'),
  set('cornerRadius', 2, '0:9'),
  call('resize', [120, 10], '0:9'),
  set('x', 5, '0:8'),
  call('resize', [30, 30], '0:8'),
  ...['width', 'height'].flatMap((prop) => [get(prop, '0:8'), get(prop, '0:9')])
)

// A theme set to undefined makes layers as the light theme does (the default parameter).
add({ op: 'figmaSet', prop: 'theme' }, get('theme'), call('createSection'), get('fills', '0:3'), call('createPage'), get('name', '0:4'), call('createSection'), get('fills', '0:5'))

// 8m. Style references: a text's fill and text styles are set for every character (no range keeps
// its own), an edit to the styled fields leaves the style, and other layers keep theirs as fields.
add(
  node('TEXT', P, { text: 'Styled', width: 40, height: 14, fillStyleId: 'S:fill', textStyleId: 'S:text', strokeStyleId: 'S:stroke' }),
  node('RECTANGLE', P, { fillStyleId: 'S:fill', effectStyleId: 'S:fx' }),
  ...['fillStyleId', 'textStyleId'].flatMap((prop) => [get(prop, '0:3'), get(prop, '0:4')]),
  set('fillStyleId', 'S:other', '0:3'),
  set('textStyleId', 'S:t2', '0:3'),
  ...['fillStyleId', 'textStyleId'].map((prop) => get(prop, '0:3')),
  set('fills', [{ type: 'SOLID', color: { r: 0, g: 1, b: 0 } }], '0:3'),
  get('fillStyleId', '0:3'),
  set('fillStyleId', '', '0:3'),
  set('textStyleId', null, '0:3'),
  set('textStyleId', 0, '0:3'),
  ...['fillStyleId', 'textStyleId'].map((prop) => get(prop, '0:3')),
  set('textStyleId', 'S:t3', '0:4'),
  get('textStyleId', '0:4'),
  set('fills', [], '0:4'),
  get('fillStyleId', '0:4'),
  call('createText'),
  set('textStyleId', 'S:t', '0:5'),
  set('fillStyleId', 'S:f', '0:5'),
  ...['fillStyleId', 'textStyleId', 'fills'].map((prop) => get(prop, '0:5')),
  call('remove', [], '0:5'),
  set('textStyleId', 'S:t', '0:5'),
  set('fillStyleId', 'S:t', '0:5')
)
// insertCharacters and deleteCharacters check their positions, then need the text's font.
add(
  node('TEXT', P, { text: 'Hello', width: 30, height: 14 }),
  call('insertCharacters', [0, 'x'], '0:3'),
  call('insertCharacters', [5, 'x', 'AFTER'], '0:3'),
  call('insertCharacters', [6, 'x'], '0:3'),
  call('insertCharacters', [-1, 'x'], '0:3'),
  call('insertCharacters', [1.5, 'x'], '0:3'),
  call('insertCharacters', ['1', 'x'], '0:3'),
  call('insertCharacters', [], '0:3'),
  call('insertCharacters', [0, 'x', 'MIDDLE'], '0:3'),
  call('insertCharacters', [9, 'x', null], '0:3'),
  call('deleteCharacters', [0, 1], '0:3'),
  call('deleteCharacters', [2, 1], '0:3'),
  call('deleteCharacters', [0, 6], '0:3'),
  call('deleteCharacters', [-1, 2], '0:3'),
  call('deleteCharacters', [0], '0:3'),
  call('deleteCharacters', [{ $num: 'Infinity' }, 1], '0:3'),
  call('deleteCharacters', [{ $num: '-0' }, 0], '0:3'),
  call('insertCharacters', [0, 'x'], P),
  call('deleteCharacters', [0, 0], '9:9'),
  get('characters', '0:3')
)

// 8n. Connectors: `figma.createConnector` (scene-graph `createConnector`), strokes on the line
// sublayer (`strokeOwner`), and pending layout routing the connectors an edit moves.
const CONNECTOR_READS = ['type', 'name', 'x', 'y', 'width', 'height', 'strokes', 'strokeWeight', 'strokeAlign', 'fills', 'children', 'parent', 'absoluteBoundingBox', 'relativeTransform', 'dashPattern', 'strokeCap', 'strokeJoin', 'opacity', 'visible', 'boundVariables']
add(
  call('createConnector'),
  ...CONNECTOR_READS.map((prop) => get(prop, '0:3')),
  set('strokes', [{ type: 'SOLID', color: { r: 1, g: 0, b: 0 } }], '0:3'),
  set('strokeWeight', 4, '0:3'),
  set('dashPattern', [2, 2], '0:3'),
  ...['strokes', 'strokeWeight', 'dashPattern', 'width', 'height'].map((prop) => get(prop, '0:3')),
  set('strokeJoin', 'ROUND', '0:3'),
  set('strokeAlign', 'INSIDE', '0:3'),
  set('strokeCap', 'ROUND', '0:3'),
  ...['strokeJoin', 'strokeAlign', 'strokeCap', 'strokes'].map((prop) => get(prop, '0:3')),
  ...['type', 'name', 'strokes', 'x'].map((prop) => get(prop, '0:4')),
  call('clone', [], '0:3'),
  call('createConnector'),
  call('remove', [], '0:3'),
  get('strokes', '0:3'),
  get('removed', '0:3')
)
add(
  node('RECTANGLE', P, { x: 0, y: 0, width: 40, height: 40 }),
  node('RECTANGLE', P, { x: 200, y: 0, width: 40, height: 40 }),
  node('CONNECTOR', P, { connectorStart: { nodeId: '0:3', magnet: 'AUTO', position: { x: 0, y: 0 } }, connectorEnd: { nodeId: '0:4', magnet: 'AUTO', position: { x: 0, y: 0 } } }),
  set('x', 30, '0:3'),
  get('x', '0:5'),
  get('strokes', '0:5'),
  call('createConnector'),
  set('y', 90, '0:4'),
  get('width', '0:6'),
  call('remove', [], '0:4'),
  get('removed', '0:5')
)

// 8n1. A connector with free ends moved by `x`/`y` outside layout: the editor's routing carries
// its free ends with the line inside the edit (routing.ts:106 `carryFreeEnds`); a joined end stays
// (lane SG).
const FREE = (x: number, y: number) => ({ magnet: 'NONE', position: { x, y } })
add(
  call('createConnector'),
  set('x', 30, '0:3'),
  ...['x', 'y', 'width', 'height', 'connectorStart', 'connectorEnd'].map((prop) => get(prop, '0:3')),
  set('y', -12.5, '0:3'),
  ...['x', 'y', 'connectorStart', 'connectorEnd'].map((prop) => get(prop, '0:3')),
  call('resize', [80, 10], '0:3'),
  get('connectorEnd', '0:3'),
  set('x', 30, '0:3'),
  get('connectorStart', '0:3')
)
add(
  node('RECTANGLE', P, { x: 0, y: 0, width: 40, height: 40 }),
  node('CONNECTOR', P, { connectorStart: { nodeId: '0:3', magnet: 'AUTO', position: { x: 0, y: 0 } }, connectorEnd: FREE(300, 100) }),
  node('CONNECTOR', P, { connectorStart: FREE(10, 300), connectorEnd: FREE(200, 300) }),
  set('x', 50, '0:4'),
  ...['x', 'connectorStart', 'connectorEnd'].map((prop) => get(prop, '0:4')),
  set('x', 5, '0:5'),
  set('y', 7, '0:5'),
  ...['x', 'y', 'connectorStart', 'connectorEnd'].map((prop) => get(prop, '0:5')),
  call('clone', [], '0:5'),
  set('x', -40, '0:6'),
  get('connectorEnd', '0:6')
)

// 8n2. `figma.createShapeWithText` (shape-with-text.ts:33, scene-graph `createShapeWithText`): an
// ellipse 176 px square with its empty label, on the current page (lane SG).
const SHAPE_READS = ['type', 'name', 'x', 'y', 'width', 'height', 'fills', 'strokes', 'strokeWeight', 'cornerRadius', 'children', 'parent', 'layoutMode', 'paddingTop', 'paddingLeft', 'paddingRight', 'paddingBottom', 'clipsContent', 'absoluteBoundingBox']
add(
  call('createShapeWithText'),
  ...SHAPE_READS.map((prop) => get(prop, '0:3')),
  ...['type', 'name', 'x', 'y', 'width', 'height', 'characters', 'fills', 'parent'].map((prop) => get(prop, '0:4')),
  call('createShapeWithText'),
  get('x', '0:5'),
  set('width', 300, '0:3'),
  set('x', 40, '0:5'),
  ...['width', 'height', 'paddingLeft'].map((prop) => get(prop, '0:3')),
  call('remove', [], '0:5'),
  get('removed', '0:6')
)
add(
  node('CANVAS', ROOT, { name: 'Two' }),
  set('currentPage', ref('0:3')),
  call('createShapeWithText'),
  get('parent', '0:4'),
  call('clone', [], '0:4'),
  get('children', '0:6'),
  call('resize', [50, 20], '0:4'),
  ...['width', 'height', 'paddingTop'].map((prop) => get(prop, '0:4'))
)

// 8o. `figma.combineAsVariants`: the set wraps its variants exactly and takes their names as
// variant properties (slash paths, `Property=Value` pairs, or plain names).
add(
  node('COMPONENT', P, { name: 'Button/Primary', x: 10, y: 20, width: 40, height: 20 }),
  node('COMPONENT', P, { name: 'Button/Secondary', x: 60, y: 20, width: 40, height: 30 }),
  node('COMPONENT', P, { name: 'State=On, Size=L', x: 0, y: 100, width: 10, height: 10 }),
  node('COMPONENT', P, { name: 'State=Off', x: 20, y: 100, width: 10, height: 10 }),
  node('COMPONENT', P, { name: ' Card ', x: 0, y: 200, width: 10, height: 10 }),
  node('COMPONENT', P, { name: 'Card', x: 30, y: 200, width: 10, height: 10 }),
  node('COMPONENT', P, { name: '', x: 60, y: 200, width: 10, height: 10 }),
  node('RECTANGLE', P),
  call('combineAsVariants', [[ref('0:3'), ref('0:4')], ref(P)]),
  ...['type', 'name', 'x', 'y', 'width', 'height', 'fills', 'strokes', 'cornerRadius', 'children'].map((prop) => get(prop, '0:11')),
  ...['name', 'x', 'y', 'parent'].flatMap((prop) => [get(prop, '0:3'), get(prop, '0:4')]),
  call('combineAsVariants', [[ref('0:5'), ref('0:6')], ref(P), 0]),
  ...['name', 'x', 'children'].map((prop) => get(prop, '0:12')),
  ...['name'].flatMap((prop) => [get(prop, '0:5'), get(prop, '0:6')]),
  call('combineAsVariants', [[ref('0:7'), ref('0:8'), ref('0:9')], ref(P)]),
  ...['name', 'children'].map((prop) => get(prop, '0:13')),
  ...['0:7', '0:8', '0:9'].map((id) => get('name', id)),
  call('combineAsVariants', [[], ref(P)]),
  call('combineAsVariants', [[ref('0:3'), ref('0:3')], ref(P)]),
  call('combineAsVariants', [[ref('0:10')], ref(P)]),
  call('combineAsVariants', [[ref('0:3')], ref('9:9')]),
  call('combineAsVariants', [[{}, {}], ref(P)]),
  call('combineAsVariants', [[null], ref(P)]),
  call('combineAsVariants', [null, ref(P)]),
  call('combineAsVariants', [[ref('0:3')], null]),
  call('combineAsVariants', [[ref('0:3')], 'x']),
  call('combineAsVariants', [[ref('9:9')], ref(P)])
)
// A set made inside an auto layout frame, at an index, and one around a single variant.
add(
  node('FRAME', P, { width: 200, height: 100, layoutMode: 'HORIZONTAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: 5 }),
  node('COMPONENT', '0:3', { name: 'A', width: 20, height: 20 }),
  node('COMPONENT', '0:3', { name: 'B', width: 30, height: 10 }),
  node('RECTANGLE', '0:3', { width: 5, height: 5 }),
  call('combineAsVariants', [[ref('0:5'), ref('0:4')], ref('0:3'), 1]),
  ...['x', 'y', 'width', 'height', 'parent', 'children'].map((prop) => get(prop, '0:7')),
  get('children', '0:3'),
  get('width', '0:3'),
  call('createComponent'),
  call('combineAsVariants', [[ref('0:8')], ref(P)]),
  ...['name', 'width', 'height', 'children'].map((prop) => get(prop, '0:9')),
  get('name', '0:8')
)

// 8p. An instance's `overrides`: each layer with the fields an edit changed on it, as Figma names
// them, only while they differ from the component; nested instances and the instance's own size.
add(
  { op: 'createCollection', name: 'C' },
  { op: 'createMode', collectionId: '0:3', name: 'Dark' },
  node('COMPONENT', P, { name: 'A', width: 40, height: 40 }),
  node('RECTANGLE', '0:6', { name: 'R', width: 10, height: 10 }),
  node('FRAME', '0:6', { name: 'F', width: 10, height: 10 }),
  node('TEXT', '0:8', { name: 'T', text: 'x', width: 10, height: 10 }),
  call('createInstance', [], '0:6'),
  get('overrides', '0:10'),
  get('overrides', '0:6'),
  get('overrides', '0:7'),
  get('children', '0:10'),
  set('fills', [{ type: 'SOLID', color: { r: 1, g: 0, b: 0 } }], '0:11'),
  set('name', 'Renamed', '0:11'),
  set('opacity', 0.5, '0:12'),
  set('visible', false, '0:13'),
  set('cornerRadius', 3, '0:11'),
  set('strokeWeight', 2, '0:12'),
  set('strokes', [{ type: 'SOLID', color: { r: 0, g: 0, b: 1 } }], '0:12'),
  set('itemSpacing', 4, '0:12'),
  get('overrides', '0:10'),
  set('opacity', 1, '0:12'),
  call('resize', [80, 50], '0:10'),
  call('setExplicitVariableModeForCollection', ['0:3', '0:5'], '0:10'),
  get('overrides', '0:10'),
  node('COMPONENT', P, { name: 'B', x: 200, width: 60, height: 60 }),
  call('createInstance', [], '0:6'),
  call('appendChild', [{ $node: '0:15' }], '0:14'),
  call('createInstance', [], '0:14'),
  get('children', '0:19'),
  get('overrides', '0:19'),
  call('resetOverrides', [], '0:10'),
  get('overrides', '0:10'),
  call('remove', [], '0:10'),
  get('overrides', '0:10')
)

// 9. Generated scripts.
const random = prng(SEED)
const pick = <T>(items: readonly T[]): T => items[Math.floor(random() * items.length)]
const CREATE = ['createPage', 'createComponent', 'createFrame', 'createRectangle', 'createEllipse', 'createLine', 'createPolygon', 'createStar', 'createSlice', 'createVector', 'createSection']
const READS = ['overrides', 'id', 'type', 'name', 'removed', 'x', 'y', 'width', 'height', 'parent', 'children', 'opacity', 'visible', 'locked', 'expanded', 'isMask', 'maskType', 'blendMode', 'cornerRadius', 'rotation', 'relativeTransform', 'absoluteBoundingBox', 'pointCount', 'arcData', 'fills', 'strokes', 'strokeWeight', 'strokeAlign', 'strokeTopWeight', 'layoutMode', 'itemSpacing', 'layoutSizingHorizontal', 'constraints', 'layoutGrids', 'effects']
const NUMBERS: unknown[] = [0, 1, -3, 12.5, 100, 1e-9, { $num: 'NaN' }, { $num: '-0' }, 'x', null]
const NAMES = ['A', 'Box', '', 'héllo', '👩‍👩‍👧', 'Frame 2']

/**
 * A connector script: connectors (0:3 with sublayers 0:4-0:6, then 0:7-0:10) read and restroked.
 * Moving one carries its free ends in TS's editor routing, which the E8 port refuses (E5), so
 * these scripts do not move them.
 */
function generatedConnectors(): Op[] {
  const ops: Op[] = [...START, call('createConnector')]
  for (let step = 0; step < 10; step++) {
    const id = pick(['0:3', '0:3', '0:4', '0:5', '0:6'])
    const r = random()
    if (r < 0.5) ops.push(get(pick(CONNECTOR_READS), id))
    else if (r < 0.85) ops.push(set(pick(['strokeWeight', 'strokeJoin', 'dashPattern', 'strokeAlign', 'strokes', 'strokeCap']), pick([2, 'ROUND', [1, 2], 'x', 'INSIDE', [], [{ type: 'SOLID', color: { r: 0, g: 0, b: 1 } }]]), '0:3'))
    else if (r < 0.95) ops.push(random() < 0.4 ? call('createConnector') : call(pick(['clone', 'remove', 'getPluginDataKeys']), [], id))
    else ops.push(get(pick(['strokes', 'children']), '0:7'))
  }
  return [...ops, ...END]
}

function generated(): Op[] {
  if (random() < 0.08) return generatedConnectors()
  const ops: Op[] = [...START]
  let next = 3
  // A collection (0:3, mode 0:4) and a number variable (0:5) in some scripts.
  const withVariables = random() < 0.3
  if (withVariables) {
    ops.push({ op: 'createCollection', name: 'C' }, { op: 'createVariable', name: 'v', type: 'FLOAT', collectionId: '0:3', value: 6 })
    next = 6
  }
  const ids = (): string[] => Array.from({ length: Math.max(0, next - 3) }, (_, i) => `0:${i + 3}`)
  const any = (): string => (next > 3 && random() < 0.9 ? pick(ids()) : pick(['0:1', P, '9:9']))
  for (let step = 0; step < GENERATED_LENGTH; step++) {
    const r = random()
    if (r < 0.15 || next === 3) {
      ops.push(call(pick(CREATE)))
      next++
    } else if (r < 0.22) {
      const auto = random() < 0.5
      ops.push(
        node('FRAME', P, {
          x: Math.floor(random() * 200),
          y: Math.floor(random() * 200),
          width: 60,
          height: 60,
          ...(auto ? { layoutMode: pick(['HORIZONTAL', 'VERTICAL']), primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', itemSpacing: pick([0, 4, 10]) } : {})
        })
      )
      next++
    } else if (r < 0.45) ops.push(get(pick(READS), any()))
    else if (r < 0.55) ops.push(set(pick(['x', 'y']), pick(NUMBERS), any()))
    else if (r < 0.6) {
      if (random() < 0.5) ops.push(set('opacity', pick([0, 0.5, 1, 2, 'a']), any()))
      else if (random() < 0.3) ops.push(set('effects', pick([[], [SHADOW], [{ type: 'LAYER_BLUR', radius: 2, visible: true }], 'x', [{ type: 'NOPE' }]]), any()))
      else ops.push(set(pick(['fills', 'strokes']), pick([[], [{ type: 'SOLID', color: { r: 1, g: 0, b: 0 } }], [{ type: 'SOLID', color: { r: 0, g: 0, b: 1, a: 0.5 }, opacity: 0.5 }], 'x', [{ type: 'NOPE' }]]), any()))
    }
    else if (r < 0.65) ops.push(set(pick(['visible', 'locked', 'expanded']), random() < 0.5, any()))
    else if (r < 0.7)
      ops.push(
        random() < 0.5
          ? set('name', pick(NAMES), any())
          : set(pick(['rotation', 'cornerRadius', 'topLeftRadius', 'pointCount', 'innerRadius', 'blendMode', 'strokeWeight', 'strokeTopWeight', 'strokeMiterLimit', 'itemSpacing', 'paddingLeft', 'minWidth']), pick([...NUMBERS, 'MULTIPLY', 0.5]), any())
      )
    else if (r < 0.8) ops.push(call(random() < 0.6 ? 'appendChild' : 'insertChild', random() < 0.6 ? [ref(any())] : [Math.floor(random() * 4) - 1, ref(any())], any()))
    else if (r < 0.84) {
      const method = pick(['remove', 'remove', 'clone', 'findAll', 'findChildren', 'lockAspectRatio', 'resize', 'rescale', 'group', 'ungroup', 'createInstance', 'createInstance', 'detachInstance', 'swapComponent', 'resetOverrides', 'combineAsVariants'])
      const id = any()
      // Ungrouping a page or the document moves layers out of pages; grouping into the document is refused.
      const layer = id === ROOT || id === P ? '9:9' : id
      if (method === 'group') {
        const parent = id === ROOT ? P : id
        ops.push(call('group', [[ref(layer), ref(any())].filter((m) => m.$node !== ROOT && m.$node !== P), ref(parent)]))
        if (ids().length > 0) next++
        continue
      }
      if (method === 'ungroup') {
        ops.push(call('ungroup', [ref(layer)]))
        continue
      }
      if (method === 'createInstance') {
        ops.push(call('createInstance', [], id))
        next++
        continue
      }
      if (method === 'combineAsVariants') {
        ops.push(call('combineAsVariants', [[ref(any()), ref(any())].slice(0, 1 + Math.floor(random() * 2)), ref(pick([P, any()]))]))
        next++
        continue
      }
      if (method === 'swapComponent') {
        ops.push(call('swapComponent', [ref(any())], id))
        continue
      }
      // Cloning the document into its own page recurses until the stack overflows.
      const args = method === 'resize' ? [pick(NUMBERS), pick([10, 0, 33.5])] : method === 'rescale' ? [pick([0.5, 2, 0, 1.5, 'x'])] : []
      ops.push(call(method, args, method === 'clone' && id === '0:1' ? P : id))
    }
    else if (r < 0.9) ops.push(call(pick(['setPluginData', 'getPluginData', 'getPluginDataKeys']), pick([['k'], ['k', 'v'], ['k', ''], []]), any()))
    else if (r < 0.92) ops.push(call('getNodeById', [any()]))
    else if (r < 0.94) {
      ops.push(call('createComponentFromNode', [ref(any())]))
      next++
    }
    else if (r < 0.945) ops.push(get(pick(['root', 'currentPage', 'currentPageId', 'viewport'])))
    else if (r < 0.955) ops.push(get(pick(['root', 'currentPage', 'currentPageId', 'viewport'])))
    else if (r < 0.97) {
      const roll = random()
      if (roll < 0.15) {
        ops.push(call('createText'))
        next++
      } else if (roll < 0.5) ops.push(get(pick(TEXT_READS), any()))
      else if (roll < 0.65) ops.push(set(pick(TEXT_FONT_SETTERS), pick(['Hi', 3, null, 'LEFT']), any()))
      else if (roll < 0.75) ops.push(set('autoRename', random() < 0.5, any()))
      else if (roll < 0.85) ops.push(set(pick(['letterSpacing', 'lineHeight']), pick([2, null, 'x', { unit: 'PIXELS', value: 1 }, { unit: 'AUTO' }, { unit: 'EM', value: 'x' }]), any()))
      else if (roll < 0.93) ops.push(set(pick(['listSpacing', 'paragraphSpacing', 'paragraphIndent']), pick([0, 4, -1, null, true]), any()))
      else if (roll < 0.96) ops.push(set('fontWeight', pick([400, 700, 350, { $num: 'NaN' }]), any()))
      else if (roll < 0.98) ops.push(set(pick(['fillStyleId', 'textStyleId']), pick(['S:1', '', null]), any()))
      else ops.push(call(pick(['insertCharacters', 'deleteCharacters']), pick([[0, 'x'], [0, 0], [1, 0], [-1, 2], ['a']]), any()))
    }
    else if (r < 0.995) {
      const variable = withVariables ? pick(['0:5', '0:5', null, 'x']) : pick([null, 'x'])
      const roll = random()
      if (roll < 0.5) ops.push(call('setBoundVariable', [pick(['width', 'height', 'opacity', 'itemSpacing', 'paddingTop', 'cornerRadius', 'topLeftRadius', 'strokeWeight', 'minWidth', 'visible']), variable], any()))
      else if (roll < 0.7) ops.push(call('setExplicitVariableModeForCollection', ['0:3', pick(['0:4', 'x'])], any()))
      else if (roll < 0.85) ops.push(call('clearExplicitVariableModeForCollection', ['0:3'], any()))
      else ops.push(get(pick(['resolvedVariableModes', 'explicitVariableModes', 'boundVariables']), any()))
    }
    else ops.push(call('toString', [], any()))
  }
  return [...ops, ...END]
}
// --- Lane FU1: text with style runs. Each accessor reads a character's style or `mixed`, and a
// whole-text setter drops the runs' own value of what it sets (`text/style.ts`, `character-style.ts`).
const black = { type: 'SOLID', color: { r: 0, g: 0, b: 0 }, opacity: 1, visible: true }
const blue = { type: 'SOLID', color: { r: 0, g: 0, b: 1 }, opacity: 1, visible: true }
const red = { type: 'SOLID', color: { r: 1, g: 0, b: 0 }, opacity: 1, visible: true }
add(
  node('TEXT', P, {
    name: 'Copy',
    text: 'Hello world',
    fills: [black],
    styleRuns: [
      { start: 0, length: 5, style: { fontWeight: 700, fontSize: 20, fills: [blue] } },
      { start: 6, length: 5, style: { fontWeight: 700, fontSize: 20 } }
    ]
  }),
  get('fontSize', '0:3'),
  get('fontWeight', '0:3'),
  get('fontName', '0:3'),
  get('letterSpacing', '0:3'),
  get('lineHeight', '0:3'),
  get('textCase', '0:3'),
  get('textDecoration', '0:3'),
  get('textStyleId', '0:3'),
  get('fillStyleId', '0:3'),
  get('fills', '0:3'),
  get('openTypeFeatures', '0:3'),
  get('hyperlink', '0:3'),
  set('textStyleId', 'style-1', '0:3'),
  get('textStyleId', '0:3'),
  set('fillStyleId', 'fill-1', '0:3'),
  get('fillStyleId', '0:3'),
  set('fills', [red], '0:3'),
  get('fills', '0:3'),
  set('hyperlink', { type: 'URL', value: 'https://example.com/a' }, '0:3'),
  get('hyperlink', '0:3'),
  set('hyperlink', null, '0:3'),
  get('hyperlink', '0:3'),
  set('hyperlink', { type: 'URL', value: 'nope' }, '0:3'),
  set('hyperlink', { type: 'NODE', value: '0:2' }, '0:3'),
  get('hyperlink', '0:3'),
  set('hyperlink', { type: 'NODE', value: 'missing' }, '0:3'),
  set('hyperlink', { type: 'X', value: 'x' }, '0:3'),
  set('hyperlink', 'x', '0:3')
)
add(
  node('TEXT', P, {
    text: 'ab',
    styleRuns: [{ start: 0, length: 2, style: { fontSize: 14, textCase: 'UPPER' } }]
  }),
  get('fontSize', '0:3'),
  get('textCase', '0:3'),
  get('fontName', '0:3'),
  node('TEXT', P, { text: '', styleRuns: [] }),
  get('fontSize', '0:4'),
  get('hyperlink', '0:4')
)
// Lane EFU-2: text style runs. The accessors read and write a styled text through E6's style
// runs; setting a face reports the unloaded font, as the original does.
add(
  node('TEXT', P, {
    text: 'Hello World',
    width: 120,
    height: 28,
    styleRuns: [
      { start: 0, length: 5, style: { fontWeight: 700, fontSize: 20, fills: [{ type: 'SOLID', color: { r: 0, g: 0, b: 1, a: 1 }, opacity: 1, visible: true }] } },
      { start: 6, length: 5, style: { fontWeight: 700, fontSize: 20 } }
    ]
  }),
  get('characters', '0:3'),
  get('fontSize', '0:3'),
  get('fontWeight', '0:3'),
  get('fontName', '0:3'),
  get('fills', '0:3'),
  get('textStyleId', '0:3'),
  set('fontName', { family: 'Inter', style: 'Bold' }, '0:3'),
  get('fontSize', '0:3')
)
// Lane EFU-2: `textStyleId` stores what JS stores; a value a string|null field cannot hold (the
// sweep drew 2^53) is written, read back as given, and replaced by a later string or null.
for (const value of [9007199254740992, 'S:style', null, '\u0000raw:S:real']) {
  add(
    call('createText'),
    set('textStyleId', value, '0:3'),
    get('textStyleId', '0:3')
  )
}
// Lane EFU-3: the range methods (`ranges.ts`): getters read E6's character styles and paragraph
// styles; setters that style characters take the unloaded-font error; paints and links are written.
const rangeCall = (method: string, args: unknown[]) => ({ op: 'figmaCall', node: '0:3', method, args })
add(
  node('TEXT', P, {
    text: 'Hello\nWorld',
    width: 150,
    height: 40,
    styleRuns: [{ start: 0, length: 5, style: { fontSize: 20, fontWeight: 700 } }, { start: 6, length: 5, style: { fontSize: 12, fontWeight: 400 } }],
    textParagraphs: [{ listType: 'ORDERED', indentation: 2 }, { listType: 'NONE', indentation: 0, paragraphSpacing: 4 }]
  }),
  rangeCall('getRangeFontSize', [0, 5]),
  rangeCall('getRangeFontWeight', [0, 11]),
  rangeCall('getRangeAllFontNames', [0, 11]),
  rangeCall('getStyledTextSegments', [['fontSize', 'fontWeight'], 0, 11]),
  rangeCall('getRangeListOptions', [0, 5]),
  rangeCall('getRangeIndentation', [0, 11]),
  rangeCall('getRangeParagraphSpacing', [0, 11]),
  rangeCall('getRangeListSpacing', [0, 11]),
  rangeCall('getRangeParagraphIndent', [0, 11]),
  get('paragraphSpacing', '0:3'),
  get('listSpacing', '0:3'),
  get('paragraphIndent', '0:3'),
  rangeCall('setRangeFontSize', [0, 5, 18]),
  rangeCall('setRangeListOptions', [0, 5, { type: 'UNORDERED' }]),
  rangeCall('setRangeIndentation', [0, 5, 1]),
  rangeCall('setRangeParagraphSpacing', [0, 5, 2]),
  rangeCall('setRangeFills', [0, 5, [{ type: 'SOLID', color: { r: 1, g: 0, b: 0 }, opacity: 1, visible: true }]]),
  rangeCall('setRangeHyperlink', [0, 5, { type: 'URL', value: 'https://x' }]),
  rangeCall('getRangeHyperlink', [0, 5])
)
// Lane EFU-4: decoration paints, range fills and run bindings. A solid fill whose alpha is below 1
// reads its opacity as the product, and the decoration colour is `AUTO` or a solid paint; setting
// it on a range without underline is refused.
add(
  node('TEXT', P, {
    text: 'Under\nPlain',
    width: 150,
    height: 40,
    styleRuns: [
      { start: 0, length: 5, style: { textDecoration: 'UNDERLINE', textDecorationFills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 0.5 }, opacity: 1, visible: true }], boundVariables: [{ key: 'fontSize', value: 'v:1' }], fills: [{ type: 'SOLID', color: { r: 0, g: 0, b: 1, a: 0.5 }, opacity: 0.8, visible: true }] } },
      { start: 6, length: 5, style: { fontSize: 12 } }
    ]
  }),
  rangeCall('getRangeFills', [0, 5]),
  rangeCall('getRangeTextDecorationColor', [0, 5]),
  rangeCall('getRangeTextDecorationColor', [6, 11]),
  rangeCall('getStyledTextSegments', [['fills', 'textDecorationColor', 'boundVariables'], 0, 11]),
  rangeCall('setRangeTextDecorationColor', [0, 5, { value: 'AUTO' }]),
  rangeCall('setRangeTextDecorationColor', [0, 5, { value: { type: 'SOLID', color: { r: 0, g: 1, b: 0 }, opacity: 1, visible: true } }]),
  rangeCall('getRangeTextDecorationColor', [0, 5]),
  rangeCall('setRangeTextDecorationColor', [6, 11, { value: 'AUTO' }])
)
// Lane EFU-4: a text's `boundVariables` lists its own ids first and then its style runs', each
// once, as Figma reads a text layer.
add(
  node('TEXT', P, {
    text: 'Bind',
    width: 60,
    height: 20,
    boundVariables: { fontSize: 'v:layer' },
    styleRuns: [{ start: 0, length: 4, style: { boundVariables: [{ key: 'fontSize', value: 'v:run' }, { key: 'fontWeight', value: 'v:weight' }] } }]
  }),
  get('boundVariables', '0:3')
)
// Lane UNP-B. A sticky note's and a shape-with-text's `text`, edited in place.
add(
  node('STICKY', P, { text: 'Note' }),
  node('SHAPE_WITH_TEXT', P, { text: 'Shape' }),
  call('createNodeFromSvg', ['<svg/>'], P),
  get('text', '0:3'),
  get('text', '0:4'),
  set('characters', 'Edited', '0:5'),
  get('fills', '0:5'),
  get('text', '0:6')
)

// A paint's colour binds to a colour variable, as Figma binds paints set with an alias.
add(
  { op: 'createCollection', name: 'Paint' },
  { op: 'createVariable', name: 'red', type: 'COLOR', collectionId: '0:3', value: { r: 1, g: 0, b: 0, a: 1 } },
  node('RECTANGLE', P),
  set('fills', [{ type: 'SOLID', color: { r: 1, g: 0, b: 0 }, boundVariables: { color: { type: 'VARIABLE_ALIAS', id: '0:4' } } }], '0:5'),
  get('boundVariables', '0:5'),
  get('fills', '0:5'),
  set('strokes', [{ type: 'SOLID', color: { r: 0, g: 1, b: 0 }, boundVariables: { color: { type: 'VARIABLE_ALIAS', id: '0:4' } } }], '0:5'),
  get('boundVariables', '0:5'),
  set('fills', [{ type: 'SOLID', color: { r: 0, g: 0, b: 1 } }], '0:5'),
  get('boundVariables', '0:5')
)

// Image and video paints carry their media fields.
const HASH = '0123456789abcdef0123456789abcdef01234567'
add(
  node('RECTANGLE', P),
  set('fills', [{ type: 'IMAGE', imageHash: HASH, scaleMode: 'CROP', scalingFactor: 2, rotation: 15, filters: { exposure: 0.5, saturation: -1 }, opacity: 0.8, visible: true }], '0:3'),
  get('fills', '0:3'),
  set('fills', [{ type: 'IMAGE', imageHash: null, scaleMode: 'FILL' }], '0:3'),
  get('fills', '0:3'),
  set('fills', [{ type: 'VIDEO', videoHash: HASH, scaleMode: 'TILE', rotation: 90 }], '0:3'),
  get('fills', '0:3'),
  set('fills', [{ type: 'VIDEO', videoHash: 'nope', scaleMode: 'FILL' }], '0:3'),
  set('fills', [{ type: 'IMAGE', imageHash: HASH, scaleMode: 'CROP', filters: { tint: 2 } }], '0:3'),
  set('fills', [{ type: 'IMAGE', imageHash: HASH, scaleMode: 'NOPE' }], '0:3')
)

// Noise and texture effects keep their own fields, and only the first texture shows.
add(
  node('RECTANGLE', P),
  set('effects', [
    { type: 'NOISE', visible: true, noiseSize: 40, color: { r: 0.2, g: 0.3, b: 0.4, a: 1 }, density: 0.5, noiseType: 'MONOTONE' },
    { type: 'NOISE', visible: false, noiseSize: 120, noiseSizeVector: { x: 30, y: 60 }, color: { r: 1, g: 1, b: 1, a: 1 }, density: 0.2, noiseType: 'DUOTONE', secondaryColor: { r: 0, g: 0, b: 0, a: 1 } },
    { type: 'NOISE', visible: true, noiseSize: 10, color: { r: 1, g: 0, b: 0, a: 1 }, density: 1, noiseType: 'MULTITONE', opacity: 0.4 },
    { type: 'TEXTURE', visible: true, radius: 12, noiseSize: 8, noiseSizeVector: { x: 4, y: 9 }, clipToShape: true },
    { type: 'TEXTURE', visible: false, radius: 3, noiseSize: 8, clipToShape: false }
  ], '0:3'),
  get('effects', '0:3'),
  set('effects', [{ type: 'NOISE', visible: true, noiseSize: 1, color: { r: 0, g: 0, b: 0, a: 0 }, density: 0, noiseType: 'DUOTONE' }], '0:3'),
  set('effects', [{ type: 'TEXTURE', visible: true, radius: 1, noiseSize: 1, clipToShape: false, extra: 1 }], '0:3')
)

// A text binds every character, showing the variable's value there.
add(
  { op: 'createCollection', name: 'Text' },
  { op: 'createVariable', name: 'size', type: 'FLOAT', collectionId: '0:3', value: 18 },
  { op: 'createVariable', name: 'family', type: 'STRING', collectionId: '0:3', value: 'Roboto' },
  node('TEXT', P, { text: 'Ab', width: 40, height: 14 }),
  call('setBoundVariable', ['fontSize', '0:4'], '0:5'),
  get('boundVariables', '0:5'),
  get('fontSize', '0:5'),
  call('setBoundVariable', ['fontFamily', '0:5'], '0:5'),
  get('fontName', '0:5'),
  call('setBoundVariable', ['paragraphSpacing', '0:4'], '0:5'),
  get('boundVariables', '0:5'),
  call('setBoundVariable', ['fontSize', null], '0:5'),
  get('boundVariables', '0:5')
)

// A renamed variant takes its values from its name, and the set's value lists follow.
add(
  node('COMPONENT', P, { name: 'State=On', width: 20, height: 20 }),
  node('COMPONENT', P, { name: 'State=Off', width: 20, height: 20 }),
  call('combineAsVariants', [[ref('0:3'), ref('0:4')], ref(P)]),
  set('name', 'State=Busy', '0:3'),
  get('name', '0:3'),
  get('componentPropertyDefinitions', '0:5'),
  get('componentPropertyValues', '0:3'),
  set('name', 'State=Off', '0:3'),
  get('name', '0:3'),
  get('componentPropertyValues', '0:3'),
  set('name', 'Other=One', '0:3'),
  get('componentPropertyValues', '0:3')
)
add(...base(), call('union', [[1], ref('0:2')]))
add(...base(), call('union', [[ref('0:3')], 5]))
add(...base(), call('union', [[ref('0:3')], ref('0:2'), 'x']))
add(...base(), node('VECTOR', P, { name: 'Net', vectorNetwork: { vertices: [], segments: [], regions: [] } }), call('resize', [10, 10], '0:6'))
add(...base(), set('theme', 'x'), call('createPage', []))
// An unknown theme makes no layer whose defaults index the theme: a section's fills lookup is
// `undefined` and `copyFill` throws reading its color (defaults.ts).
add(set('theme', 'neon'), call('createSection'), get('name', '0:3'), call('createSection'))
add(set('theme', 7), call('createSection'), get('fills', '0:3'))
add(set('theme', { x: 1 }), call('createSection'))
add(set('theme', ['dark']), call('createSection'))
add(set('theme', null), call('createSection'))
add(...base(), set('fontWeight', 'x', '0:4'))
add(...base(), set('fontName', { family: 'A', style: 'Regular' }, '0:4'), get('fontName', '0:4'))
add(...base(), call('setBoundVariable', ['cornerRadius', '0:6'], '9:9'))
add(
  { op: 'createCollection', name: 'C2' },
  { op: 'createVariable', name: 'r', type: 'FLOAT', collectionId: '0:3', value: 4 },
  node('RECTANGLE', P, { width: 10, height: 10, cornerRadius: 3 }),
  call('setBoundVariable', ['cornerRadius', '0:4'], '0:5'),
  set('cornerRadius', 5, '0:5'),
  get('cornerRadius', '0:5'),
  get('boundVariables', '0:5')
)
add(
  node('RECTANGLE', P, {
    width: 10,
    height: 10,
    cornerRadius: 4,
    boundVariables: { cornerRadius: 'VariableID:1:1' },
    variableBindingScales: { cornerRadius: 2 }
  }),
  set('cornerRadius', 5, '0:3'),
  get('boundVariables', '0:3'),
  get('variableBindingScales', '0:3')
)
for (let i = 0; i < GENERATED; i++) scripts.push(generated())

// --- Lane WEB22: loaded bundled fonts on every E8 text setter and range method. The driver
// resets font state per script and stays offline; `loadFontAsync` is the real TS API. These
// scripts are appended after the generated ones so the earlier 876 inputs keep their positions.
const solidPaint = (r: number, g: number, b: number, opacity = 1) => ({
  type: 'SOLID',
  color: { r, g, b },
  opacity,
  visible: true
})
const loadFont = (style?: string, family = 'Inter'): Op =>
  call('loadFontAsync', [style === undefined ? { family } : { family, style }])
const regular = [loadFont('Regular')]
const interFaces = [
  loadFont('Regular'),
  loadFont('Bold'),
  loadFont('Bold Italic'),
  loadFont('SemiBold')
]
const addWith = (fonts: Op[], ...ops: Op[]) => scripts.push([...START, ...fonts, ...ops, ...END])
const rangeOp = (id: string, method: string, args: unknown[]): Op => ({
  op: 'figmaCall',
  node: id,
  method,
  args
})
const textNode = (overrides: Op = {}) =>
  node('TEXT', P, {
    name: 'Words',
    fontFamily: 'Inter',
    fontWeight: 400,
    italic: false,
    fontStyle: null,
    fontSize: 14,
    width: 120,
    height: 28,
    textAutoResize: 'NONE',
    ...overrides
  })

// Load failures, family-wide loads and a script that starts with no loaded face.
addWith([], loadFont('Regular', 'NoSuchFamily'), call('createText'), set('characters', 'Hi', '0:3'), get('characters', '0:3'))
addWith([loadFont('Regular')], loadFont('Hairline'), call('createText'), set('characters', 'Hi', '0:3'), get('characters', '0:3'), get('fontName', '0:3'))
addWith(
  [loadFont()],
  call('createText'),
  set('characters', 'Hi', '0:3'),
  get('fontName', '0:3'),
  get('hasMissingFont', '0:3'),
  set('fontWeight', 700, '0:3'),
  get('fontWeight', '0:3'),
  set('fontName', { family: 'Inter', style: 'Bold Italic' }, '0:3'),
  get('fontName', '0:3')
)

// Node text accessors and setters with loaded fonts.
addWith(
  interFaces,
  call('createText'),
  get('hasMissingFont', '0:3'),
  ...TEXT_READS.map((prop) => get(prop, '0:3')),
  set('characters', 'Hello\nWorld', '0:3'),
  get('hasMissingFont', '0:3'),
  ...TEXT_READS.map((prop) => get(prop, '0:3')),
  get('width', '0:3'),
  get('height', '0:3'),
  get('name', '0:3'),
  set('fontSize', 18, '0:3'),
  get('fontSize', '0:3'),
  set('fontWeight', 700, '0:3'),
  get('fontWeight', '0:3'),
  get('fontName', '0:3'),
  set('fontWeight', 400, '0:3'),
  set('fontName', { family: 'Inter', style: 'Bold' }, '0:3'),
  get('fontName', '0:3'),
  get('fontWeight', '0:3'),
  set('fontName', { family: 'Inter', style: 'Bold Italic' }, '0:3'),
  get('fontName', '0:3'),
  set('fontName', { family: 'Inter', style: 'Regular' }, '0:3'),
  get('fontName', '0:3'),
  set('fontName', { family: 'Inter', variationSettings: { wght: 600 } }, '0:3'),
  get('fontName', '0:3'),
  get('fontWeight', '0:3'),
  set('fontName', { family: 'Inter', style: 'Regular', variationSettings: { wght: 650, opsz: 20 } }, '0:3'),
  get('fontName', '0:3'),
  set('textCase', 'UPPER', '0:3'),
  get('textCase', '0:3'),
  set('textCase', 'ORIGINAL', '0:3'),
  set('textDecoration', 'UNDERLINE', '0:3'),
  get('textDecoration', '0:3'),
  set('textDecoration', 'NONE', '0:3'),
  set('letterSpacing', 4, '0:3'),
  get('letterSpacing', '0:3'),
  set('letterSpacing', { unit: 'PERCENT', value: 5 }, '0:3'),
  get('letterSpacing', '0:3'),
  set('lineHeight', 24, '0:3'),
  get('lineHeight', '0:3'),
  set('lineHeight', { unit: 'PERCENT', value: 120 }, '0:3'),
  get('lineHeight', '0:3'),
  set('lineHeight', { unit: 'AUTO' }, '0:3'),
  get('lineHeight', '0:3'),
  set('lineHeight', null, '0:3'),
  get('lineHeight', '0:3'),
  set('textAlignHorizontal', 'CENTER', '0:3'),
  set('textAlignVertical', 'BOTTOM', '0:3'),
  get('textAlignHorizontal', '0:3'),
  get('textAlignVertical', '0:3'),
  set('maxLines', 3, '0:3'),
  set('maxLines', null, '0:3'),
  get('maxLines', '0:3'),
  set('hangingList', true, '0:3'),
  set('hangingList', false, '0:3'),
  get('hangingList', '0:3'),
  set('textTruncation', 'ENDING', '0:3'),
  set('textTruncation', 'DISABLED', '0:3'),
  get('textTruncation', '0:3'),
  set('autoRename', false, '0:3'),
  set('autoRename', true, '0:3'),
  set('hyperlink', { type: 'URL', value: 'https://example.com/x' }, '0:3'),
  get('hyperlink', '0:3'),
  set('hyperlink', null, '0:3'),
  get('hyperlink', '0:3'),
  set('textStyleId', 'S:1', '0:3'),
  get('textStyleId', '0:3'),
  set('textStyleId', null, '0:3'),
  set('fillStyleId', 'S:fill', '0:3'),
  get('fillStyleId', '0:3'),
  get('width', '0:3'),
  get('height', '0:3'),
  get('name', '0:3')
)

// Auto-resize text measured with loaded fonts.
addWith(
  interFaces,
  call('createText'),
  set('characters', 'Auto sized text', '0:3'),
  get('width', '0:3'),
  get('height', '0:3'),
  set('textAutoResize', 'HEIGHT', '0:3'),
  call('resize', [40, 20], '0:3'),
  get('width', '0:3'),
  get('height', '0:3'),
  set('characters', 'Longer text that wraps here', '0:3'),
  get('height', '0:3'),
  set('fontSize', 20, '0:3'),
  get('height', '0:3'),
  set('letterSpacing', 2, '0:3'),
  get('height', '0:3'),
  set('lineHeight', 30, '0:3'),
  get('height', '0:3'),
  set('textAutoResize', 'WIDTH_AND_HEIGHT', '0:3'),
  set('maxLines', 1, '0:3'),
  get('width', '0:3'),
  get('height', '0:3'),
  set('textAutoResize', 'NONE', '0:3'),
  get('width', '0:3'),
  get('height', '0:3'),
  set('fontSize', 18, '0:3'),
  set('characters', 'Changed', '0:3'),
  get('width', '0:3'),
  get('height', '0:3')
)

// Node text setters' own validation, with the font loaded.
addWith(
  regular,
  textNode({ text: 'Validate' }),
  set('letterSpacing', null, '0:3'),
  set('letterSpacing', 'x', '0:3'),
  set('letterSpacing', true, '0:3'),
  set('letterSpacing', [], '0:3'),
  set('letterSpacing', { unit: 'AUTO' }, '0:3'),
  set('letterSpacing', { value: 'x', unit: 'EM' }, '0:3'),
  set('letterSpacing', { value: { $num: 'NaN' } }, '0:3'),
  set('lineHeight', 'x', '0:3'),
  set('lineHeight', true, '0:3'),
  set('lineHeight', [], '0:3'),
  set('lineHeight', { unit: 'EM', value: 1 }, '0:3'),
  set('lineHeight', { unit: 'PIXELS' }, '0:3'),
  set('lineHeight', { unit: 'PERCENT', value: 'x' }, '0:3'),
  set('fontName', null, '0:3'),
  set('fontName', 5, '0:3'),
  set('fontName', [], '0:3'),
  set('fontName', { family: 5 }, '0:3'),
  set('fontName', { family: 'Inter', style: 5 }, '0:3'),
  set('fontName', { family: 'Inter', variationSettings: [] }, '0:3'),
  set('fontName', { family: 'Inter', variationSettings: { wght: 'x' } }, '0:3'),
  set('fontName', { family: 'Inter', variationSettings: { zz: 1 } }, '0:3'),
  set('fontName', { family: 'Nope', style: 'Regular' }, '0:3'),
  set('fontName', { family: 'Inter', variationSettings: { wght: 600 } }, '0:3'),
  set('fontSize', 0, '0:3'),
  set('fontSize', -2, '0:3'),
  set('fontSize', 1.5, '0:3'),
  set('listSpacing', -1, '0:3'),
  set('listSpacing', { $num: 'NaN' }, '0:3'),
  set('listSpacing', 'x', '0:3'),
  set('listSpacing', undefined, '0:3'),
  set('paragraphSpacing', -1, '0:3'),
  set('paragraphSpacing', undefined, '0:3'),
  set('paragraphIndent', -1, '0:3'),
  set('paragraphIndent', undefined, '0:3'),
  set('fontSize', 14, '0:3'),
  set('listSpacing', 4, '0:3'),
  set('paragraphSpacing', 6, '0:3'),
  set('paragraphIndent', 2, '0:3'),
  get('listSpacing', '0:3'),
  get('paragraphSpacing', '0:3'),
  get('paragraphIndent', '0:3')
)

// Mixed style runs: getters read `mixed`, ranges and segments read each character's style.
addWith(
  interFaces,
  textNode({
    name: 'Copy',
    text: 'Hello world',
    styleRuns: [
      { start: 0, length: 5, style: { fontWeight: 700, fontSize: 20, fontFamily: 'Inter', fontStyle: 'Bold' } },
      { start: 6, length: 5, style: { fontSize: 12 } }
    ]
  }),
  get('characters', '0:3'),
  get('fontSize', '0:3'),
  get('fontWeight', '0:3'),
  get('fontName', '0:3'),
  get('textCase', '0:3'),
  get('lineHeight', '0:3'),
  get('letterSpacing', '0:3'),
  get('fills', '0:3'),
  get('textStyleId', '0:3'),
  get('hyperlink', '0:3'),
  get('openTypeFeatures', '0:3'),
  get('hasMissingFont', '0:3'),
  rangeOp('0:3', 'getRangeFontSize', [0, 11]),
  rangeOp('0:3', 'getRangeFontSize', [0, 5]),
  rangeOp('0:3', 'getRangeFontWeight', [0, 11]),
  rangeOp('0:3', 'getRangeFontWeight', [0, 5]),
  rangeOp('0:3', 'getRangeFontName', [0, 11]),
  rangeOp('0:3', 'getRangeFontName', [0, 5]),
  rangeOp('0:3', 'getRangeLetterSpacing', [0, 11]),
  rangeOp('0:3', 'getRangeLineHeight', [0, 5]),
  rangeOp('0:3', 'getRangeTextDecoration', [0, 11]),
  rangeOp('0:3', 'getRangeTextCase', [0, 11]),
  rangeOp('0:3', 'getRangeFills', [0, 11]),
  rangeOp('0:3', 'getRangeHyperlink', [0, 11]),
  rangeOp('0:3', 'getRangeTextStyleId', [0, 11]),
  rangeOp('0:3', 'getRangeFillStyleId', [0, 11]),
  rangeOp('0:3', 'getRangeOpenTypeFeatures', [0, 11]),
  rangeOp('0:3', 'getRangeTextDecorationStyle', [0, 11]),
  rangeOp('0:3', 'getRangeTextDecorationColor', [0, 11]),
  rangeOp('0:3', 'getRangeTextDecorationOffset', [0, 11]),
  rangeOp('0:3', 'getRangeTextDecorationThickness', [0, 11]),
  rangeOp('0:3', 'getRangeTextDecorationSkipInk', [0, 11]),
  rangeOp('0:3', 'getRangeAllFontNames', [0, 11]),
  rangeOp('0:3', 'getStyledTextSegments', [['fontSize', 'fontName', 'fontWeight', 'fontStyle', 'letterSpacing', 'lineHeight', 'fills', 'textDecoration', 'textDecorationStyle', 'textCase', 'hyperlink', 'textStyleId', 'fillStyleId', 'openTypeFeatures', 'boundVariables', 'textStyleOverrides', 'listOptions', 'indentation', 'paragraphSpacing', 'listSpacing', 'paragraphIndent', 'textWrapStyle'], 0, 11]),
  rangeOp('0:3', 'getStyledTextSegments', [['fontSize']]),
  rangeOp('0:3', 'getStyledTextSegments', [['fontSize'], 0, 5]),
  rangeOp('0:3', 'getStyledTextSegments', [['fontSize'], 0]),
  rangeOp('0:3', 'getStyledTextSegments', [['bogus']]),
  rangeOp('0:3', 'getStyledTextSegments', [['fontSize'], 0, 0]),
  rangeOp('0:3', 'getStyledTextSegments', [['fontSize'], -1, 2]),
  rangeOp('0:3', 'getStyledTextSegments', [['fontSize'], 0, 99]),
  set('fontSize', 16, '0:3'),
  get('fontSize', '0:3'),
  get('fontWeight', '0:3'),
  rangeOp('0:3', 'getStyledTextSegments', [['fontSize', 'fontWeight', 'fontName'], 0, 11])
)

// Paragraph range methods on a multiline text.
addWith(
  interFaces,
  textNode({
    name: 'Paras',
    text: 'One\nTwo\nThree',
    width: 200,
    height: 60,
    textParagraphs: [{ listType: 'ORDERED', indentation: 2 }, { listType: 'NONE', indentation: 0, paragraphSpacing: 4 }]
  }),
  rangeOp('0:3', 'getRangeListOptions', [0, 3]),
  rangeOp('0:3', 'getRangeListOptions', [0, 13]),
  rangeOp('0:3', 'getRangeListOptions', [4, 7]),
  rangeOp('0:3', 'getRangeIndentation', [0, 13]),
  rangeOp('0:3', 'getRangeParagraphSpacing', [0, 13]),
  rangeOp('0:3', 'getRangeListSpacing', [0, 13]),
  rangeOp('0:3', 'getRangeParagraphIndent', [0, 13]),
  get('listSpacing', '0:3'),
  get('paragraphSpacing', '0:3'),
  get('paragraphIndent', '0:3'),
  rangeOp('0:3', 'setRangeListOptions', [0, 3, { type: 'UNORDERED' }]),
  rangeOp('0:3', 'setRangeListOptions', [4, 7, { type: 'NONE' }]),
  rangeOp('0:3', 'setRangeListOptions', [0, 3]),
  rangeOp('0:3', 'setRangeListOptions', [0, 3, null]),
  rangeOp('0:3', 'setRangeListOptions', [0, 3, 5]),
  rangeOp('0:3', 'setRangeListOptions', [0, 3, { type: 5 }]),
  rangeOp('0:3', 'setRangeListOptions', [0, 3, { type: 'BOGUS' }]),
  rangeOp('0:3', 'getRangeListOptions', [0, 13]),
  rangeOp('0:3', 'setRangeIndentation', [0, 3, 1]),
  rangeOp('0:3', 'setRangeIndentation', [0, 3, 5]),
  rangeOp('0:3', 'setRangeIndentation', [0, 3, 6]),
  rangeOp('0:3', 'setRangeIndentation', [0, 3, -1]),
  rangeOp('0:3', 'setRangeIndentation', [0, 3, 1.5]),
  rangeOp('0:3', 'setRangeIndentation', [0, 3, '1']),
  rangeOp('0:3', 'getRangeIndentation', [0, 13]),
  rangeOp('0:3', 'setRangeParagraphSpacing', [0, 3, 2]),
  rangeOp('0:3', 'setRangeParagraphSpacing', [0, 3, 3.5]),
  rangeOp('0:3', 'setRangeParagraphSpacing', [4, 7, 0]),
  rangeOp('0:3', 'setRangeParagraphSpacing', [0, 3, -1]),
  rangeOp('0:3', 'setRangeParagraphSpacing', [0, 3, { $num: 'NaN' }]),
  rangeOp('0:3', 'setRangeParagraphSpacing', [0, 3, 'x']),
  rangeOp('0:3', 'setRangeParagraphSpacing', [0, 3]),
  rangeOp('0:3', 'setRangeListSpacing', [0, 3, 1]),
  rangeOp('0:3', 'setRangeParagraphIndent', [4, 7, 2]),
  rangeOp('0:3', 'getRangeParagraphSpacing', [0, 13]),
  rangeOp('0:3', 'getRangeListSpacing', [0, 13]),
  rangeOp('0:3', 'getRangeParagraphIndent', [0, 13]),
  rangeOp('0:3', 'getStyledTextSegments', [['listOptions', 'indentation', 'paragraphSpacing', 'listSpacing', 'paragraphIndent'], 0, 13]),
  get('listSpacing', '0:3'),
  get('paragraphSpacing', '0:3'),
  get('paragraphIndent', '0:3'),
  rangeOp('0:3', 'getRangeParagraphSpacing', [0, 0]),
  rangeOp('0:3', 'setRangeParagraphSpacing', [-1, 2, 1]),
  rangeOp('0:3', 'setRangeParagraphSpacing', [0, 99, 1]),
  rangeOp('0:3', 'setRangeListOptions', [2, 2, { type: 'NONE' }])
)

// Character range setters and getters with loaded fonts (valid, invalid and errors).
addWith(
  interFaces,
  textNode({ name: 'Range', text: 'Hello\nWorld', width: 200, height: 60 }),
  rangeOp('0:3', 'setRangeFontSize', [0, 5, 20]),
  get('fontSize', '0:3'),
  rangeOp('0:3', 'getRangeFontSize', [0, 5]),
  rangeOp('0:3', 'getRangeFontSize', [0, 11]),
  rangeOp('0:3', 'setRangeFontSize', [0, 5, 1]),
  rangeOp('0:3', 'setRangeFontSize', [0, 5, 0]),
  rangeOp('0:3', 'setRangeFontSize', [0, 5, -1]),
  rangeOp('0:3', 'setRangeFontSize', [0, 5, 'x']),
  rangeOp('0:3', 'setRangeFontSize', [0, 5, { $num: 'NaN' }]),
  rangeOp('0:3', 'setRangeFontSize', [0, 5]),
  rangeOp('0:3', 'setRangeFontSize', [2, 2, 12]),
  rangeOp('0:3', 'setRangeFontSize', [-1, 2, 12]),
  rangeOp('0:3', 'setRangeFontSize', [0, 99, 12]),
  rangeOp('0:3', 'setRangeFontSize', [5, 2, 12]),
  rangeOp('0:3', 'setRangeFontSize', [0, 5, 20]),
  rangeOp('0:3', 'setRangeFontName', [0, 5, { family: 'Inter', style: 'Bold' }]),
  rangeOp('0:3', 'getRangeFontName', [0, 5]),
  rangeOp('0:3', 'getRangeFontWeight', [0, 5]),
  get('fontWeight', '0:3'),
  rangeOp('0:3', 'setRangeFontName', [6, 11, { family: 'Inter', variationSettings: { wght: 600 } }]),
  rangeOp('0:3', 'getRangeFontName', [6, 11]),
  rangeOp('0:3', 'setRangeFontName', [0, 5, null]),
  rangeOp('0:3', 'setRangeFontName', [0, 5, 5]),
  rangeOp('0:3', 'setRangeFontName', [0, 5, {}]),
  rangeOp('0:3', 'setRangeFontName', [0, 5, { family: 5 }]),
  rangeOp('0:3', 'setRangeFontName', [0, 5, { family: 'Inter', style: 5 }]),
  rangeOp('0:3', 'setRangeFontName', [0, 5, { family: 'Inter', variationSettings: [] }]),
  rangeOp('0:3', 'setRangeFontName', [0, 5, { family: 'Inter', variationSettings: { wght: 'x' } }]),
  rangeOp('0:3', 'setRangeFontName', [0, 5, { family: 'Inter', variationSettings: { zz: 1 } }]),
  rangeOp('0:3', 'setRangeFontName', [0, 5, { family: 'Nope', style: 'Regular' }]),
  rangeOp('0:3', 'setRangeLetterSpacing', [0, 5, { unit: 'PIXELS', value: 2 }]),
  rangeOp('0:3', 'setRangeLetterSpacing', [0, 5, { unit: 'PERCENT', value: 10 }]),
  rangeOp('0:3', 'getRangeLetterSpacing', [0, 5]),
  rangeOp('0:3', 'setRangeLetterSpacing', [0, 5, 2]),
  rangeOp('0:3', 'setRangeLetterSpacing', [0, 5, null]),
  rangeOp('0:3', 'setRangeLetterSpacing', [0, 5, 'x']),
  rangeOp('0:3', 'setRangeLetterSpacing', [0, 5, []]),
  rangeOp('0:3', 'setRangeLetterSpacing', [0, 5, { unit: 'AUTO' }]),
  rangeOp('0:3', 'setRangeLetterSpacing', [0, 5, { unit: 'EM', value: 1 }]),
  rangeOp('0:3', 'setRangeLetterSpacing', [0, 5, { unit: 'PIXELS' }]),
  rangeOp('0:3', 'setRangeLetterSpacing', [0, 5, { unit: 'PIXELS', value: 'x' }]),
  rangeOp('0:3', 'setRangeLineHeight', [0, 5, { unit: 'PIXELS', value: 20 }]),
  rangeOp('0:3', 'setRangeLineHeight', [0, 5, { unit: 'PERCENT', value: 120 }]),
  rangeOp('0:3', 'setRangeLineHeight', [0, 5, { unit: 'AUTO' }]),
  rangeOp('0:3', 'getRangeLineHeight', [0, 5]),
  rangeOp('0:3', 'setRangeLineHeight', [0, 5, 20]),
  rangeOp('0:3', 'setRangeLineHeight', [0, 5, 'x']),
  rangeOp('0:3', 'setRangeLineHeight', [0, 5, []]),
  rangeOp('0:3', 'setRangeLineHeight', [0, 5, { unit: 'EM', value: 1 }]),
  rangeOp('0:3', 'setRangeLineHeight', [0, 5, { unit: 'PIXELS' }]),
  rangeOp('0:3', 'setRangeLineHeight', [0, 5, { unit: 'PERCENT', value: 'x' }]),
  rangeOp('0:3', 'setRangeTextDecoration', [0, 5, 'UNDERLINE']),
  rangeOp('0:3', 'setRangeTextDecoration', [6, 11, 'STRIKETHROUGH']),
  rangeOp('0:3', 'getRangeTextDecoration', [0, 5]),
  rangeOp('0:3', 'getRangeTextDecoration', [6, 11]),
  rangeOp('0:3', 'setRangeTextDecoration', [0, 5, 'NONE']),
  rangeOp('0:3', 'setRangeTextDecoration', [0, 5, 'BOGUS']),
  rangeOp('0:3', 'setRangeTextDecoration', [0, 5, null]),
  rangeOp('0:3', 'setRangeTextDecorationStyle', [0, 5, 'SOLID']),
  rangeOp('0:3', 'setRangeTextDecorationStyle', [0, 5, 'DOTTED']),
  rangeOp('0:3', 'setRangeTextDecorationStyle', [0, 5, 'WAVY']),
  rangeOp('0:3', 'setRangeTextDecorationStyle', [0, 5, 'BOGUS']),
  rangeOp('0:3', 'setRangeTextDecorationStyle', [6, 11, 'SOLID']),
  rangeOp('0:3', 'getRangeTextDecorationStyle', [0, 5]),
  rangeOp('0:3', 'getRangeTextDecorationStyle', [6, 11]),
  rangeOp('0:3', 'setRangeTextDecorationOffset', [0, 5, { unit: 'PIXELS', value: 3 }]),
  rangeOp('0:3', 'setRangeTextDecorationOffset', [0, 5, { unit: 'PERCENT', value: 20 }]),
  rangeOp('0:3', 'setRangeTextDecorationOffset', [0, 5, { unit: 'AUTO' }]),
  rangeOp('0:3', 'setRangeTextDecorationOffset', [0, 5, 'x']),
  rangeOp('0:3', 'setRangeTextDecorationOffset', [6, 11, { unit: 'PIXELS', value: 3 }]),
  rangeOp('0:3', 'getRangeTextDecorationOffset', [0, 5]),
  rangeOp('0:3', 'setRangeTextDecorationThickness', [0, 5, { unit: 'PIXELS', value: 2 }]),
  rangeOp('0:3', 'setRangeTextDecorationThickness', [0, 5, { unit: 'PERCENT', value: 10 }]),
  rangeOp('0:3', 'setRangeTextDecorationThickness', [0, 5, { unit: 'AUTO' }]),
  rangeOp('0:3', 'setRangeTextDecorationThickness', [6, 11, { unit: 'PIXELS', value: 2 }]),
  rangeOp('0:3', 'getRangeTextDecorationThickness', [0, 5]),
  rangeOp('0:3', 'setRangeTextDecorationSkipInk', [0, 5, true]),
  rangeOp('0:3', 'setRangeTextDecorationSkipInk', [0, 5, false]),
  rangeOp('0:3', 'setRangeTextDecorationSkipInk', [0, 5, 'x']),
  rangeOp('0:3', 'setRangeTextDecorationSkipInk', [6, 11, true]),
  rangeOp('0:3', 'getRangeTextDecorationSkipInk', [0, 5]),
  rangeOp('0:3', 'setRangeTextDecorationColor', [0, 5, { value: 'AUTO' }]),
  rangeOp('0:3', 'setRangeTextDecorationColor', [0, 5, { value: solidPaint(0, 1, 0) }]),
  rangeOp('0:3', 'getRangeTextDecorationColor', [0, 5]),
  rangeOp('0:3', 'setRangeTextDecorationColor', [0, 5, null]),
  rangeOp('0:3', 'setRangeTextDecorationColor', [0, 5, []]),
  rangeOp('0:3', 'setRangeTextDecorationColor', [0, 5, { value: { type: 'GRADIENT_LINEAR' } }]),
  rangeOp('0:3', 'setRangeTextDecorationColor', [0, 5, { value: { type: 'SOLID', color: { r: 1, g: 0, b: 0, extra: 1 } } }]),
  rangeOp('0:3', 'setRangeTextDecorationColor', [6, 11, { value: 'AUTO' }]),
  rangeOp('0:3', 'setRangeTextCase', [0, 5, 'UPPER']),
  rangeOp('0:3', 'setRangeTextCase', [6, 11, 'LOWER']),
  rangeOp('0:3', 'setRangeTextCase', [0, 5, 'TITLE']),
  rangeOp('0:3', 'setRangeTextCase', [0, 5, 'ORIGINAL']),
  rangeOp('0:3', 'setRangeTextCase', [0, 5, 'SMALL_CAPS']),
  rangeOp('0:3', 'setRangeTextCase', [0, 5, 'SMALL_CAPS_FORCED']),
  rangeOp('0:3', 'setRangeTextCase', [0, 5, 'BOGUS']),
  rangeOp('0:3', 'setRangeTextCase', [0, 5, null]),
  rangeOp('0:3', 'getRangeTextCase', [0, 5]),
  rangeOp('0:3', 'setRangeFills', [0, 5, [solidPaint(1, 0, 0)]]),
  rangeOp('0:3', 'setRangeFills', [0, 5, []]),
  rangeOp('0:3', 'getRangeFills', [0, 5]),
  rangeOp('0:3', 'setRangeFills', [0, 5, 5]),
  rangeOp('0:3', 'setRangeFills', [0, 5, [{ type: 'BOGUS' }]]),
  rangeOp('0:3', 'setRangeFills', [0, 5, [{ type: 'SOLID', color: 5 }]]),
  rangeOp('0:3', 'setRangeFills', [0, 5, [{ type: 'SOLID', color: { r: 2, g: 0, b: 0 } }]]),
  rangeOp('0:3', 'setRangeHyperlink', [0, 5, { type: 'URL', value: 'https://example.com' }]),
  rangeOp('0:3', 'getRangeHyperlink', [0, 5]),
  rangeOp('0:3', 'setRangeHyperlink', [0, 5, { type: 'URL', value: '' }]),
  rangeOp('0:3', 'setRangeHyperlink', [0, 5, { type: 'URL', value: 'nope' }]),
  rangeOp('0:3', 'setRangeHyperlink', [0, 5, { type: 'NODE', value: '0:2' }]),
  rangeOp('0:3', 'setRangeHyperlink', [0, 5, { type: 'NODE', value: '9:9' }]),
  rangeOp('0:3', 'setRangeHyperlink', [0, 5, { type: 'X', value: 'x' }]),
  rangeOp('0:3', 'setRangeHyperlink', [0, 5, { type: 'URL', value: 5 }]),
  rangeOp('0:3', 'setRangeHyperlink', [0, 5, null]),
  rangeOp('0:3', 'setRangeTextStyleId', [0, 5, 'S:1']),
  rangeOp('0:3', 'getRangeTextStyleId', [0, 5]),
  rangeOp('0:3', 'setRangeTextStyleId', [0, 5, '']),
  rangeOp('0:3', 'setRangeTextStyleId', [0, 5, 5]),
  rangeOp('0:3', 'setRangeTextStyleIdAsync', [0, 5, 'S:2']),
  rangeOp('0:3', 'setRangeFillStyleId', [0, 5, 'F:1']),
  rangeOp('0:3', 'getRangeFillStyleId', [0, 5]),
  rangeOp('0:3', 'setRangeFillStyleIdAsync', [0, 5, '']),
  rangeOp('0:3', 'setRangeFillStyleId', [0, 5, null]),
  rangeOp('0:3', 'getRangeFontSize', [0, 0]),
  rangeOp('0:3', 'getRangeFontSize', [-1, 2]),
  rangeOp('0:3', 'getRangeFontSize', [0, 99]),
  rangeOp('0:3', 'getRangeFontSize', [5, 2]),
  rangeOp('0:3', 'getRangeAllFontNames', [0, 11]),
  rangeOp('0:3', 'getStyledTextSegments', [['fontName', 'fontSize', 'fontWeight', 'textDecoration', 'textDecorationStyle', 'textDecorationColor', 'textDecorationOffset', 'textDecorationThickness', 'textDecorationSkipInk', 'textCase', 'letterSpacing', 'lineHeight', 'fills', 'hyperlink', 'textStyleId', 'fillStyleId'], 0, 11])
)

// insertCharacters and deleteCharacters with loaded fonts, including off-type characters.
addWith(
  regular,
  textNode({ name: 'Edit', text: 'Hello world', width: 200, height: 28 }),
  rangeOp('0:3', 'setRangeFontSize', [0, 5, 20]),
  get('fontSize', '0:3'),
  call('insertCharacters', [0, 'Hi '], '0:3'),
  get('characters', '0:3'),
  get('fontSize', '0:3'),
  call('insertCharacters', [14, '!', 'AFTER'], '0:3'),
  get('characters', '0:3'),
  call('insertCharacters', [2, 'x', 'BEFORE'], '0:3'),
  get('characters', '0:3'),
  call('insertCharacters', [0, 5], '0:3'),
  get('characters', '0:3'),
  get('fontSize', '0:3'),
  call('insertCharacters', [0, true], '0:3'),
  call('insertCharacters', [0, {}], '0:3'),
  call('insertCharacters', [0, ['a', 'b']], '0:3'),
  get('characters', '0:3'),
  call('insertCharacters', [0], '0:3'),
  call('insertCharacters', [0, null], '0:3'),
  call('deleteCharacters', [0, 2], '0:3'),
  get('characters', '0:3'),
  call('deleteCharacters', [0, 0], '0:3'),
  call('deleteCharacters', [2, 2], '0:3'),
  call('deleteCharacters', [2, 1], '0:3'),
  call('deleteCharacters', [-1, 1], '0:3'),
  call('deleteCharacters', [0, 999], '0:3'),
  call('deleteCharacters', [0], '0:3'),
  get('characters', '0:3'),
  rangeOp('0:3', 'getStyledTextSegments', [['fontSize'], 0, 20])
)
addWith(
  regular,
  textNode({
    name: 'ParaEdit',
    text: 'A\nB',
    width: 80,
    height: 40,
    textParagraphs: [{ listType: 'ORDERED', indentation: 1 }]
  }),
  call('insertCharacters', [0, 'Z'], '0:3'),
  get('characters', '0:3'),
  call('insertCharacters', [0, 5], '0:3'),
  call('insertCharacters', [0, null], '0:3'),
  set('characters', null, '0:3'),
  set('characters', 42, '0:3'),
  set('characters', true, '0:3'),
  set('characters', {}, '0:3')
)
addWith(
  regular,
  call('createText'),
  call('insertCharacters', [0, 5], '0:3'),
  get('characters', '0:3'),
  call('insertCharacters', [0, { a: 1 }], '0:3'),
  get('characters', '0:3'),
  call('insertCharacters', [0, true], '0:3'),
  get('characters', '0:3'),
  call('insertCharacters', [0], '0:3'),
  call('insertCharacters', [0, null], '0:3'),
  set('characters', 42, '0:3'),
  set('characters', null, '0:3'),
  set('characters', undefined, '0:3'),
  set('characters', true, '0:3'),
  set('characters', {}, '0:3')
)

// Text inside an instance: edits record overrides and measure with loaded fonts.
addWith(
  interFaces,
  node('COMPONENT', P, { name: 'Comp', width: 120, height: 40 }),
  node('TEXT', '0:3', { name: 'Label', text: 'Hi', width: 80, height: 16, fontFamily: 'Inter', fontWeight: 400, italic: false, fontStyle: null, fontSize: 14, textAutoResize: 'NONE' }),
  call('createInstance', [], '0:3'),
  get('children', '0:5'),
  set('characters', 'Instance text', '0:6'),
  get('characters', '0:6'),
  set('fontSize', 18, '0:6'),
  rangeOp('0:6', 'setRangeFontSize', [0, 4, 20]),
  rangeOp('0:6', 'setRangeFills', [0, 4, [solidPaint(1, 0, 0)]]),
  rangeOp('0:6', 'setRangeHyperlink', [0, 4, { type: 'URL', value: 'https://x' }]),
  rangeOp('0:6', 'setRangeTextDecoration', [0, 4, 'UNDERLINE']),
  rangeOp('0:6', 'setRangeTextDecorationColor', [0, 4, { value: 'AUTO' }]),
  rangeOp('0:6', 'setRangeTextStyleId', [0, 4, 'S:style']),
  rangeOp('0:6', 'setRangeListOptions', [0, 4, { type: 'UNORDERED' }]),
  get('fontSize', '0:6'),
  rangeOp('0:6', 'getRangeFontSize', [0, 4]),
  rangeOp('0:6', 'getRangeFills', [0, 4]),
  rangeOp('0:6', 'getRangeHyperlink', [0, 4]),
  rangeOp('0:6', 'getRangeTextDecorationColor', [0, 4]),
  rangeOp('0:6', 'getRangeTextStyleId', [0, 4]),
  get('overrides', '0:5')
)
// A read-only library layer refuses every text edit, paints and links included.
addWith(
  interFaces,
  textNode({
    name: 'Readonly',
    text: 'Locked',
    textDecoration: 'UNDERLINE',
    librarySource: {
      identity: { libraryId: 'lib', assetKey: 'k', revisionId: 'r1' },
      sourceNodeId: null,
      readOnly: true
    }
  }),
  get('characters', '0:3'),
  set('characters', 'X', '0:3'),
  set('fontSize', 20, '0:3'),
  rangeOp('0:3', 'setRangeFontSize', [0, 3, 20]),
  rangeOp('0:3', 'setRangeFills', [0, 3, [solidPaint(1, 0, 0)]]),
  rangeOp('0:3', 'setRangeHyperlink', [0, 3, { type: 'URL', value: 'https://x' }]),
  rangeOp('0:3', 'setRangeTextDecorationColor', [0, 3, { value: 'AUTO' }]),
  rangeOp('0:3', 'setRangeTextStyleId', [0, 3, 'S:1']),
  rangeOp('0:3', 'setRangeListOptions', [0, 3, { type: 'UNORDERED' }]),
  rangeOp('0:3', 'setRangeIndentation', [0, 3, 1]),
  rangeOp('0:3', 'setRangeParagraphSpacing', [0, 3, 1]),
  call('insertCharacters', [0, 'X'], '0:3'),
  call('deleteCharacters', [0, 1], '0:3'),
  get('characters', '0:3')
)
// A face not loaded throws the unloaded-font error after the setter's own checks.
addWith(
  regular,
  textNode({ name: 'Unloaded', text: 'Face' }),
  set('fontName', { family: 'Inter', style: 'Bold' }, '0:3'),
  set('fontWeight', 700, '0:3'),
  rangeOp('0:3', 'setRangeFontName', [0, 4, { family: 'Inter', style: 'Bold' }]),
  rangeOp('0:3', 'setRangeFontSize', [0, 4, 20]),
  get('characters', '0:3'),
  loadFont('Bold'),
  set('fontName', { family: 'Inter', style: 'Bold' }, '0:3'),
  get('fontName', '0:3'),
  rangeOp('0:3', 'setRangeFontName', [0, 4, { family: 'Inter', style: 'Bold' }]),
  rangeOp('0:3', 'getRangeFontName', [0, 4])
)

// Font style variable binding on the whole text and on a range.
addWith(
  interFaces,
  { op: 'createCollection', name: 'StyleVars' },
  { op: 'createVariable', name: 'size', type: 'FLOAT', collectionId: '0:3', value: 18 },
  { op: 'createVariable', name: 'styleVar', type: 'STRING', collectionId: '0:3', value: 'Bold' },
  { op: 'createVariable', name: 'familyVar', type: 'STRING', collectionId: '0:3', value: 'Inter' },
  { op: 'createVariable', name: 'spacing', type: 'FLOAT', collectionId: '0:3', value: 2 },
  textNode({ name: 'Bind', text: 'Hello' }),
  call('setBoundVariable', ['fontStyle', '0:6'], '0:9'),
  get('fontName', '0:9'),
  get('fontWeight', '0:9'),
  get('boundVariables', '0:9'),
  rangeOp('0:9', 'getRangeFontName', [0, 5]),
  rangeOp('0:9', 'getStyledTextSegments', [['fontStyle', 'fontWeight', 'fontName', 'boundVariables'], 0, 5]),
  call('setBoundVariable', ['fontSize', '0:5'], '0:9'),
  get('fontSize', '0:9'),
  call('setBoundVariable', ['fontFamily', '0:7'], '0:9'),
  get('fontName', '0:9'),
  get('boundVariables', '0:9'),
  call('setBoundVariable', ['letterSpacing', '0:8'], '0:9'),
  get('letterSpacing', '0:9'),
  call('setBoundVariable', ['lineHeight', '0:8'], '0:9'),
  get('lineHeight', '0:9'),
  call('setBoundVariable', ['fontStyle', null], '0:9'),
  get('boundVariables', '0:9'),
  get('fontName', '0:9'),
  call('setBoundVariable', ['fontStyle', '9:9'], '0:9'),
  call('setBoundVariable', ['fontStyle', '0:5'], '0:9')
)
addWith(
  interFaces,
  { op: 'createCollection', name: 'SV' },
  { op: 'createVariable', name: 'size', type: 'FLOAT', collectionId: '0:3', value: 18 },
  { op: 'createVariable', name: 'styleVar', type: 'STRING', collectionId: '0:3', value: 'Bold' },
  { op: 'createVariable', name: 'familyVar', type: 'STRING', collectionId: '0:3', value: 'Inter' },
  { op: 'createVariable', name: 'spacing', type: 'FLOAT', collectionId: '0:3', value: 2 },
  textNode({ name: 'RangeBind', text: 'Hello\nWorld', width: 160, height: 40 }),
  rangeOp('0:9', 'getRangeBoundVariable', [0, 5, 'fontStyle']),
  rangeOp('0:9', 'getRangeBoundVariable', [0, 5, 'bogus']),
  rangeOp('0:9', 'setRangeBoundVariable', [0, 5, 'fontStyle', { id: '0:6' }]),
  rangeOp('0:9', 'getRangeFontName', [0, 5]),
  rangeOp('0:9', 'getRangeFontWeight', [0, 5]),
  rangeOp('0:9', 'getStyledTextSegments', [['fontStyle', 'fontWeight', 'fontName', 'boundVariables'], 0, 5]),
  rangeOp('0:9', 'getRangeBoundVariable', [0, 5, 'fontStyle']),
  rangeOp('0:9', 'setRangeBoundVariable', [0, 2, 'fontSize', { id: '0:5' }]),
  rangeOp('0:9', 'getRangeFontSize', [0, 2]),
  rangeOp('0:9', 'getRangeFontSize', [0, 5]),
  rangeOp('0:9', 'getRangeBoundVariable', [0, 5, 'fontSize']),
  rangeOp('0:9', 'getRangeBoundVariable', [0, 2, 'fontSize']),
  rangeOp('0:9', 'setRangeBoundVariable', [0, 5, 'fontStyle', { id: '0:5' }]),
  rangeOp('0:9', 'setRangeBoundVariable', [0, 5, 'fontSize', { id: '0:6' }]),
  rangeOp('0:9', 'setRangeBoundVariable', [0, 5, 'fontSize', { id: '9:9' }]),
  rangeOp('0:9', 'setRangeBoundVariable', [0, 5, 'bogus', { id: '0:5' }]),
  rangeOp('0:9', 'setRangeBoundVariable', [0, 5, 'paragraphSpacing', { id: '0:8' }]),
  rangeOp('0:9', 'getRangeParagraphSpacing', [0, 5]),
  get('paragraphSpacing', '0:9'),
  rangeOp('0:9', 'getRangeBoundVariable', [0, 5, 'paragraphSpacing']),
  rangeOp('0:9', 'getRangeBoundVariable', [0, 11, 'paragraphSpacing']),
  rangeOp('0:9', 'setRangeBoundVariable', [0, 5, 'fontFamily', { id: '0:7' }]),
  rangeOp('0:9', 'getRangeFontName', [0, 5]),
  rangeOp('0:9', 'setRangeBoundVariable', [0, 5, 'fontStyle', null]),
  rangeOp('0:9', 'getRangeBoundVariable', [0, 5, 'fontStyle']),
  rangeOp('0:9', 'getStyledTextSegments', [['fontStyle', 'fontWeight', 'fontName', 'boundVariables'], 0, 5]),
  rangeOp('0:9', 'setRangeBoundVariable', [0, 5, 'letterSpacing', { id: '0:8' }]),
  get('letterSpacing', '0:9'),
  rangeOp('0:9', 'setRangeBoundVariable', [0, 5, 'lineHeight', { id: '0:8' }]),
  get('lineHeight', '0:9'),
  rangeOp('0:9', 'setRangeBoundVariable', [0, 5, 'paragraphIndent', { id: '0:8' }]),
  rangeOp('0:9', 'getRangeParagraphIndent', [0, 5])
)

// Auto-resizing text re-measures on the three range setters that write through editNode.
addWith(
  interFaces,
  call('createText'),
  set('characters', 'Auto range text', '0:3'),
  get('width', '0:3'),
  get('height', '0:3'),
  rangeOp('0:3', 'setRangeTextDecoration', [0, 4, 'UNDERLINE']),
  rangeOp('0:3', 'setRangeFills', [0, 4, [solidPaint(1, 0, 0)]]),
  get('width', '0:3'),
  get('height', '0:3'),
  rangeOp('0:3', 'setRangeTextDecorationColor', [0, 4, { value: solidPaint(0, 1, 0) }]),
  rangeOp('0:3', 'setRangeHyperlink', [0, 4, { type: 'URL', value: 'https://x' }]),
  get('width', '0:3'),
  get('height', '0:3'),
  set('textAutoResize', 'HEIGHT', '0:3'),
  call('resize', [30, 10], '0:3'),
  get('width', '0:3'),
  get('height', '0:3'),
  rangeOp('0:3', 'setRangeFills', [4, 9, [solidPaint(0, 0, 1)]]),
  get('width', '0:3'),
  get('height', '0:3'),
  rangeOp('0:3', 'setRangeHyperlink', [4, 9, { type: 'URL', value: 'https://y' }]),
  get('height', '0:3'),
  rangeOp('0:3', 'setRangeTextDecoration', [4, 9, 'UNDERLINE']),
  rangeOp('0:3', 'setRangeTextDecorationColor', [4, 11, { value: 'AUTO' }]),
  get('width', '0:3'),
  get('height', '0:3'),
  rangeOp('0:3', 'getRangeFills', [0, 4])
)

// Lane WEB29: a non-number `fontWeight` is refused by the driver's field check (ADR-029), as
// the typed Rust node refuses it; no weight is invented.
scripts.push([
  ...START,
  ...regular,
  node('TEXT', P, { name: 'Words' }),
  set('fontWeight', 'bold', '0:3'),
  set('fontWeight', null, '0:3'),
  get('fontWeight', '0:3'),
  ...END
])

// Lane WEB29: held-out draw from gate seed 470476681. Range arguments coerce like JS
// (`getRangeFontWeight(null, 11)` reads the whole range).
scripts.push([
  ...START,
  node('TEXT', P, {
    text: 'Hello\nWorld',
    width: 150,
    height: 40,
    styleRuns: [
      { start: 0, length: 5, style: { fontSize: 20, fontWeight: 700 } },
      { start: 6, length: 5, style: { fontSize: 12, fontWeight: 400 } }
    ],
    textParagraphs: [
      { listType: 'ORDERED', indentation: 2 },
      { listType: 'NONE', indentation: 0, paragraphSpacing: 4 }
    ]
  }),
  rangeOp('0:3', 'getRangeFontSize', [0, 5]),
  rangeOp('0:3', 'getRangeFontWeight', [null, 11]),
  rangeOp('0:3', 'getRangeAllFontNames', [0, 11]),
  rangeOp('0:3', 'getStyledTextSegments', [['fontSize', 'fontWeight'], 0, 11]),
  rangeOp('0:3', 'getRangeListOptions', [0, 5]),
  rangeOp('0:3', 'getRangeIndentation', [0, 11]),
  rangeOp('0:3', 'getRangeParagraphSpacing', [0, 11]),
  rangeOp('0:3', '👨‍👩‍👧 family', [0, 11]),
  rangeOp('0:3', 'getRangeParagraphIndent', [0, 11]),
  get('paragraphSpacing', '0:3'),
  get('listSpacing', '0:3'),
  get('paragraphIndent', '0:3'),
  rangeOp('0:3', 'setRangeFontSize', [0, 5, 18]),
  rangeOp('0:3', 'setRangeListOptions', [0, 5, { type: 'UNORDERED' }]),
  rangeOp('0:3', 'setRangeIndentation', [0, 5, 1]),
  rangeOp('0:3', 'setRangeParagraphSpacing', [0, 5, 2]),
  rangeOp('0:3', 'setRangeFills', [0, 5, [solidPaint(1, 0, 0)]]),
  rangeOp('0:3', 'setRangeHyperlink', [0, 5, { type: 'URL', value: 'https://x' }]),
  rangeOp('0:3', 'getRangeHyperlink', [0, 5]),
  ...END
])

// Lane WEB29: fractional range bounds (`[null, 0.1]`) grow the character styles array in TS.
scripts.push([
  ...START,
  node('TEXT', P, {
    text: 'Hello\nWorld',
    width: 150,
    height: 40,
    styleRuns: [
      { start: 0, length: 5, style: { fontSize: 20, fontWeight: 700 } },
      { start: 6, length: 5, style: { fontSize: 12, fontWeight: 400 } }
    ],
    textParagraphs: [
      { listType: 'ORDERED', indentation: 2 },
      { listType: 'NONE', indentation: 0, paragraphSpacing: 4 }
    ]
  }),
  rangeOp('0:3', 'getRangeFontWeight', [null, 0.1]),
  rangeOp('0:3', 'getRangeFontSize', [null, 0.1]),
  rangeOp('0:3', 'getRangeFontName', [null, 0.1]),
  rangeOp('0:3', 'getRangeFontWeight', [null, 11]),
  rangeOp('0:3', 'getRangeFontWeight', [0, 5]),
  rangeOp('0:3', 'getStyledTextSegments', [['fontWeight'], null, 11]),
  rangeOp('0:3', 'getStyledTextSegments', [['fontSize'], 0, null]),
  rangeOp('0:3', 'getRangeAllFontNames', [null, 11]),
  ...END
])

const lines = scripts.map((script) =>
  JSON.stringify({ fn: 'runEditorE8Script', args: [JSON.stringify(script)] })
)
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${lines.join('\n')}\n`)
