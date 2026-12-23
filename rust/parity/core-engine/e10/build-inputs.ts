/**
 * Writes `e10/inputs.jsonl` for the E10 driver (`../e10.ts`): one
 * `{"fn":"runEditorE10Script","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts: the driver's own errors, then one group per tool this slice ports
 *    (`tools/registry/` argument checking, `tools/read/`), each reaching its branches and errors;
 * 2. generated scripts (mulberry32, seed `SEED`): random tool calls over a page of frames,
 *    groups, text and auto layout stacks.
 *
 * Scripts make plain layers (no connectors, no edited text). The output is a pure function of
 * this file.
 *
 * Usage: node --import=<tsx loader> rust/parity/core-engine/e10/build-inputs.ts
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { prng } from '../../scene-graph/core/generate.ts'

const SEED = 20261221
const GENERATED = 200
const GENERATED_LENGTH = 18

type Op = Record<string, unknown>

const ROOT = '0:1'
const P = '0:2'
const START: Op[] = [{ op: 'editorCreate' }, { op: 'toolsCreate' }]
const END: Op[] = [{ op: 'toolEvents' }, { op: 'editorEvents' }]

const node = (type: string, parent: string, overrides: Op = {}): Op => ({
  op: 'createNode',
  type,
  parent,
  overrides
})
const tool = (name: string, args?: unknown): Op =>
  args === undefined ? { op: 'toolRun', name } : { op: 'toolRun', name, args }
const solid = (r: number, g: number, b: number): Op => ({
  type: 'SOLID',
  color: { r, g, b, a: 1 },
  opacity: 1,
  visible: true
})
const shadow: Op = {
  type: 'DROP_SHADOW',
  color: { r: 0, g: 0, b: 0, a: 0.25 },
  offset: { x: 0, y: 4 },
  radius: 8,
  spread: 1,
  visible: true
}

const scripts: Op[][] = []
const add = (...ops: Op[]) => scripts.push([...START, ...ops, ...END])

/** A page of layers: ids 0:3 to 0:15. */
const WORLD: Op[] = [
  node('FRAME', P, {
    name: 'Card',
    x: 10,
    y: 20,
    width: 300,
    height: 200,
    fills: [solid(1, 1, 1)],
    strokes: [{ ...solid(0, 0, 0), weight: 2, align: 'INSIDE' }],
    effects: [shadow],
    cornerRadius: 8,
    opacity: 0.5
  }), // 0:3
  node('RECTANGLE', '0:3', {
    name: 'Hero',
    x: 5,
    y: 5,
    width: 100,
    height: 50,
    independentCorners: true,
    topLeftRadius: 4,
    topRightRadius: 0,
    bottomLeftRadius: 2,
    bottomRightRadius: 9
  }), // 0:4
  node('TEXT', '0:3', {
    name: 'Title',
    text: 'Hello',
    x: 5,
    y: 80,
    width: 60,
    height: 14,
    fontSize: 16,
    letterSpacing: { value: 2, unit: 'PIXELS' },
    textCase: 'UPPER',
    textDecoration: 'UNDERLINE',
    maxLines: 2
  }), // 0:5
  node('ELLIPSE', '0:3', { name: 'Hidden dot', visible: false, width: 10, height: 10 }), // 0:6
  node('GROUP', P, { name: 'Group', x: 400, y: 0, width: 50, height: 50 }), // 0:7
  node('RECTANGLE', '0:7', { name: 'Inner', width: 50, height: 50, rotation: 45, isMask: true }), // 0:8
  node('FRAME', P, {
    name: 'Stack',
    x: 0,
    y: 300,
    width: 120,
    height: 60,
    layoutMode: 'HORIZONTAL',
    itemSpacing: 8,
    paddingLeft: 4,
    paddingTop: 2
  }), // 0:9
  node('RECTANGLE', '0:9', { name: 'Cell', width: 20, height: 20 }), // 0:10
  node('RECTANGLE', '0:9', { name: 'cell two', width: 30, height: 20, cornerRadius: 3 }), // 0:11
  node('SECTION', P, { name: 'Section', x: 600, y: 0, width: 200, height: 200 }), // 0:12
  node('FRAME', '0:12', { name: 'In section', width: 80, height: 40 }), // 0:13
  node('TEXT', '0:13', { name: 'Caption', text: 'Cap', width: 20, height: 10 }), // 0:14
  node('LINE', P, { name: 'Rule', x: 0, y: 500, width: 80 }) // 0:15
]

// 1. The driver's own errors.
scripts.push([tool('list_pages'), ...START, tool('list_pages'), { op: 'toolsCreate' }, ...END])
scripts.push([{ op: 'toolsCreate' }, tool('list_pages'), { op: 'toolEvents' }])
scripts.push([{ op: 'editorCreate' }, { op: 'toolEvents' }, tool('list_pages'), { op: 'toolsCreate', pageId: 5 }, { op: 'toolsCreate', selection: 'x' }, { op: 'toolsCreate', viewport: 3 }, { op: 'toolsCreate', viewport: { center: { x: 1 }, zoom: 2 } }, { op: 'toolsCreate', selection: ['0:2', '9:9'], viewport: { center: { x: 1, y: 2 }, zoom: 2 } }, { op: 'toolEvents' }, tool('get_selection')])
add(
  { op: 'toolRun' },
  { op: 'toolRun', name: 5 },
  tool('nope'),
  tool('get_node', 5),
  tool('get_node', null),
  tool('get_node', 'x'),
  tool('get_node', []),
  tool('get_node', {}),
  tool('get_node', { id: '0:2', extra: 1 }),
  tool('get_node', { id: 3 }),
  tool('get_node', { id: '0:2', depth: 'x' }),
  tool('get_node', { id: '0:2', depth: '  ' }),
  tool('get_node', { id: '0:2', depth: ' 2 ' }),
  tool('get_node', { id: '0:2', depth: null }),
  tool('get_node', { id: '0:2', depth: true }),
  tool('get_node', { id: '0:2', depth: { a: 1 } }),
  tool('get_node', { id: '0:2', include_text_runs: 'yes' }),
  tool('get_node', { id: '0:2', depth: -1, include_text_runs: false }),
  tool('get_node', { id: '0:2', depth: '1e999' }),
  tool('get_node', { id: '0:2', depth: { $num: 'NaN' } }),
  tool('get_node', { id: '0:2', depth: 1, depth2: 2, include: 3 }),
  tool('find_nodes', { type: 'X' }),
  tool('find_nodes', { type: 3 }),
  tool('find_nodes', { name: 3, type: 'SECTION', other: 1 }),
  tool('find_nodes', { name: [] }),
  tool('select_nodes', {}),
  tool('select_nodes', { ids: [] }),
  tool('select_nodes', { ids: 'x' }),
  tool('select_nodes', { ids: ['0:2', 3] }),
  tool('select_nodes', { ids: ['0:2', 3, 4], x: 1 }),
  tool('get_selection', { depth: 1.5 }),
  tool('get_selection', { depth: -1 }),
  tool('get_selection', { depth: '1.5' }),
  tool('get_selection', { depth: 'a' }),
  tool('get_selection', { depth: [] }),
  tool('get_page_tree', { depth: 0 }),
  tool('get_page_tree', { depth: 'x', node_types: [], root_id: 4 }),
  tool('get_page_tree', { node_types: [1, 'FRAME'] }),
  tool('list_pages', { a: 1 }),
  tool('list_pages', 7),
  tool('switch_page', {}),
  tool('switch_page', { page: 1 }),
  tool('get_reactions', {}),
  tool('page_bounds', { a: { b: [1] } }),
  tool('get_current_page', [])
)

// 2. get_selection / select_nodes.
add(
  tool('get_selection'),
  ...WORLD,
  tool('get_selection'),
  tool('select_nodes', { ids: ['0:3', '9:9', '0:4'] }),
  tool('get_selection'),
  tool('get_selection', { depth: 0 }),
  tool('get_selection', { depth: '2' }),
  tool('get_selection', { depth: 5 }),
  tool('select_nodes', { ids: ['9:9'] }),
  tool('get_selection'),
  tool('select_nodes', { ids: ['0:2', '0:12', '0:9'] }),
  tool('get_selection', { depth: 3 }),
  { op: 'toolEvents' },
  tool('select_nodes', { ids: ['0:7'] }),
  { op: 'toolEvents' },
  tool('select_nodes', { ids: ['0:7'] }),
  tool('get_selection', { depth: 2 })
)
scripts.push([...START.slice(0, 1), node('RECTANGLE', P, {}), node('RECTANGLE', P, {}), { op: 'toolsCreate', selection: ['0:4', '0:3', '9:9'] }, tool('get_selection'), tool('select_nodes', { ids: ['0:3'] }), tool('get_selection'), ...END])

// 3. get_node.
add(
  ...WORLD,
  tool('get_node', { id: '0:3' }),
  tool('get_node', { id: '0:3', depth: 0 }),
  tool('get_node', { id: '0:3', depth: 1 }),
  tool('get_node', { id: '0:3', depth: '1' }),
  tool('get_node', { id: '0:4' }),
  tool('get_node', { id: '0:5' }),
  tool('get_node', { id: '0:5', include_text_runs: true }),
  tool('get_node', { id: '0:5', include_text_runs: false }),
  tool('get_node', { id: '0:4', include_text_runs: true }),
  tool('get_node', { id: '0:6' }),
  tool('get_node', { id: '0:7' }),
  tool('get_node', { id: '0:8' }),
  tool('get_node', { id: '0:9' }),
  tool('get_node', { id: '0:9', depth: 0 }),
  tool('get_node', { id: '0:12', depth: 2 }),
  tool('get_node', { id: '0:15' }),
  tool('get_node', { id: '0:2' }),
  tool('get_node', { id: '0:2', depth: 1 }),
  tool('get_node', { id: '0:1', depth: 1 }),
  tool('get_node', { id: '9:9' }),
  tool('get_node', { id: '' }),
  tool('get_node', { id: '0:3', depth: -1 }),
  tool('get_node', { id: '0:3', depth: 0.5 }),
  { op: 'deleteNode', id: '0:11' },
  tool('get_node', { id: '0:11' }),
  tool('get_node', { id: '0:9' })
)
// A node with bound variables, a rotation, mixed corner radii and shape details.
add(
  { op: 'createCollection', name: 'C' },
  { op: 'createVariable', name: 'gap', type: 'FLOAT', collectionId: 'VariableCollectionId:1', value: 12 },
  node('FRAME', P, { name: 'Bound', width: 40, height: 40, layoutMode: 'VERTICAL', rotation: 30, boundVariables: { itemSpacing: 'VariableID:2' } }),
  tool('get_node', { id: '0:3' }),
  node('FRAME', P, { name: 'Unknown var', boundVariables: { width: 'nope' } }),
  tool('get_node', { id: '0:4' }),
  node('RECTANGLE', P, { cornerRadius: 5, independentCorners: true, topLeftRadius: 1, topRightRadius: 1, bottomLeftRadius: 1, bottomRightRadius: 1 }),
  tool('get_node', { id: '0:5' }),
  node('RECTANGLE', P, { cornerRadius: 5, independentCorners: false, topLeftRadius: 1 }),
  tool('get_node', { id: '0:6' }),
  node('RECTANGLE', P, { booleanOperation: 'UNION', isMask: true, maskType: 'LUMINANCE' }),
  tool('get_node', { id: '0:7' }),
  node('TEXT', P, { text: 'T', lineHeight: { value: 20, unit: 'PIXELS' }, textAlignHorizontal: 'CENTER', letterSpacing: { value: 0, unit: 'PERCENT' }, fontWeight: 700, italic: true }),
  tool('get_node', { id: '0:8' }),
  node('FRAME', P, { name: 'Plain', fills: [], strokes: [] }),
  tool('get_node', { id: '0:9' })
)

// 4. find_nodes.
add(
  tool('find_nodes'),
  ...WORLD,
  tool('find_nodes'),
  tool('find_nodes', {}),
  tool('find_nodes', { name: '' }),
  tool('find_nodes', { name: 'cell' }),
  tool('find_nodes', { name: 'CELL' }),
  tool('find_nodes', { name: 'in' }),
  tool('find_nodes', { name: 'zzz' }),
  tool('find_nodes', { type: 'RECTANGLE' }),
  tool('find_nodes', { type: 'FRAME' }),
  tool('find_nodes', { type: 'TEXT', name: 'c' }),
  tool('find_nodes', { type: 'SECTION' }),
  tool('find_nodes', { type: 'GROUP' }),
  tool('find_nodes', { type: 'LINE' }),
  tool('find_nodes', { type: 'VECTOR' }),
  tool('find_nodes', { type: 'ROUNDED_RECTANGLE' }),
  { op: 'updateNode', id: '0:4', changes: { type: 'ROUNDED_RECTANGLE' } },
  tool('find_nodes', { type: 'RECTANGLE' }),
  tool('find_nodes', { type: 'ROUNDED_RECTANGLE' }),
  tool('find_nodes', { name: 'hero' })
)
add(
  node('CANVAS', ROOT, { name: 'Second' }),
  node('RECTANGLE', '0:3', { name: 'On second' }),
  tool('find_nodes', { name: 'second' }),
  tool('switch_page', { page: 'Second' }),
  tool('find_nodes', { name: 'second' }),
  node('FRAME', '0:3', { name: 'İstanbul ΣΑΣ' }),
  tool('find_nodes', { name: 'ΣΑΣ' }),
  tool('find_nodes', { name: 'İ' }),
  tool('find_nodes', { name: 'i̇' })
)

// 5. get_page_tree.
add(
  tool('get_page_tree'),
  ...WORLD,
  tool('get_page_tree'),
  tool('get_page_tree', {}),
  tool('get_page_tree', { depth: 1 }),
  tool('get_page_tree', { depth: 2 }),
  tool('get_page_tree', { depth: '2' }),
  tool('get_page_tree', { depth: 1.5 }),
  tool('get_page_tree', { node_types: ['TEXT'] }),
  tool('get_page_tree', { node_types: ['FRAME', 'LINE'], depth: 1 }),
  tool('get_page_tree', { node_types: ['NOPE'] }),
  tool('get_page_tree', { root_id: '0:3' }),
  tool('get_page_tree', { root_id: '0:3', depth: 1 }),
  tool('get_page_tree', { root_id: '0:3', node_types: ['TEXT'] }),
  tool('get_page_tree', { root_id: '0:3', node_types: ['LINE'] }),
  tool('get_page_tree', { root_id: '0:2' }),
  tool('get_page_tree', { root_id: '0:2', depth: 1 }),
  tool('get_page_tree', { root_id: '0:1', depth: 1 }),
  tool('get_page_tree', { root_id: '9:9' }),
  tool('get_page_tree', { root_id: '' }),
  tool('get_page_tree', { root_id: '0:5' }),
  tool('get_page_tree', { root_id: '0:12', depth: 2, node_types: ['TEXT', 'GROUP'] })
)

// 6. Pages.
add(
  tool('list_pages'),
  tool('get_current_page'),
  tool('page_bounds'),
  node('CANVAS', ROOT, { name: 'Second' }),
  node('CANVAS', ROOT, { name: 'Second' }),
  node('CANVAS', ROOT, { name: '0:2' }),
  tool('list_pages'),
  tool('switch_page', { page: 'Second' }),
  tool('get_current_page'),
  { op: 'toolEvents' },
  tool('switch_page', { page: 'Second' }),
  { op: 'toolEvents' },
  tool('switch_page', { page: '0:4' }),
  tool('get_current_page'),
  tool('switch_page', { page: '0:2' }),
  tool('switch_page', { page: 'Page 1' }),
  tool('switch_page', { page: 'Nope' }),
  tool('switch_page', { page: '' }),
  tool('switch_page', { page: '0:1' }),
  node('RECTANGLE', '0:2', { name: 'r' }),
  tool('switch_page', { page: '0:7' }),
  tool('switch_page', { page: '0:2' }),
  tool('list_pages'),
  { op: 'toolEvents' }
)
add(
  tool('page_bounds'),
  ...WORLD,
  tool('page_bounds'),
  { op: 'deleteNode', id: '0:3' },
  tool('page_bounds'),
  node('CANVAS', ROOT, { name: 'Empty' }),
  tool('switch_page', { page: 'Empty' }),
  tool('page_bounds'),
  tool('get_selection'),
  tool('get_page_tree'),
  tool('find_nodes', {})
)

// 7. get_reactions.
add(
  ...WORLD,
  tool('get_reactions', { id: '0:3' }),
  tool('get_reactions', { id: '9:9' }),
  tool('get_reactions', { id: '' }),
  tool('get_reactions', { id: '0:2' }),
  {
    op: 'updateNode',
    id: '0:3',
    changes: {
      reactions: [
        {
          trigger: { type: 'ON_CLICK' },
          actions: [{ type: 'NODE', destinationId: '0:12', navigation: 'NAVIGATE', transition: null, preserveScrollPosition: false }]
        }
      ]
    }
  },
  tool('get_reactions', { id: '0:3' }),
  tool('get_reactions', { id: '0:4' })
)

// 8. Structure tools.
add(
  tool('delete_node', { id: '0:3' }),
  ...WORLD,
  tool('delete_node', { id: '9:9' }),
  tool('delete_node', { id: '0:4' }),
  tool('delete_node', { id: '0:4' }),
  tool('delete_node', { id: '0:9' }),
  tool('get_page_tree'),
  tool('delete_node', { id: '0:7' }),
  tool('delete_node', { id: '' }),
  tool('delete_node', { id: '0:2' }),
  tool('get_current_page'),
  tool('delete_node', { id: '0:1' }),
  tool('list_pages')
)
add(
  ...WORLD,
  tool('clone_node', { id: '9:9' }),
  tool('clone_node', { id: '0:6' }),
  tool('clone_node', { id: '0:3' }),
  tool('clone_node', { id: '0:7' }),
  tool('clone_node', { id: '0:9' }),
  tool('clone_node', { id: '0:12' }),
  tool('clone_node', { id: '0:2' }),
  tool('get_page_tree', { depth: 2 }),
  tool('rename_node', { id: '9:9', name: 'x' }),
  tool('rename_node', { id: '0:3', name: 'Renamed' }),
  tool('rename_node', { id: '0:3', name: '' }),
  tool('rename_node', { id: '0:3', name: 'ünï 😀' }),
  tool('rename_node', { id: '0:2', name: 'Page X' }),
  tool('rename_node', { id: '0:3' }),
  tool('rename_node', { id: '0:3', name: 5 }),
  tool('find_nodes', { name: 'ren' }),
  tool('list_pages')
)
add(
  ...WORLD,
  tool('node_bounds', { id: '9:9' }),
  tool('node_bounds', { id: '0:3' }),
  tool('node_bounds', { id: '0:4' }),
  tool('node_bounds', { id: '0:6' }),
  tool('node_bounds', { id: '0:8' }),
  tool('node_bounds', { id: '0:7' }),
  tool('node_bounds', { id: '0:10' }),
  tool('node_bounds', { id: '0:2' }),
  tool('node_bounds', { id: '0:1' }),
  tool('node_move', { id: '9:9', x: 1, y: 2 }),
  tool('node_move', { id: '0:3', x: 100, y: '-5.5' }),
  tool('node_move', { id: '0:3', x: ' 7 ', y: 0 }),
  tool('node_move', { id: '0:4', x: 1 }),
  tool('node_move', { id: '0:4', x: 'a', y: 1 }),
  tool('node_move', { id: '0:8', x: 10, y: 10 }),
  tool('node_move', { id: '0:10', x: 10, y: 10 }),
  tool('node_move', { id: '0:7', x: 0, y: 0 }),
  tool('node_move', { id: '0:12', x: 1, y: 2 }),
  tool('node_bounds', { id: '0:3' }),
  tool('node_bounds', { id: '0:12' }),
  tool('node_bounds', { id: '0:13' })
)
add(
  ...WORLD,
  tool('node_resize', { id: '9:9', width: 10, height: 10 }),
  tool('node_resize', { id: '0:3', width: 50, height: 60 }),
  tool('node_resize', { id: '0:3', width: 0, height: 60 }),
  tool('node_resize', { id: '0:3', width: '80', height: ' 70 ' }),
  tool('node_resize', { id: '0:3', width: 80 }),
  tool('node_resize', { id: '0:4', width: 1, height: 1 }),
  tool('node_resize', { id: '0:5', width: 30, height: 30 }),
  tool('node_resize', { id: '0:7', width: 20, height: 20 }),
  tool('node_resize', { id: '0:9', width: 20, height: 20 }),
  tool('node_resize', { id: '0:10', width: 40, height: 40 }),
  tool('node_resize', { id: '0:12', width: 10, height: 10 }),
  tool('node_resize', { id: '0:2', width: 10, height: 10 }),
  tool('node_resize', { id: '0:15', width: 10, height: 10 }),
  tool('get_node', { id: '0:3', depth: 1 }),
  tool('get_node', { id: '0:9', depth: 1 })
)
add(
  ...WORLD,
  tool('reparent_node', { id: '9:9', parent_id: '0:3' }),
  tool('reparent_node', { id: '0:4', parent_id: '9:9' }),
  tool('reparent_node', { id: '9:9', parent_id: '8:8' }),
  tool('reparent_node', { id: '0:4', parent_id: '0:7' }),
  tool('reparent_node', { id: '0:10', parent_id: '0:3' }),
  tool('reparent_node', { id: '0:3', parent_id: '0:3' }),
  tool('reparent_node', { id: '0:3', parent_id: '0:4' }),
  tool('reparent_node', { id: '0:9', parent_id: '0:13' }),
  tool('reparent_node', { id: '0:8', parent_id: '0:2' }),
  tool('reparent_node', { id: '0:5', parent_id: '0:12' }),
  tool('reparent_node', { id: '0:5', parent_id: '0:6' }),
  tool('reparent_node', { id: '0:12', parent_id: '0:2' }),
  tool('reparent_node', { id: '0:3', parent_id: '0:1' }),
  tool('reparent_node', { id: '0:2', parent_id: '0:3' }),
  tool('reparent_node', { id: '0:11', parent_id: '0:9' }),
  tool('get_page_tree'),
  tool('reparent_node', { id: '0:4' }),
  tool('reparent_node', { parent_id: '0:4' })
)
add(
  ...WORLD,
  tool('group_nodes', { ids: ['0:3'] }),
  tool('group_nodes', { ids: ['0:3', '9:9'] }),
  tool('group_nodes', { ids: ['0:4', '0:5'] }),
  tool('group_nodes', { ids: ['0:3', '0:9', '0:15'] }),
  tool('group_nodes', { ids: ['0:10', '0:11'] }),
  tool('group_nodes', { ids: ['0:13', '0:12'] }),
  tool('group_nodes', { ids: ['0:6', '0:6'] }),
  tool('group_nodes', { ids: ['0:7', '0:8'] }),
  tool('group_nodes', { ids: ['0:2', '0:3'] }),
  tool('group_nodes', { ids: ['0:3', '0:4'] }),
  tool('get_page_tree'),
  tool('ungroup_node', { id: '9:9' }),
  tool('ungroup_node', { id: '0:7' }),
  tool('ungroup_node', { id: '0:9' }),
  tool('ungroup_node', { id: '0:6' }),
  tool('ungroup_node', { id: '0:2' }),
  tool('get_page_tree')
)
add(
  ...WORLD,
  tool('flatten_nodes', { ids: ['9:9'] }),
  tool('flatten_nodes', { ids: ['0:3', '9:9'] }),
  tool('flatten_nodes', { ids: [] }),
  tool('node_to_component', { ids: ['9:9'] }),
  tool('node_to_component', { ids: ['0:3', '9:9', '0:7'] }),
  tool('node_to_component', { ids: ['0:4'] }),
  tool('node_to_component', { ids: ['0:9'] }),
  tool('node_to_component', { ids: ['0:2'] }),
  tool('node_to_component', { ids: ['0:12', '0:12'] }),
  tool('node_to_component', { ids: [] }),
  tool('get_page_tree'),
  tool('node_to_component', { ids: ['0:16'] }),
  tool('node_to_component', { ids: ['0:6', '0:5'] })
)
add(
  ...WORLD,
  tool('node_ancestors', { id: '9:9' }),
  tool('node_ancestors', { id: '0:14' }),
  tool('node_ancestors', { id: '0:14', depth: 0 }),
  tool('node_ancestors', { id: '0:14', depth: 1 }),
  tool('node_ancestors', { id: '0:14', depth: '2' }),
  tool('node_ancestors', { id: '0:14', depth: 9 }),
  tool('node_ancestors', { id: '0:14', depth: -1 }),
  tool('node_ancestors', { id: '0:2' }),
  tool('node_ancestors', { id: '0:1' }),
  tool('node_ancestors', { id: '0:3', depth: 0.5 }),
  tool('node_children', { id: '9:9' }),
  tool('node_children', { id: '0:3' }),
  tool('node_children', { id: '0:6' }),
  tool('node_children', { id: '0:2' }),
  tool('node_children', { id: '0:1' }),
  tool('node_tree', { id: '9:9' }),
  tool('node_tree', { id: '0:3' }),
  tool('node_tree', { id: '0:3', depth: 0 }),
  tool('node_tree', { id: '0:3', depth: 1 }),
  tool('node_tree', { id: '0:2', depth: '2' }),
  tool('node_tree', { id: '0:1' }),
  tool('node_tree', { id: '0:6' }),
  tool('node_bindings', { id: '9:9' }),
  tool('node_bindings', { id: '0:3' }),
  tool('node_bindings', { id: '0:2' })
)
add(
  { op: 'createCollection', name: 'C' },
  { op: 'createVariable', name: 'gap', type: 'FLOAT', collectionId: 'VariableCollectionId:1', value: 12 },
  node('FRAME', P, { boundVariables: { itemSpacing: 'VariableID:2', width: 'VariableID:2' } }),
  tool('node_bindings', { id: '0:3' }),
  node('RECTANGLE', P, {}),
  tool('node_bindings', { id: '0:4' })
)

// 9. Generated.
const random = prng(SEED)
const pick = <T>(list: readonly T[]): T => list[Math.floor(random() * list.length)]
const int = (n: number): number => Math.floor(random() * n)
const IDS = ['0:1', '0:2', '0:3', '0:4', '0:5', '0:6', '0:7', '0:8', '0:9', '0:10', '0:11', '0:12', '0:13', '0:14', '0:15', '9:9', '']
const TYPES = ['FRAME', 'RECTANGLE', 'ROUNDED_RECTANGLE', 'ELLIPSE', 'TEXT', 'LINE', 'STAR', 'POLYGON', 'SECTION', 'GROUP', 'COMPONENT', 'INSTANCE', 'VECTOR', 'NOPE']
const NAMES = ['cell', 'Card', 'in', 'a', 'x', '', 'TITLE', 'hero']
const NUM = [0, 1, 2, 3, '2', ' 1 ', -1, 0.5, 'x', '']
function generated(): Op[] {
  const ops: Op[] = [...START, ...WORLD]
  for (let i = 0; i < GENERATED_LENGTH; i++) {
    const roll = random()
    if (roll < 0.15) ops.push(tool('get_node', { id: pick(IDS), ...(random() < 0.5 ? { depth: pick(NUM) } : {}), ...(random() < 0.3 ? { include_text_runs: random() < 0.5 } : {}) }))
    else if (roll < 0.28) ops.push(tool('find_nodes', { ...(random() < 0.6 ? { name: pick(NAMES) } : {}), ...(random() < 0.6 ? { type: pick(TYPES) } : {}) }))
    else if (roll < 0.42) ops.push(tool('get_page_tree', { ...(random() < 0.5 ? { depth: pick(NUM) } : {}), ...(random() < 0.4 ? { root_id: pick(IDS) } : {}), ...(random() < 0.4 ? { node_types: [pick(TYPES), pick(TYPES)].slice(0, 1 + int(2)) } : {}) }))
    else if (roll < 0.55) ops.push(tool('select_nodes', { ids: [pick(IDS), pick(IDS), pick(IDS)].slice(0, 1 + int(3)) }))
    else if (roll < 0.65) ops.push(tool('get_selection', random() < 0.6 ? { depth: pick(NUM) } : undefined))
    else if (roll < 0.72) ops.push(tool(pick(['list_pages', 'get_current_page', 'page_bounds'])))
    else if (roll < 0.78) ops.push(tool('get_reactions', { id: pick(IDS) }))
    else if (roll < 0.84) ops.push(tool('switch_page', { page: pick(['0:2', 'Page 1', '0:3', 'x', '0:1']) }))
    else if (roll < 0.88) {
      const name = pick(['delete_node', 'clone_node', 'rename_node', 'node_bounds', 'node_move', 'node_resize', 'node_ancestors', 'node_children', 'node_tree', 'node_bindings', 'ungroup_node'])
      const id = pick(IDS)
      const extra: Op =
        name === 'rename_node' ? { name: pick(NAMES) }
        : name === 'node_move' ? { x: pick(NUM), y: pick(NUM) }
        : name === 'node_resize' ? { width: pick(NUM), height: pick(NUM) }
        : name === 'node_ancestors' || name === 'node_tree' ? (random() < 0.5 ? { depth: pick(NUM) } : {})
        : {}
      ops.push(tool(name, { id, ...extra }))
    }
    else if (roll < 0.9) ops.push(tool(pick(['reparent_node', 'reparent_node', 'group_nodes', 'node_to_component']), pick([{ id: pick(IDS), parent_id: pick(IDS) }, { ids: [pick(IDS), pick(IDS)] }])))
    else if (roll < 0.94)
      ops.push({ op: 'updateNode', id: pick(IDS.slice(2, 15)), changes: pick([{ name: pick(NAMES) }, { visible: false }, { opacity: 0.4 }, { rotation: 15 }, { x: 33 }, { width: 70 }]) })
    else if (roll < 0.97) ops.push({ op: 'deleteNode', id: pick(IDS.slice(2, 15)) })
    else ops.push(node(pick(['FRAME', 'RECTANGLE', 'TEXT', 'ELLIPSE']), pick(IDS.slice(1, 15)), { name: pick(NAMES) }))
  }
  return [...ops, ...END]
}
for (let i = 0; i < GENERATED; i++) scripts.push(generated())


// 10. describe (lane E10b): random worlds with every kind of issue, then describe over them.
const COLORS = [
  [1, 1, 1], [1, 1, 1], [0.99, 0.99, 1], [0, 0, 0], [0.1, 0.1, 0.1], [0.5, 0.5, 0.5], [0.52, 0.5, 0.5], [0.9, 0.1, 0.1], [0.2, 0.4, 0.9]
]
const ROLE_NAMES = ['Button', 'btn-primary', 'icon-home', 'Icon', 'icon_button', 'Link', 'text-link', 'Input', 'text field', 'Search', 'Checkbox', 'Toggle', 'Switch', 'radio', 'Select', 'Dropdown', 'Slider', 'Tab', 'Tabs', 'NavBar', 'navigation', 'nav', 'Header', 'Footer', 'Sidebar', 'Modal', 'Dialog', 'Tooltip', 'Card', 'Avatar', 'Badge', 'Toast', 'Alert', 'List', 'Menu', 'Breadcrumb Home', 'Progress', 'Spinner', 'Divider', 'Separator', 'CTA', 'cta', 'x-btn', 'Primary / Button', 'a=b', ' button ', 'poster image', 'cover', 'path', 'path', 'row', 'Frame 1', 'Bild', '', 'ÍCON', 'iconx', 'btn', 'BTN ok']
const TEXTS = ['Hello', 'HELLO WORLD', 'A', 'Привет МИР', 'a long text that goes on and on and on and on and on and on and on and on and on and on', '', 'ß straße', 'ÄÖÜ', '12345', '😀 EMOJI']
const PRIMARY = ['MIN', 'CENTER', 'MAX', 'SPACE_BETWEEN', 'SPACE_AROUND']
const COUNTER = ['MIN', 'CENTER', 'MAX', 'STRETCH', 'BASELINE']
const pickFrom = <T>(rnd: () => number, list: readonly T[]): T => list[Math.floor(rnd() * list.length)]
function paintsOf(rnd: () => number, stroke: boolean): Op[] {
  const count = Math.floor(rnd() * 3)
  const list: Op[] = []
  for (let i = 0; i < count; i++) {
    const [r, g, b] = pickFrom(rnd, COLORS)
    const base: Op = { type: rnd() < 0.12 ? 'IMAGE' : 'SOLID', color: { r, g, b, a: rnd() < 0.8 ? 1 : 0.5 }, opacity: pickFrom(rnd, [1, 1, 1, 0.1, 0.5, 0.7]), visible: rnd() < 0.85 }
    if (base.type === 'IMAGE') Object.assign(base, { imageHash: 'h' + i, imageScaleMode: 'FILL' })
    list.push(stroke ? { ...base, type: 'SOLID', weight: pickFrom(rnd, [0, 1, 1, 2, 0.5, 0.125]) } : base)
  }
  return list
}
function randomWorld(rnd: () => number, count: number): { ops: Op[]; ids: string[] } {
  const ops: Op[] = []
  const ids = ['0:2']
  const containers = ['0:2']
  for (let i = 0; i < count; i++) {
    const type = pickFrom(rnd, ['FRAME', 'FRAME', 'FRAME', 'FRAME', 'RECTANGLE', 'ELLIPSE', 'TEXT', 'TEXT', 'LINE', 'GROUP', 'STAR'])
    const parent = pickFrom(rnd, containers)
    const w = pickFrom(rnd, [0, 1, 2, 20, 30, 40, 44, 48, 60, 100, 100, 160, 200, 300, 480, 33.5])
    const h = pickFrom(rnd, [0, 1, 2, 10, 24, 28, 40, 50, 64, 100, 200, 320, 70.25])
    const overrides: Op = {
      name: pickFrom(rnd, ROLE_NAMES),
      x: pickFrom(rnd, [0, 0, 8, 16, 10.5, 3]),
      y: pickFrom(rnd, [0, 0, 8, 16, 7.25]),
      width: w,
      height: h,
      fills: paintsOf(rnd, false),
      strokes: paintsOf(rnd, true),
      cornerRadius: pickFrom(rnd, [0, 0, 0, 2, 4, 8, 12, 24, 100]),
      clipsContent: rnd() < 0.3,
      opacity: pickFrom(rnd, [1, 1, 1, 0.5]),
      visible: rnd() < 0.9
    }
    if (rnd() < 0.2) overrides.effects = [{ type: pickFrom(rnd, ['DROP_SHADOW', 'INNER_SHADOW', 'LAYER_BLUR', 'BACKGROUND_BLUR', 'FOREGROUND_BLUR']), color: { r: 0, g: 0, b: 0, a: 0.25 }, offset: { x: 0, y: 4 }, radius: 8, spread: 0, visible: rnd() < 0.8, blendMode: 'NORMAL' }]
    if (rnd() < 0.55) {
      const primary = pickFrom(rnd, PRIMARY)
      Object.assign(overrides, {
        layoutMode: pickFrom(rnd, ['HORIZONTAL', 'VERTICAL']),
        itemSpacing: pickFrom(rnd, [0, 4, 8, 6, 12, 20, 24, 5]),
        paddingTop: pickFrom(rnd, [0, 0, 4, 8, 12]),
        paddingBottom: pickFrom(rnd, [0, 0, 4, 8, 12]),
        paddingLeft: pickFrom(rnd, [0, 0, 8, 16, 5]),
        paddingRight: pickFrom(rnd, [0, 0, 8, 16, 5]),
        primaryAxisAlign: primary,
        counterAxisAlign: pickFrom(rnd, COUNTER),
        primaryAxisSizing: pickFrom(rnd, ['FIXED', 'HUG']),
        counterAxisSizing: pickFrom(rnd, ['FIXED', 'HUG']),
        // Wrapped lines with space distribution are one of the Yoga-vs-taffy differences (E2).
        layoutWrap: primary.startsWith('SPACE') ? 'NO_WRAP' : pickFrom(rnd, ['NO_WRAP', 'NO_WRAP', 'WRAP']),
        counterAxisSpacing: pickFrom(rnd, [0, 8])
      })
    }
    if (rnd() < 0.3) Object.assign(overrides, { layoutGrow: pickFrom(rnd, [0, 1, 2]), layoutAlignSelf: pickFrom(rnd, ['AUTO', 'STRETCH', 'MIN']), layoutPositioning: pickFrom(rnd, ['AUTO', 'AUTO', 'ABSOLUTE']) })
    if (type === 'TEXT') {
      Object.assign(overrides, {
        text: pickFrom(rnd, TEXTS),
        fontSize: pickFrom(rnd, [10, 12, 14, 16, 18, 20, 24, 32, 40]),
        fontWeight: pickFrom(rnd, [400, 500, 600, 700, 900]),
        textAutoResize: pickFrom(rnd, ['NONE', 'WIDTH_AND_HEIGHT', 'HEIGHT', 'TRUNCATE']),
        maxLines: pickFrom(rnd, [null, 0, 1, 3])
      })
    }
    ops.push(node(type, parent, overrides))
    const id = `0:${3 + i}`
    ids.push(id)
    if (['FRAME', 'GROUP'].includes(type)) containers.push(id)
  }
  return { ops, ids }
}
const randomD = prng(SEED + 10)
for (let w = 0; w < 60; w++) {
  const { ops, ids } = randomWorld(randomD, 8 + Math.floor(randomD() * 12))
  const calls: Op[] = []
  for (const id of ids) if (randomD() < 0.6) calls.push(tool('describe', { id, ...(randomD() < 0.3 ? { depth: pickFrom(randomD, [0, 1, 2, 9, '3']) } : {}), ...(randomD() < 0.3 ? { grid: pickFrom(randomD, [4, 8, 5, '10']) } : {}) }))
  calls.push(tool('describe', { ids: ids.slice(0, 4) }), tool('describe', { ids: [ids[ids.length - 1], '9:9'], depth: 1, grid: 4 }))
  scripts.push([...START, ...ops, ...calls, ...END])
}
// UI-like worlds: buttons, cards, rows, dividers, image frames and text with colours that pass and
// fail contrast, so the layout and text checks of describe are reached.
const BG = [[1, 1, 1], [0.1, 0.1, 0.1], [0.2, 0.4, 0.9], [0.95, 0.95, 0.95]]
const FG = [[1, 1, 1], [0, 0, 0], [0.9, 0.9, 0.9], [0.5, 0.5, 0.55], [0.15, 0.4, 0.9], [0.97, 0.97, 0.97]]
const solidOf = (c: number[], opacity = 1, a = 1): Op => ({ type: 'SOLID', color: { r: c[0], g: c[1], b: c[2], a }, opacity, visible: true })
// Flex sizing that Yoga and taffy round differently (grow, stretch, hug, wrap) stays out of these worlds (E2 differences).
function uiWorld(rnd: () => number): Op[] {
  const ops: Op[] = []
  let next = 3
  const add2 = (type: string, parent: string, o: Op): string => {
    ops.push(node(type, parent, o))
    return `0:${next++}`
  }
  const pk = <T>(list: readonly T[]): T => pickFrom(rnd, list)
  const text = (parent: string, extra: Op = {}) =>
    add2('TEXT', parent, {
      name: pk(['Label', 'Title', '', 'Body']),
      text: pk(TEXTS),
      fontSize: pk([12, 14, 16, 24, 32]),
      fontWeight: pk([400, 700]),
      fills: rnd() < 0.9 ? [solidOf(pk(FG), pk([1, 1, 0.5]), pk([1, 1, 0.5]))] : [],
      width: pk([40, 80, 200, 400]),
      height: pk([14, 20, 40, 60]),
      textAutoResize: pk(['NONE', 'WIDTH_AND_HEIGHT', 'HEIGHT']),
      maxLines: pk([null, 0, 2]),
      ...extra
    })
  const stack = (parent: string, o: Op = {}) =>
    add2('FRAME', parent, {
      name: pk(ROLE_NAMES),
      layoutMode: pk(['HORIZONTAL', 'VERTICAL']),
      primaryAxisAlign: pk(['MIN', 'CENTER', 'MAX', 'SPACE_BETWEEN']),
      counterAxisAlign: pk(['MIN', 'CENTER', 'MAX']),
      primaryAxisSizing: 'FIXED',
      counterAxisSizing: 'FIXED',
      itemSpacing: pk([0, 8, 16, 12]),
      paddingLeft: pk([0, 16]), paddingRight: pk([0, 16]), paddingTop: pk([0, 8]), paddingBottom: pk([0, 8]),
      width: pk([100, 160, 320, 480]), height: pk([28, 40, 48, 64, 120, 200]),
      fills: [solidOf(pk(BG), pk([1, 1, 0.4]))],
      cornerRadius: pk([0, 4, 8, 24]),
      clipsContent: rnd() < 0.5,
      layoutWrap: 'NO_WRAP',
      counterAxisSpacing: pk([0, 8]),
      ...o
    })
  const root = stack('0:2', { name: 'Root', primaryAxisAlign: 'MIN', layoutWrap: 'NO_WRAP', width: 480, height: 400 })
  const parts = 3 + Math.floor(rnd() * 5)
  for (let i = 0; i < parts; i++) {
    const roll = rnd()
    if (roll < 0.2) {
      const button = stack(root, { name: pk(['Button', 'btn-x', 'CTA']), width: pk([40, 100, 160]), height: pk([20, 28, 40, 48]), cornerRadius: pk([0, 2, 8]), layoutMode: 'HORIZONTAL', primaryAxisAlign: 'MIN', layoutWrap: 'NO_WRAP' })
      text(button)
      if (rnd() < 0.3) text(button)
    } else if (roll < 0.4) {
      const row = stack(root, { layoutMode: 'HORIZONTAL', primaryAxisAlign: 'MIN', itemSpacing: 0, layoutWrap: 'NO_WRAP', width: 320 })
      for (let k = 0; k < 3 + Math.floor(rnd() * 2); k++) add2('RECTANGLE', row, { name: 'cell', width: 40, height: pk([20, 40]), fills: [solidOf(pk(FG))], layoutAlignSelf: 'AUTO' })
      if (rnd() < 0.5) add2('RECTANGLE', row, { name: 'Divider', width: pk([1, 2]), height: pk([20, 100]), fills: [solidOf(pk(FG))] })
    } else if (roll < 0.55) {
      const col = stack(root, { layoutMode: 'VERTICAL', layoutWrap: 'NO_WRAP' })
      if (rnd() < 0.6) add2('RECTANGLE', col, { name: 'Rule', width: pk([100, 200]), height: pk([1, 2]), fills: [solidOf(pk(FG))] })
      stack(col, { name: pk(['A', 'B']) })
      stack(col, { name: pk(['A', 'B']), height: pk([28, 120]) })
      stack(col, { name: 'C', primaryAxisSizing: pk(['FIXED', 'HUG']) })
    } else if (roll < 0.7) {
      const frame = add2('FRAME', root, { name: pk(['Avatar', 'poster', 'Photo', 'Card']), width: 48, height: 48, cornerRadius: 24, clipsContent: rnd() < 0.5, fills: rnd() < 0.5 ? [] : [solidOf(pk(BG))] })
      if (rnd() < 0.5) add2('RECTANGLE', frame, { name: 'img', width: 48, height: 48, fills: [{ type: 'IMAGE', color: { r: 1, g: 1, b: 1, a: 1 }, opacity: 1, visible: true, imageHash: 'h', imageScaleMode: 'FILL' }] })
    } else if (roll < 0.85) {
      let parent = root
      for (let d = 0; d < 4; d++) parent = add2('FRAME', parent, { name: 'wrap', layoutMode: pk(['NONE', 'VERTICAL']), width: 200, height: 100, fills: d === 3 ? [solidOf(pk(BG))] : [], cornerRadius: 0 })
      text(parent)
    } else {
      text(root)
      add2('FRAME', root, { name: 'Free', layoutMode: 'NONE', width: 200, height: 100, fills: [solidOf(pk(BG))] })
      add2('FRAME', '0:2', { name: 'Plain', layoutMode: 'NONE', width: 300, height: 100, fills: [solidOf(pk(BG))] })
    }
  }
  return ops
}
const randomU = prng(SEED + 11)
for (let w = 0; w < 80; w++) {
  const ops = uiWorld(randomU)
  const all = ops.length
  const calls: Op[] = [tool('describe', { id: '0:2' }), tool('describe', { id: '0:3', depth: 5 })]
  for (let k = 0; k < 6; k++) calls.push(tool('describe', { id: `0:${3 + Math.floor(randomU() * all)}`, depth: pickFrom(randomU, [1, 3]) }))
  scripts.push([...START, ...ops, ...calls, ...END])
}
// Hand worlds for the layout checks the random ones rarely reach.
const rect = (parent: string, name: string, width: number, height: number, extra: Op = {}): Op =>
  node('RECTANGLE', parent, { name, width, height, fills: [solid(0.2, 0.2, 0.2)], ...extra })
const stackNode = (parent: string, name: string, extra: Op): Op =>
  node('FRAME', parent, { name, width: 200, height: 100, fills: [solid(1, 1, 1)], primaryAxisSizing: 'FIXED', counterAxisSizing: 'FIXED', ...extra })
for (const variant of [0, 1, 2, 3]) {
  add(
    stackNode(P, 'Col', { layoutMode: 'VERTICAL' }), // 0:3
    rect('0:3', 'Rule', 1, 50),
    rect('0:3', 'Plain', 40, 20),
    stackNode(P, 'Row', { layoutMode: 'HORIZONTAL', x: 300 }), // 0:6
    rect('0:6', 'Rule', 50, 1),
    rect('0:6', 'Plain', 40, 20),
    stackNode(P, 'Wrapper', { layoutMode: 'HORIZONTAL', layoutWrap: 'WRAP', counterAxisSpacing: 0, x: 600 }), // 0:9
    rect('0:9', 'a', 150, 20),
    rect('0:9', 'b', 150, 20),
    stackNode(P, 'Stretch', { layoutMode: 'HORIZONTAL', counterAxisAlign: 'STRETCH', x: 900 }), // 0:12
    rect('0:12', 'a', 50, 40),
    rect('0:12', 'b', 50, 40),
    stackNode(P, 'Hug', { layoutMode: variant < 2 ? 'HORIZONTAL' : 'VERTICAL', primaryAxisSizing: 'HUG', counterAxisSizing: variant % 2 ? 'HUG' : 'FIXED', x: 1200 }), // 0:15
    rect('0:15', 'g', 40, 40, { layoutGrow: 1 }),
    rect('0:15', 'g2', 40, 40, { layoutGrow: 1 }),
    stackNode(P, 'Free', { layoutMode: 'NONE', x: 1500 }), // 0:18
    stackNode('0:18', 'Filler', { layoutMode: 'NONE', layoutGrow: 1, width: 20, height: 100 }),
    stackNode(P, 'Outer', { layoutMode: 'HORIZONTAL', primaryAxisAlign: 'MIN', x: 1800, width: 400 }), // 0:20
    stackNode('0:20', 'Inner', { layoutMode: 'HORIZONTAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', width: 30, height: 30 }),
    rect('0:21', 'x', 30, 30),
    tool('describe', { ids: ['0:3', '0:6', '0:9', '0:12', '0:15', '0:18', '0:20'] })
  )
}
add(
  ...WORLD,
  tool('describe'),
  tool('describe', {}),
  tool('describe', { id: '' }),
  tool('describe', { id: '9:9' }),
  tool('describe', { id: '0:1' }),
  tool('describe', { id: '0:2' }),
  tool('describe', { id: '0:3' }),
  tool('describe', { id: '0:9', depth: 0 }),
  tool('describe', { ids: ['0:3', '9:9', '0:9'] }),
  tool('describe', { ids: [] }),
  tool('describe', { ids: ['0:3'], id: '0:4' }),
  tool('describe', { id: '0:3', depth: 'x' }),
  tool('describe', { id: '0:3', grid: 0 }),
  tool('describe', { id: '0:3', extra: 1 }),
  tool('describe', { id: 3 })
)

// 11. calc (lane E10b): every jsep branch and every refusal of the evaluator.
const CALC: string[] = [
  '844 - 56 - 96 - 82', '1440 * 8 / 12', '(952 - 16) / 2', 'floor(390 * 0.6)', '2 ** 3 ** 2', '-2 ** 2', '10 % 3', '-7 % 3',
  '1 / 0', '-1 / 0', '0 / 0', '0 * -1', '-0', '+5', '- - 3', '+ + 3', '1e3', '1.5e-2', '1E+2', '.5', '5.', '1.e3', '.e5',
  '1e999', '1e-999', '0.1 + 0.2', '9007199254740993', '123456789012345678901234567890', '1e21', '1e-7',
  'min(3, 1, 2)', 'max(3, 1, 2)', 'min(1)', 'max(-0, 0)', 'min(0, -0)', 'max(0, -0)', 'min(1, 0/0)', 'round(2.5)', 'round(-2.5)',
  'round(0.49999999999999994)', 'round(-0.4)', 'abs(-3)', 'sqrt(16)', 'sqrt(-1)', 'pow(2, 10)', 'pow(1, 1/0)', 'pow(0/0, 0)',
  '1 ** (1/0)', '(-1) ** (1/0)', '2 ** -1', 'ceil(1.2)', 'floor(-1.2)', 'floor(1, 2)', 'min()', 'pow(2)', 'pow(2, 3, 4)', 'round()',
  'sqrt 4', 'floor(1 2)', 'floor(1 2 3)', 'min(1,)', 'min(,1)', 'min(1,,2)', 'min(1 2, 3)', 'min(1,2', 'min(1, 2))',
  'foo', 'foo(1)', 'constructor(1)', '__proto__(1)', 'toString()', 'Math.max(1, 2)', 'a.b', 'a?.b', 'a ?. b', 'a?.[0]', 'a?.(1)', 'a[0]', 'a[', 'a[]',
  '[1, 2]', '[]', '[,]', '[1,,2]', '[1', 'this', 'this + 1', 'true', 'false', 'null', 'true + 1', '"abc"', "'abc'", '"a\\nb"', '"a\\"b"', "'unclosed",
  '"unclosed', '"\\', '1 ? 2 : 3', '1 ? 2', '1 ? : 3', '1 ? 2 :', '1 ? 2 : 3 ? 4 : 5', 'a ? b : c', '(1, 2)', '1, 2', '1; 2', ';', ',', '()', '( )',
  '(', ')', '(1', '1)', '(1 + 2', '1 +', '1 + ', '+', '* 2', '1 * * 2', '1 + * 2', '!1', '~1', '!', '1 && 2', '1 || 2', '1 ?? 2', '1 | 2', '1 ^ 2', '1 & 2',
  '1 == 2', '1 != 2', '1 === 1', '1 !== 1', '1 < 2', '1 > 2', '1 <= 2', '1 >= 2', '1 << 2', '1 >> 2', '1 >>> 2', '1 + 2 * 3 - 4 / 2', '2 * (3 + 4)',
  '1 2', '1 2 3', '12abc', '1abc', '0x10', '1.2.3', '1..2', '1e', '1e+', '1e5e5', '1ee', '1.5.', '.', '..', '. 5', '5 .', '$x', '_y', 'é', '😀', 'a😀',
  'floor(1)(2)', 'floor(1)(', '(floor)(1)', '"f"(1)', '1(2)', '(1 + 2)(3)', '-floor(1)(2)', '[1](2)', '(a ? b : c)(1)', 'this(1)', '(1, 2)(3)', 'a.b(1)',
  'min(1, 2) + max(3, 4)', 'min(max(1, 2), 3)', 'floor(2.7) + ceil(2.1)', '  42  ', '\t7\n', '\r\n5', '', '   ', ' ', '﻿', '  1', '1  ',
  '1 + 2', '1/3', '100/3', '2**0.5', '2**1024', '-2**1024', '5e-324', '1.7976931348623157e308', '1.7976931348623159e308',
  'a ? b', 'a ? b :', 'a ?', '?', 'a ? ? b : c', '1 ? 2 : 3 ? 4', '1?.5:2', 'x ?.5 : 2', 'min(1, 2) ? 3 : 4', '1 +\n2', '1\n+\n2',
  '["1 + 1", "2 * 3"]', '["1 + 1"]', '[]', '[ ]', '[1, 2]', '["1", 2]', '[null]', '["a", ["b"]]', '[["1"]]', '{"a": 1}', '"1 + 1"', 'null', 'true', '1', '[1',
  '["1 +", "foo", "1/0", "2 ** 2"]', '["", " "]', '["1","2","3","4","5","6","7","8","9","10"]'
]
const calcCalls = (list: string[]): Op[] => list.map((expr) => tool('calc', { expr }))
for (let start = 0; start < CALC.length; start += 40) add(...calcCalls(CALC.slice(start, start + 40)))
add(
  tool('calc'),
  tool('calc', {}),
  tool('calc', { expr: 5 }),
  tool('calc', { expr: null }),
  tool('calc', { expr: '1', extra: 1 }),
  tool('calc', { expression: '1' }),
  tool('calc', []),
  tool('calc', 'x'),
  { op: 'toolTable', names: ['calc'] },
  { op: 'toolSchema', name: 'calc' }
)
{
  // A deep nesting must fail the same way on both sides only below the stack limit.
  const nest = (n: number) => `${'('.repeat(n)}1${')'.repeat(n)}`
  const chain = (n: number) => Array.from({ length: n }, () => '1').join(' + ')
  const calls = [nest(50), nest(500), chain(300), `floor(${'floor('.repeat(100)}1${')'.repeat(100)})`, `min(${Array.from({ length: 2000 }, (_, i) => i).join(',')})`]
  add(...calls.map((expr) => tool('calc', { expr })))
}
const calcRandom = prng(SEED + 12)
{
  const atoms = ['1', '2', '3.5', '0', '10', '.5', '1e2', 'a', 'min(1,2)', 'floor(2.7)', '(1+2)', '-3', '"s"', '[1]', 'this', 'true']
  const ops = ['+', '-', '*', '/', '%', '**', '<', '&&', '?', ':', ',', ' ', '(', ')', '!', '.', '[', ']']
  for (let s = 0; s < 6; s++) {
    const list: string[] = []
    for (let k = 0; k < 40; k++) {
      let expr = pickFrom(calcRandom, atoms)
      const parts = 1 + Math.floor(calcRandom() * 6)
      for (let i = 0; i < parts; i++) expr += ` ${pickFrom(calcRandom, ops)} ${pickFrom(calcRandom, atoms)}`
      list.push(expr)
    }
    add(...calcCalls(list))
  }
}

// 12. Modify tools (lane E10b): state, geometry, effects, layout, batch_update.
const call = (method: string, args: unknown[] = [], id?: string): Op =>
  id === undefined ? { op: 'figmaCall', method, args } : { op: 'figmaCall', node: id, method, args }
const ref = (id: string) => ({ $node: id })
/** A component with a rectangle, and an instance of it: 0:3 component, 0:4 rectangle, 0:5 instance, 0:6 its rectangle. */
const INSTANCE_WORLD: Op[] = [
  node('COMPONENT', P, { name: 'Comp', width: 100, height: 100 }),
  node('RECTANGLE', '0:3', { name: 'Part', width: 20, height: 20 }),
  { op: 'createInstance', componentId: '0:3', parent: P, overrides: {} }
]
const MOD_IDS = ['0:2', '0:3', '0:4', '0:5', '0:6', '0:7', '0:8', '0:9', '0:10', '0:11', '0:12', '0:13', '0:14', '0:15', '9:9', '0:1']
const observe = (ids: string[]): Op[] => ids.map((id) => tool('get_node', { id, depth: 0 }))
const statePerNode: Array<[string, Op[]]> = [
  ['set_visible', [{ value: false }, { value: true }, { value: 'x' }, {}, { value: 1 }]],
  ['set_blend', [{ mode: 'MULTIPLY' }, { mode: 'NORMAL' }, { mode: 'LUMINOSITY' }, { mode: 'x' }, {}]],
  ['set_locked', [{ value: true }, { value: false }, { value: 'no' }]],
  ['set_stroke_align', [{ align: 'OUTSIDE' }, { align: 'CENTER' }, { align: 'INSIDE' }, { align: 'x' }]],
  ['set_rotation', [{ angle: 45 }, { angle: '90' }, { angle: -30.5 }, { angle: 'x' }, { angle: 720 }]],
  ['set_opacity', [{ value: 0.3 }, { value: 0 }, { value: 1 }, { value: 2 }, { value: -1 }, { value: '0.7' }, { value: ' ' }]],
  ['set_radius', [{ radius: 8 }, { radius: '12px' }, { radius: '12px 0' }, { radius: '1 2 3 4' }, { radius: '1 2 3' }, { radius: '1 2 3 4 5' }, { radius: '-1' }, { radius: -2 }, { radius: '' }, { radius: '  ' }, { radius: 'a' }, { radius: '1.5px 2px' }, { radius: '1.' }, { radius: '١٢' }, { radius: 0 }, { radius: 4, top_left: 9 }, { top_left: 1, top_right: 2, bottom_right: 3, bottom_left: 4 }, { top_left: -1 }, { top_right: '5' }, { bottom_left: 'x' }, {}, { radius: 1e999 }]],
  ['set_minmax', [{ min_width: 10 }, { max_width: 200, min_height: 5 }, { min_width: null }, { max_height: null, max_width: null }, { min_width: -1 }, { min_height: 'x' }, { max_height: '30' }, {}]],
  ['set_effects', [{ type: 'DROP_SHADOW' }, { type: 'INNER_SHADOW', color: '#ff0000', offset_x: 2, offset_y: -3, radius: 6, spread: 1 }, { type: 'FOREGROUND_BLUR', radius: 5 }, { type: 'BACKGROUND_BLUR', color: 'nope' }, { type: 'DROP_SHADOW', color: '#GGG' }, { type: 'DROP_SHADOW', color: 'red', radius: '3' }, { type: 'DROP_SHADOW', color: 'color(display-p3 1 0 0)' }, { type: 'DROP_SHADOW', color: 'rgb(0 0 0 / 50%)' }, { type: 'DROP_SHADOW', color: '' }, { type: 'DROP_SHADOW', radius: -1 }, { type: 'x' }, {}]],
  ['set_constraints', [{ horizontal: 'MAX' }, { vertical: 'SCALE' }, { horizontal: 'CENTER', vertical: 'STRETCH' }, {}, { horizontal: 'x' }]],
  ['set_layout_child', [{ sizing_horizontal: 'FILL' }, { sizing_vertical: 'HUG', grow: 1 }, { sizing_horizontal: 'FIXED', sizing_vertical: 'FIXED', grow: 0 }, { align_self: 'STRETCH' }, { align_self: 'BASELINE', positioning: 'ABSOLUTE' }, { positioning: 'AUTO' }, { grow: -1 }, { grow: '2' }, {}, { align_self: 'x' }]],
  ['set_layout', [{ direction: 'HORIZONTAL' }, { direction: 'VERTICAL', spacing: 12 }, { spacing: 4 }, { align: 'SPACE_BETWEEN', counter_align: 'CENTER' }, { align: 'SPACE_AROUND' }, { counter_align: 'STRETCH', wrap: 'WRAP' }, { wrap: 'NO_WRAP', counter_align_content: 'SPACE_BETWEEN' }, { counter_align_content: 'AUTO', first_on_top: true }, { first_on_top: false }, { padding: 8 }, { padding: '4px 8px' }, { padding: '1 2 3 4' }, { padding: '1 2 3 4 5' }, { padding: '-1' }, { padding: 'x' }, { gap: '6px 2px' }, { gap: 5 }, { gap: '1 2 3' }, { gap: -3 }, { padding_horizontal: 10, padding_vertical: 3 }, { padding_horizontal: -1 }, { flow_direction: 'RTL' }, { flow_direction: 'LTR' }, { flow_direction: 'AUTO' }, { flow_direction: 'x' }, { direction: 'HORIZONTAL', padding: 2, gap: '3px', padding_horizontal: 7, flow_direction: 'RTL', first_on_top: true }, {}, { spacing: 'x' }]],
  ['update_node', [{ x: 5 }, { y: -3.5 }, { width: 50 }, { height: 20 }, { width: 50, height: 20 }, { opacity: 0.3 }, { opacity: 2 }, { corner_radius: 4 }, { visible: false }, { name: 'N' }, { text: 'Hi' }, { text: '' }, { text_direction: 'RTL' }, { flow_direction: 'RTL' }, { flow_direction: 'AUTO' }, { font_size: 20 }, { font_weight: 700 }, { overflow_direction: 'BOTH' }, { scroll_behavior: 'FIXED' }, { boolean_operation: 'UNION' }, { x: 1, y: 2, width: 30, height: 30, opacity: 0.5, name: 'all' }, { width: 0 }, { font_weight: 50 }, {}, { x: '7' }, { name: 5 }, { overflow_direction: 'x' }, { height: 33, text: 'Both', font_size: 11 }]],
]
// One script per tool per world, each call followed by a read of the layer it changed.
const MOD_WORLDS: Array<[string, Op[], string[]]> = [
  ['page world', WORLD, ['0:3', '0:4', '0:5', '0:7', '0:9', '0:10', '0:12', '0:13', '0:15', '0:2', '9:9']],
  ['instance world', INSTANCE_WORLD, ['0:3', '0:4', '0:5', '0:6']]
]
// A layout edit inside a component that an instance mirrors orders the layout flush's recorder
// events differently in Rust (a latent E2/E8 difference, listed in the lane's result file), so the
// instance world takes no auto layout edits through the layout tools.
const LAYOUT_TOOLS = ['set_layout', 'set_layout_child']
for (const [name, calls] of statePerNode) {
  for (const [, world, ids] of MOD_WORLDS) {
    if (world === INSTANCE_WORLD && LAYOUT_TOOLS.includes(name)) continue
    const ops: Op[] = []
    for (let k = 0; k < calls.length; k++) {
      const id = ids[(k * 3) % ids.length]
      ops.push(tool(name, { id, ...calls[k] }), ...observe([id]))
    }
    // The same calls on every layer, so each kind of layer takes each branch.
    ids.forEach((id, i) => ops.push(tool(name, { id, ...calls[i % calls.length] })))
    add(...world, ...ops, ...observe(ids))
  }
}
// Calls that leave a frame with no auto layout, a page, and a missing layer.
add(
  ...WORLD,
  tool('set_layout', { id: '0:3', spacing: 4 }),
  tool('set_layout', { id: '0:3', padding: 'x' }),
  tool('set_layout', { id: '0:2', direction: 'VERTICAL' }),
  tool('set_layout', { id: '0:2' }),
  tool('set_layout', { id: '9:9', direction: 'VERTICAL' }),
  tool('set_layout', { id: '9:9', padding: '-1' }),
  tool('set_layout', { id: '0:3', direction: 'VERTICAL', spacing: 3, padding: '4 6' }),
  tool('set_layout', { id: '0:3', direction: 'HORIZONTAL', first_on_top: true, gap: '2px 5px' }),
  tool('set_layout', { id: '0:4', direction: 'VERTICAL' }),
  tool('set_layout', { id: '0:9', flow_direction: 'RTL' }),
  tool('set_layout', { id: '0:9', flow_direction: 'RTL' }),
  ...observe(['0:2', '0:3', '0:4', '0:9'])
)
add(
  ...INSTANCE_WORLD,
  tool('set_layout', { id: '0:6', direction: 'HORIZONTAL', flow_direction: 'RTL' }),
  tool('set_layout', { id: '0:5', direction: 'VERTICAL', flow_direction: 'LTR', spacing: 3 }),
  tool('set_layout', { id: '0:5', flow_direction: 'RTL' }),
  tool('set_layout', { id: '0:3', direction: 'VERTICAL' }),
  tool('set_layout', { id: '0:3', flow_direction: 'RTL' }),
  tool('set_layout', { id: '0:5', flow_direction: 'RTL' }),
  tool('set_layout', { id: '0:5', flow_direction: 'AUTO' }),
  ...observe(['0:3', '0:4', '0:5', '0:6'])
)
const BATCH_PROPS: Op[] = [
  { spacing: 4 }, { padding: 8, spacing: 2 }, { padding_horizontal: 3, padding_vertical: 5 }, { align: 'CENTER', counter_align: 'MAX' },
  { sizing_horizontal: 'FILL', sizing_vertical: 'HUG' }, { grow: 1 }, { name: 'Renamed', visible: false }, { corner_radius: 6, opacity: 0.4 },
  { direction: 'VERTICAL' }, { overflow_direction: 'BOTH' }, { scroll_behavior: 'FIXED' },
  { overflow_direction: 'NONE', scroll_behavior: 'STICKY_SCROLLS' }, {}, { spacing: -1 }, { opacity: 2 }, { opacity: '0.5' }, { nope: 1 },
  { align: 'x' }, { spacing: 'x' }, { visible: 'yes' }, { name: 3 }, { auto_resize: 'x' }, { overflow_direction: 'x' }
]
add(
  ...WORLD,
  tool('batch_update', { operations: [] }),
  tool('batch_update', { operations: '[]' }),
  tool('batch_update', { operations: [{ id: '0:3', props: { spacing: 4 } }, { id: '0:9', props: { spacing: 12, padding: 6 } }] }),
  tool('batch_update', { operations: JSON.stringify([{ id: '0:9', props: { name: 'Stack 2', visible: true } }, { id: '0:10', props: {} }]) }),
  tool('batch_update', { operations: [{ id: '9:9', props: { spacing: 1 } }] }),
  tool('batch_update', { operations: [{ id: '0:9', props: { spacing: 1 } }, { id: '9:9', props: { name: 'x' } }] }),
  tool('batch_update', { operations: [{ id: '0:2', props: { spacing: 1 } }] }),
  tool('batch_update', { operations: [{ id: '0:2', props: { name: 'Renamed page' } }] }),
  tool('batch_update', { operations: [{ id: '0:2', props: { direction: 'HORIZONTAL' } }, { id: '0:9', props: { name: 'never' } }] }),
  tool('batch_update', { operations: [{ id: '0:4', props: { overflow_direction: 'BOTH' } }] }),
  tool('batch_update', { operations: [{ id: '0:3', props: { overflow_direction: 'BOTH', scroll_behavior: 'SCROLLS' } }, { id: '0:9', props: { overflow_direction: 'VERTICAL' } }] }),
  tool('batch_update', { operations: [{ id: '0:9', props: { name: 'a' } }, { id: '0:4', props: { overflow_direction: 'BOTH' } }] }),
  tool('batch_update', { operations: 'not json' }),
  tool('batch_update', { operations: '{}' }),
  tool('batch_update', { operations: '[{"id": 1}]' }),
  tool('batch_update', { operations: [{ id: '0:3' }] }),
  tool('batch_update', { operations: [{ props: {} }] }),
  tool('batch_update', { operations: [{ id: '0:3', props: { spacing: 1 }, extra: 1 }] }),
  tool('batch_update', { operations: [{ id: '0:3', props: { spacing: -2, align: 'x', zzz: 1 } }, { id: 4, props: 5 }] }),
  tool('batch_update', { operations: [[]] }),
  tool('batch_update', { operations: 5 }),
  tool('batch_update', {}),
  tool('batch_update'),
  ...observe(['0:3', '0:4', '0:9', '0:10', '0:2'])
)
for (let k = 0; k < BATCH_PROPS.length; k += 5) {
  add(
    ...WORLD,
    tool('batch_update', { operations: BATCH_PROPS.slice(k, k + 5).map((props, i) => ({ id: ['0:3', '0:5', '0:9', '0:10', '0:13'][i], props })) }),
    tool('batch_update', { operations: JSON.stringify(BATCH_PROPS.slice(k, k + 5).map((props, i) => ({ id: ['0:9', '0:3', '0:14', '0:5', '0:12'][i], props }))) }),
    ...observe(['0:3', '0:5', '0:9', '0:10', '0:13', '0:14', '0:12'])
  )
}
// auto_resize on a text layer loads its fonts first, which the Rust side has no font host for
// (E8: no font is ever loaded); on the other layers it is a plain write.
add(
  ...WORLD,
  tool('batch_update', { operations: [{ id: '0:3', props: { auto_resize: 'HEIGHT' } }] }),
  tool('batch_update', { operations: [{ id: '0:4', props: { auto_resize: 'WIDTH_AND_HEIGHT', name: 'r' } }] }),
  tool('batch_update', { operations: [{ id: '0:9', props: { auto_resize: 'TRUNCATE' } }, { id: '0:99', props: { auto_resize: 'NONE' } }] }),
  ...observe(['0:3', '0:4', '0:9'])
)
// batch_update's JSON-string operations (no lone surrogate in a valid string: valibot's issue text is a Rust String, which cannot hold one): V8's own text for every kind of invalid JSON.
{
  const fuzz = prng(SEED + 14)
  const base = ['[{"id":"0:3","props":{"spacing":4}}]', '[]', '{"a":[1,2,{"b":null}],"c":"d\\n"}', '[{"id":"0:9","props":{"name":"x","visible":true,"opacity":0.5}},{"id":"0:3","props":{}}]', '"x"', '12.5e3', 'true']
  const alphabet = ['{', '}', '[', ']', ',', ':', '"', '\\', '0', '1', '9', 'e', 'E', '.', '+', '-', 't', 'f', 'n', 'u', 'l', ' ', '\n', '\r', '\t', 'x', 'é', '😀', '\u0001', '/', 'a', 'N']
  const mutate = (text: string): string => {
    let out = text
    const edits = 1 + Math.floor(fuzz() * 3)
    for (let k = 0; k < edits; k++) {
      const at = Math.floor(fuzz() * (out.length + 1))
      const roll = fuzz()
      const char = alphabet[Math.floor(fuzz() * alphabet.length)]
      if (roll < 0.35) out = out.slice(0, at) + out.slice(at + 1)
      else if (roll < 0.7) out = out.slice(0, at) + char + out.slice(at)
      else if (roll < 0.85) out = out.slice(0, at)
      else out = out.slice(0, at) + char + out.slice(at + 1)
    }
    return out
  }
  const hand = ['', ' ', '{', '[', '[1', '{"a":1', '{"a"', '{"a":', '{a:1}', '[1,]', '{"a":1,}', '01', '-', '1.', '1e', '1e+', '"abc', '"a\nb"', '"a\\x"', '"\\u12G4"', 'nul', 'tru1', 'truex', '1 2', '[1 2]', '{"a" 1}', 'NaN', 'undefined', 'Infinity', '[object Object]', 'x', '[1,\n2,\n x]', '{,}', '[,]', ':', '"\\', '"\\u', '+1', '.5', '-01', '1.5.5', '{"a":tru}', '[nul', 'abcdefghijklmnopqrstuvwxyzX', '{"abcdefghijklmnopqrstuvwxyz":xyz}', '["abcdefghijklmnopqrstuvwxyz",x,"abcdefghijklmnopqrstuvwxyz"]', ' []', '[] ', '😀', 'x😀', '["😀" x]', '"\\é"', '[1]x', '{"a":1}}', '[[1,2],[3,4}', '[{]', '{"a":[1,]}', '\r\n\r\n x', '[]\r\n\n\n x']
  const strings = [...hand]
  for (let k = 0; k < 220; k++) strings.push(mutate(base[k % base.length]))
  for (let start = 0; start < strings.length; start += 45)
    add(...strings.slice(start, start + 45).map((operations) => tool('batch_update', { operations })))
}
// update_node on layers that size themselves: auto layout frames, text, boolean operations, children of instances.
{
  const sized: Op[] = [
    node('FRAME', P, { name: 'AL', layoutMode: 'HORIZONTAL', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', width: 100, height: 50 }), // 0:3
    node('TEXT', '0:3', { text: 'Hello world', fontSize: 14, textAutoResize: 'WIDTH_AND_HEIGHT' }), // 0:4
    node('TEXT', P, { text: 'Fixed', textAutoResize: 'HEIGHT', width: 80 }), // 0:5
    node('FRAME', P, { name: 'Fill', layoutMode: 'VERTICAL', width: 100, height: 100 }), // 0:6
    node('RECTANGLE', '0:6', { width: 20, height: 20, layoutSizingHorizontal: 'FILL', layoutGrow: 1 }), // 0:7
    node('BOOLEAN_OPERATION', P, { booleanOperation: 'UNION' }), // 0:8
    node('RECTANGLE', '0:8', { width: 10, height: 10 }), // 0:9
    node('RECTANGLE', '0:8', { width: 10, height: 10, x: 5 }) // 0:10
  ]
  add(
    ...sized,
    tool('update_node', { id: '0:3', width: 200 }),
    tool('update_node', { id: '0:3', height: 70, name: 'AL2' }),
    tool('update_node', { id: '0:4', width: 30 }),
    tool('update_node', { id: '0:4', text: 'A much longer text now', font_size: 30, font_weight: 800 }),
    tool('update_node', { id: '0:5', height: 10 }),
    tool('update_node', { id: '0:5', text_direction: 'RTL', x: 3 }),
    tool('update_node', { id: '0:7', width: 40, height: 40 }),
    tool('update_node', { id: '0:7', height: 40 }),
    tool('update_node', { id: '0:8', boolean_operation: 'SUBTRACT' }),
    tool('update_node', { id: '0:8', boolean_operation: 'EXCLUDE', width: 20 }),
    tool('update_node', { id: '0:3', boolean_operation: 'UNION', x: 1 }),
    tool('update_node', { id: '0:4', overflow_direction: 'VERTICAL', x: 1 }),
    tool('update_node', { id: '0:6', overflow_direction: 'VERTICAL', scroll_behavior: 'STICKY_SCROLLS', flow_direction: 'RTL' }),
    tool('update_node', { id: '0:2', name: 'Pg' }),
    tool('update_node', { id: '9:9', x: 1 }),
    tool('update_node', { id: '', x: 1 }),
    tool('update_node', {}),
    ...observe(['0:3', '0:4', '0:5', '0:6', '0:7', '0:8', '0:9', '0:10', '0:2'])
  )
  add(
    ...INSTANCE_WORLD,
    tool('update_node', { id: '0:6', width: 77, height: 33, x: 4 }),
    tool('update_node', { id: '0:5', width: 77, text: 'x', corner_radius: 3 }),
    tool('update_node', { id: '0:3', flow_direction: 'RTL', font_size: 9 }),
    tool('update_node', { id: '0:6', flow_direction: 'RTL', opacity: 0.2, visible: false }),
    tool('update_node', { id: '0:5', flow_direction: 'LTR', name: 'inst' }),
    ...observe(['0:3', '0:4', '0:5', '0:6'])
  )
}

// 14. create_shape, create_page, create_slice (lane E10b).
{
  const TYPES = ['FRAME', 'RECTANGLE', 'ELLIPSE', 'TEXT', 'LINE', 'STAR', 'POLYGON', 'SECTION']
  const shapes: Op[] = TYPES.map((type, i) => tool('create_shape', { type, x: i * 10, y: -i, width: 20 + i, height: 30, ...(i % 2 ? { name: `n${type}` } : {}) }))
  add(...shapes, tool('get_page_tree', { id: '0:2' }), tool('get_page_tree'))
  add(
    ...WORLD,
    ...TYPES.map((type, i) => tool('create_shape', { type, x: '5', y: i, width: '40', height: 10.5, name: i % 3 ? '' : 'Named', parent_id: ['0:3', '0:4', '0:2', '9:9', '', '0:1'][i % 6] })),
    tool('create_shape', { type: 'FRAME', x: 0, y: 0, width: 1, height: 1, parent_id: '0:3', name: 'Child' }),
    tool('create_shape', { type: 'FRAME', x: 0, y: 0, width: 0, height: 1 }),
    tool('create_shape', { type: 'GROUP', x: 0, y: 0, width: 1, height: 1 }),
    tool('create_shape', { type: 'FRAME', x: 'a', y: 0, width: 1, height: 1 }),
    tool('create_shape', { type: 'FRAME', width: 1, height: 1 }),
    tool('create_shape', {}),
    tool('create_shape', { type: 'FRAME', x: 0, y: 0, width: 1, height: 1, extra: 1 }),
    tool('create_slice', { x: 1, y: 2, width: 30, height: 40 }),
    tool('create_slice', { x: 1, y: 2, width: 30, height: 40, name: '', parent_id: '0:3' }),
    tool('create_slice', { x: 1, y: 2, width: 30, height: 40, name: 'S', parent_id: '0:3' }),
    tool('create_shape', { type: 'RECTANGLE', x: 0, y: 0, width: 5, height: 5, parent_id: '0:20' }),
    tool('create_slice', { x: 0, y: 0, width: 5, height: 5, parent_id: '9:9' }),
    tool('create_slice', { x: 0, y: 0, width: 0, height: 5 }),
    tool('create_slice', { x: 0 }),
    tool('create_page', { name: 'Second' }),
    tool('create_page', { name: '' }),
    tool('create_page', {}),
    tool('list_pages'),
    tool('get_page_tree', { id: '0:2' })
  )
  add(
    ...INSTANCE_WORLD,
    tool('create_shape', { type: 'FRAME', x: 0, y: 0, width: 10, height: 10, parent_id: '0:5' }),
    tool('create_shape', { type: 'FRAME', x: 0, y: 0, width: 10, height: 10, parent_id: '0:3' }),
    tool('create_slice', { x: 0, y: 0, width: 10, height: 10, parent_id: '0:5' }),
    tool('create_shape', { type: 'ELLIPSE', x: 0, y: 0, width: 10, height: 10, parent_id: '0:6' }),
    tool('get_page_tree', { id: '0:2' })
  )
  add(
    ...WORLD,
    tool('create_slice', { x: 0, y: 0, width: 10, height: 10 }),
    tool('create_shape', { type: 'FRAME', x: 0, y: 0, width: 10, height: 10, parent_id: '0:16' }),
    tool('create_shape', { type: 'FRAME', x: 0, y: 0, width: 10, height: 10, parent_id: '0:17' }),
    tool('get_page_tree', { id: '0:2' })
  )
}

// 15. create_component, create_instance, combine_as_variants, detach_instance (lane E10b).
{
  const COMP_WORLD: Op[] = [
    node('FRAME', P, { name: 'F', width: 50, height: 40, x: 7 }), // 0:3
    node('RECTANGLE', '0:3', { name: 'R', width: 10, height: 10 }), // 0:4
    node('GROUP', P, { name: 'G', width: 30, height: 30 }), // 0:5
    node('RECTANGLE', '0:5', { name: 'R2', width: 10, height: 10 }), // 0:6
    node('COMPONENT', P, { name: 'State=On, Size=Large', width: 20, height: 20 }), // 0:7
    node('COMPONENT', P, { name: 'State=Off, Size=Large', width: 20, height: 20 }), // 0:8
    node('COMPONENT', P, { name: 'Button/Primary', width: 20, height: 20 }), // 0:9
    node('COMPONENT', '0:3', { name: 'Nested', width: 20, height: 20 }), // 0:10
    { op: 'createInstance', componentId: '0:7', parent: P, overrides: {} }, // 0:11
    { op: 'createInstance', componentId: '0:8', parent: '0:3', overrides: {} } // 0:12
  ]
  add(
    ...COMP_WORLD,
    tool('create_component', { id: '0:3' }),
    tool('create_component', { id: '0:5' }),
    tool('create_component', { id: '0:7' }),
    tool('create_component', { id: '0:11' }),
    tool('create_component', { id: '0:2' }),
    tool('create_component', { id: '0:1' }),
    tool('create_component', { id: '9:9' }),
    tool('create_component', {}),
    tool('create_component', { id: '0:4', extra: 1 }),
    tool('get_page_tree'),
    ...observe(['0:3', '0:4', '0:5', '0:6', '0:7', '0:13', '0:14'])
  )
  add(
    ...COMP_WORLD,
    tool('create_instance', { component_id: '0:7' }),
    tool('create_instance', { component_id: '0:8', x: 100, y: 50 }),
    tool('create_instance', { component_id: '0:9', x: '5' }),
    tool('create_instance', { component_id: '0:10', y: -3.5 }),
    tool('create_instance', { component_id: '0:3' }),
    tool('create_instance', { component_id: '0:11' }),
    tool('create_instance', { component_id: '0:2' }),
    tool('create_instance', { component_id: '9:9' }),
    tool('create_instance', { component_id: '' }),
    tool('create_instance', { x: 1 }),
    tool('create_instance', { component_id: '0:7', x: 'a' }),
    tool('get_page_tree'),
    ...observe(['0:11', '0:12', '0:13', '0:14', '0:15', '0:16'])
  )
  add(
    ...COMP_WORLD,
    tool('combine_as_variants', { ids: ['0:7', '0:8'] }),
    tool('get_page_tree'),
    tool('combine_as_variants', { ids: ['0:9', '0:10'] }),
    tool('combine_as_variants', { ids: ['0:9'] }),
    tool('combine_as_variants', { ids: ['0:9', '9:9'] }),
    tool('combine_as_variants', { ids: ['0:3', '0:9'] }),
    tool('combine_as_variants', { ids: ['0:3', '0:5'] }),
    tool('combine_as_variants', { ids: [] }),
    tool('combine_as_variants', { ids: ['0:9', '0:9'] }),
    tool('combine_as_variants', {}),
    tool('combine_as_variants', { ids: ['0:2', '0:2'] }),
    tool('get_page_tree'),
    ...observe(['0:3', '0:7', '0:8', '0:9', '0:13', '0:14'])
  )
  add(
    ...COMP_WORLD,
    tool('combine_as_variants', { ids: ['0:9', '0:7'] }),
    tool('get_page_tree'),
    tool('create_instance', { component_id: '0:13' }),
    tool('get_page_tree'),
    ...observe(['0:13', '0:14', '0:15'])
  )
  add(
    ...COMP_WORLD,
    tool('detach_instance', { ids: ['0:11'] }),
    tool('detach_instance', { ids: ['0:12', '0:12'] }),
    tool('detach_instance', { ids: ['0:11'] }),
    tool('detach_instance', { ids: ['0:3'] }),
    tool('detach_instance', { ids: ['9:9'] }),
    tool('detach_instance', { ids: [] }),
    tool('detach_instance', { ids: ['0:7', '0:12'] }),
    tool('detach_instance', {}),
    tool('detach_instance', { ids: ['0:2'] }),
    tool('get_page_tree'),
    ...observe(['0:3', '0:11', '0:12'])
  )
  add(
    ...INSTANCE_WORLD,
    tool('detach_instance', { ids: ['0:5'] }),
    tool('create_instance', { component_id: '0:3', x: 9 }),
    tool('create_component', { id: '0:4' }),
    tool('create_component', { id: '0:6' }),
    tool('detach_instance', { ids: ['0:6'] }),
    tool('get_page_tree'),
    ...observe(['0:3', '0:4', '0:5', '0:6'])
  )
}

// 16. boolean_*, rescale (lane E10b).
{
  const SHAPES: Op[] = [
    node('RECTANGLE', P, { name: 'A', x: 0, y: 0, width: 100, height: 60 }), // 0:3
    node('ELLIPSE', P, { name: 'B', x: 50, y: 20, width: 80, height: 80 }), // 0:4
    node('RECTANGLE', P, { name: 'C', x: 300, y: 0, width: 40, height: 40 }), // 0:5
    node('FRAME', P, { name: 'Fr', x: 0, y: 200, width: 100, height: 100 }), // 0:6
    node('RECTANGLE', '0:6', { name: 'In', x: 10, y: 10, width: 30, height: 30 }), // 0:7
    node('STAR', '0:6', { name: 'St', x: 40, y: 40, width: 40, height: 40 }), // 0:8
    node('TEXT', P, { name: 'T', text: 'Hi', x: 0, y: 400 }) // 0:9
  ]
  for (const name of ['boolean_union', 'boolean_subtract', 'boolean_intersect', 'boolean_exclude']) {
    add(
      ...SHAPES,
      tool(name, { ids: ['0:3', '0:4'] }),
      tool('get_page_tree'),
      tool(name, { ids: ['0:7', '0:8'] }),
      tool(name, { ids: ['0:3', '0:5', '9:9'] }),
      tool(name, { ids: ['0:3'] }),
      tool(name, { ids: [] }),
      tool(name, {}),
      tool(name, { ids: ['0:6', '0:3'] }),
      tool(name, { ids: ['0:9', '0:3'] }),
      tool(name, { ids: ['0:3', '0:3'] }),
      tool(name, { ids: ['0:2', '0:3'] }),
      tool(name, { ids: ['0:12', '0:5'] }),
      tool('get_page_tree'),
      ...observe(['0:3', '0:4', '0:5', '0:6', '0:7', '0:8', '0:9', '0:10', '0:11'])
    )
  }
  add(...SHAPES, tool('boolean_union', { ids: ['0:3', '0:4', '0:5'] }), tool('boolean_subtract', { ids: ['0:10', '0:7'] }), tool('get_page_tree'), tool('boolean_union', { ids: ['0:10', '0:10'] }), ...observe(['0:10', '0:11', '0:12']))
  add(...INSTANCE_WORLD, tool('boolean_union', { ids: ['0:4', '0:6'] }), tool('boolean_union', { ids: ['0:6', '0:4'] }), tool('boolean_union', { ids: ['0:5', '0:3'] }), tool('get_page_tree'))
  add(
    ...SHAPES,
    tool('rescale', { ids: ['0:3'], factor: 2 }),
    tool('rescale', { ids: ['0:3', '0:4'], factor: 0.5, anchor: 'center' }),
    tool('rescale', { ids: ['0:6'], factor: 1.5, anchor: 'bottom-right' }),
    tool('rescale', { ids: ['0:7', '0:6'], factor: 2, anchor: 'top' }),
    tool('rescale', { ids: ['0:5'], factor: '3', anchor: 'left' }),
    tool('rescale', { ids: ['0:9'], factor: 2, anchor: 'right' }),
    tool('rescale', { ids: ['0:3'], factor: 1 }),
    tool('rescale', { ids: ['0:3'], factor: 0.01, anchor: 'bottom' }),
    tool('rescale', { ids: ['0:3'], factor: 0.009 }),
    tool('rescale', { ids: ['0:3'], factor: 1e9, anchor: 'bottom-left' }),
    tool('rescale', { ids: ['0:2'], factor: 2 }),
    tool('rescale', { ids: ['0:1'], factor: 2 }),
    tool('rescale', { ids: ['9:9'], factor: 2 }),
    tool('rescale', { ids: ['0:3', '9:9'], factor: 2 }),
    tool('rescale', { ids: [], factor: 2 }),
    tool('rescale', { ids: ['0:3'] }),
    tool('rescale', { ids: ['0:3'], factor: 2, anchor: 'x' }),
    tool('rescale', { ids: ['0:3'], factor: 2, extra: 1 }),
    tool('rescale', { ids: ['0:3'], factor: 'x' }),
    tool('get_page_tree'),
    ...observe(['0:3', '0:4', '0:5', '0:6', '0:7', '0:8', '0:9'])
  )
  add(
    ...WORLD,
    tool('set_locked', { id: '0:4', value: true }),
    tool('rescale', { ids: ['0:4'], factor: 2 }),
    tool('rescale', { ids: ['0:3', '0:4'], factor: 2 }),
    tool('rescale', { ids: ['0:3', '0:4', '0:5', '0:7', '0:9', '0:10', '0:12', '0:13', '0:15'], factor: 1.25, anchor: 'center' }),
    ...observe(['0:3', '0:4', '0:5', '0:7', '0:9', '0:10', '0:12', '0:13', '0:15'])
  )
  add(
    ...INSTANCE_WORLD,
    tool('rescale', { ids: ['0:6'], factor: 2 }),
    tool('rescale', { ids: ['0:5'], factor: 2 }),
    tool('rescale', { ids: ['0:3'], factor: 2 }),
    tool('rescale', { ids: ['0:3', '0:5', '0:6'], factor: 0.5 }),
    ...observe(['0:3', '0:4', '0:5', '0:6'])
  )
}

// 17. create_variations, list_variations, pick_variation (lane E10b).
{
  const VWORLD: Op[] = [
    node('FRAME', P, { name: 'Card', x: 20, y: 30, width: 200, height: 120, fills: [solid(1, 1, 1)] }), // 0:3
    node('RECTANGLE', '0:3', { name: 'Box', x: 10, y: 10, width: 50, height: 50 }), // 0:4
    node('TEXT', '0:3', { name: 'Label', text: 'Hi', x: 70, y: 10 }), // 0:5
    node('RECTANGLE', P, { name: 'Other', x: 400, y: 0, width: 80, height: 40 }), // 0:6
    node('COMPONENT', P, { name: 'Comp', x: 0, y: 300, width: 60, height: 60 }), // 0:7
    { op: 'createInstance', componentId: '0:7', parent: P, overrides: {} } // 0:8 (+ child 0:9)
  ]
  add(
    ...VWORLD,
    tool('create_variations', { id: '0:3', count: 3, labels: ['Calmer palette', '', '  Denser list  '] }),
    tool('get_page_tree'),
    tool('list_variations'),
    tool('list_variations', { id: '0:3' }),
    tool('list_variations', { id: '0:4' }),
    tool('list_variations', { id: '0:6' }),
    tool('list_variations', { id: '9:9' }),
    tool('list_variations', { id: '0:2' }),
    ...observe(['0:3', '0:10', '0:11', '0:12', '0:13', '0:14'])
  )
  add(
    ...VWORLD,
    tool('create_variations', { id: '0:3', count: 2 }),
    tool('create_variations', { id: '0:12', count: 1, labels: ['Copy of a version'] }),
    tool('create_variations', { id: '0:3', count: 1 }),
    tool('list_variations', {}),
    tool('list_variations', { id: '0:12' }),
    tool('get_page_tree'),
    ...observe(['0:3', '0:10', '0:11', '0:12', '0:13', '0:14', '0:15', '0:16'])
  )
  add(
    ...VWORLD,
    tool('create_variations', { id: '0:3', count: 9 }),
    tool('create_variations', { id: '0:3', count: 0 }),
    tool('create_variations', { id: '0:3', count: 1.5 }),
    tool('create_variations', { id: '0:3', count: '2' }),
    tool('create_variations', { id: '0:3', count: 1, labels: ['a', 'b'] }),
    tool('create_variations', { id: '0:3', count: 2, labels: ['x'.repeat(41)] }),
    tool('create_variations', { id: '0:3', count: 2, labels: Array(9).fill('a') }),
    tool('create_variations', { id: '9:9', count: 1 }),
    tool('create_variations', { id: '0:2', count: 1 }),
    tool('create_variations', { id: '0:1', count: 1 }),
    tool('create_variations', { id: '0:8', count: 1 }),
    tool('create_variations', { id: '0:9', count: 1 }),
    tool('create_variations', { id: '0:7', count: 1 }),
    tool('create_variations', { id: '0:4', count: 8 }),
    tool('create_variations', { id: '0:3' }),
    tool('create_variations', { count: 1 }),
    tool('create_variations', { id: '0:3', count: 1, extra: 1 }),
    tool('get_page_tree'),
    tool('list_variations')
  )
  for (const keep of ['0:10', '0:11', '0:12', null, '0:3', '0:6', '9:9', '0:4', '0:13']) {
    add(
      ...VWORLD,
      tool('create_variations', { id: '0:3', count: 2, labels: ['one', 'two'] }),
      tool('create_variations', { id: '0:6', count: 1 }),
      tool('pick_variation', { set_id: '0:10', keep }),
      tool('pick_variation', { set_id: '0:3', keep }),
      tool('get_page_tree'),
      tool('list_variations'),
      ...observe(['0:3', '0:4', '0:5', '0:6', '0:10', '0:11', '0:12', '0:13', '0:14'])
    )
  }
  add(
    ...VWORLD,
    tool('pick_variation', { set_id: '0:3', keep: null }),
    tool('pick_variation', { set_id: '9:9', keep: null }),
    tool('pick_variation', { set_id: '0:2', keep: '0:3' }),
    tool('pick_variation', { set_id: '0:3' }),
    tool('pick_variation', { keep: null }),
    tool('pick_variation', { set_id: '0:3', keep: null, extra: 1 }),
    tool('create_variations', { id: '0:3', count: 3 }),
    tool('delete_node', { id: '0:3' }),
    tool('list_variations'),
    tool('pick_variation', { set_id: '0:10', keep: '0:12' }),
    tool('pick_variation', { set_id: '0:10', keep: null }),
    tool('get_page_tree'),
    ...observe(['0:3', '0:10', '0:11', '0:12', '0:13'])
  )
  add(
    ...VWORLD,
    tool('create_variations', { id: '0:3', count: 2 }),
    tool('set_locked', { id: '0:3', value: true }),
    tool('pick_variation', { set_id: '0:10', keep: '0:12' }),
    tool('set_locked', { id: '0:3', value: false }),
    tool('update_node', { id: '0:12', name: 'Renamed' }),
    tool('set_visible', { id: '0:13', value: false }),
    tool('pick_variation', { set_id: '0:10', keep: '0:13' }),
    tool('list_variations'),
    tool('get_page_tree'),
    ...observe(['0:3', '0:10', '0:11', '0:12', '0:13'])
  )
  add(
    ...VWORLD,
    tool('create_variations', { id: '0:6', count: 2 }),
    tool('update_node', { id: '0:6', width: 10 }),
    tool('pick_variation', { set_id: '0:6', keep: '0:11' }),
    tool('create_variations', { id: '0:6', count: 1 }),
    tool('create_variations', { id: '0:7', count: 2 }),
    tool('list_variations', {}),
    tool('get_page_tree')
  )
}

// Random modify calls over the page world and the UI-like worlds.
const modRandom = prng(SEED + 13)
const modPick = <T>(list: readonly T[]): T => list[Math.floor(modRandom() * list.length)]
{
  const names = statePerNode.map(([name]) => name)
  for (let s = 0; s < 120; s++) {
    const world = s % 3 === 0 ? INSTANCE_WORLD : WORLD
    const ops: Op[] = [...world]
    const allowed = world === INSTANCE_WORLD ? names.filter((n) => !LAYOUT_TOOLS.includes(n)) : names
    for (let i = 0; i < 14; i++) {
      const roll = modRandom()
      if (roll < 0.1) {
        const operations = Array.from({ length: 1 + Math.floor(modRandom() * 3) }, () => ({ id: modPick(MOD_IDS), props: modPick(BATCH_PROPS) }))
        ops.push(tool('batch_update', { operations: modRandom() < 0.3 ? JSON.stringify(operations) : operations }))
      } else if (roll < 0.2) ops.push(tool(modPick(['get_node', 'describe']), { id: modPick(MOD_IDS) }))
      else {
        const name = modPick(allowed)
        const entry = statePerNode.find(([n]) => n === name)
        ops.push(tool(name, { id: modPick(MOD_IDS), ...(entry ? modPick(entry[1]) : {}), ...(modRandom() < 0.1 ? { id: modPick(MOD_IDS) } : {}) }))
      }
      if (modRandom() < 0.1) ops.push({ op: 'undoAction' })
    }
    add(...ops, ...observe(MOD_IDS.slice(0, 14)))
  }
}

// 13. get_css (lane E10b): every declaration, the gradient spellings, bound variables, both colour
// profiles and the byte budget.
const stop = (position: number, c: number[], a = 1): Op => ({ position, color: { r: c[0], g: c[1], b: c[2], a } })
const matrix = (m00: number, m01: number, m02: number, m10: number, m11: number, m12: number): Op => ({ m00, m01, m02, m10, m11, m12 })
const GRADIENTS: Op[] = [
  { type: 'GRADIENT_LINEAR', gradientTransform: matrix(1, 0, 0, 0, 1, 0), gradientStops: [stop(0, [1, 0, 0]), stop(1, [0, 0, 1], 0.5)] },
  { type: 'GRADIENT_LINEAR', gradientTransform: matrix(0, 1, 0, -1, 0, 1), gradientStops: [stop(0, [1, 1, 0]), stop(0.3333333, [0, 1, 0]), stop(1, [0, 0, 0])] },
  { type: 'GRADIENT_LINEAR', gradientTransform: matrix(0.5, 0.5, 0.25, -0.5, 0.5, 0.5), gradientStops: [stop(0, [0.2, 0.4, 0.9]), stop(1, [1, 1, 1])] },
  { type: 'GRADIENT_LINEAR', gradientTransform: matrix(0, 0, 0, 0, 0, 0), gradientStops: [stop(0, [0, 0, 0]), stop(1, [1, 1, 1])] },
  { type: 'GRADIENT_LINEAR', gradientTransform: matrix(1, 0, 0, 0, 1, 0), gradientStops: [] },
  { type: 'GRADIENT_RADIAL', gradientTransform: matrix(1, 0, 0, 0, 1, 0), gradientStops: [stop(0, [1, 1, 1]), stop(1, [0, 0, 0])] },
  { type: 'GRADIENT_RADIAL', gradientTransform: matrix(0.5, 0, 0.25, 0, 0.5, 0.25), gradientStops: [stop(0, [1, 0, 0]), stop(0.5, [0, 1, 0]), stop(1, [0, 0, 1])] },
  { type: 'GRADIENT_RADIAL', gradientTransform: matrix(0.7, 0.2, 0.1, -0.3, 0.9, 0.2), gradientStops: [stop(0, [1, 0, 0]), stop(1, [0, 0, 1])] },
  { type: 'GRADIENT_ANGULAR', gradientTransform: matrix(1, 0, 0, 0, 1, 0), gradientStops: [stop(0, [1, 0, 0]), stop(1, [0, 0, 1])] },
  { type: 'GRADIENT_ANGULAR', gradientTransform: matrix(0.3, 0.6, 0.2, -0.6, 0.3, 0.7), gradientStops: [stop(0, [0, 1, 0]), stop(0.7, [1, 0, 1]), stop(1, [0, 0, 0])] },
  { type: 'GRADIENT_DIAMOND', gradientTransform: matrix(1, 0, 0, 0, 1, 0), gradientStops: [stop(0, [1, 1, 1]), stop(1, [0, 0, 0], 0.25)] },
  { type: 'GRADIENT_DIAMOND', gradientTransform: matrix(1, 0, 0, 0, 1, 0), gradientStops: [] },
  { type: 'IMAGE', imageHash: 'h1', imageScaleMode: 'FIT' },
  { type: 'IMAGE', imageHash: 'h2' },
  { type: 'VIDEO' }
]
const withPaint = (paint: Op, extra: Op = {}): Op => ({ color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, ...paint, ...extra })
const CSS_WORLD: Op[] = [
  { op: 'createCollection', name: 'C' },
  { op: 'createVariable', name: 'color/brand', type: 'COLOR', collectionId: '0:3', value: { r: 0.3, g: 0.3, b: 0.9, a: 1 } },
  node('FRAME', P, { name: 'Card "q"', width: 320.4, height: 200.6, layoutMode: 'VERTICAL', itemSpacing: 12, paddingLeft: 24, paddingRight: 24, paddingTop: 16, paddingBottom: 16, primaryAxisAlign: 'CENTER', counterAxisAlign: 'MAX', primaryAxisSizing: 'HUG', counterAxisSizing: 'HUG', cornerRadius: 8, clipsContent: true, opacity: 0.456, fills: [solid(0.3, 0.3, 0.9)], strokes: [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 0.5, weight: 1.5, align: 'INSIDE', visible: true }], effects: [shadow, { ...shadow, type: 'INNER_SHADOW', offset: { x: -1, y: 2.5 } }, { ...shadow, type: 'LAYER_BLUR', radius: 4 }, { ...shadow, type: 'BACKGROUND_BLUR', radius: 8 }, { ...shadow, visible: false }], minWidth: 100, maxWidth: 400, minHeight: 50, maxHeight: 300, boundVariables: { 'fills/0/color': '0:5', 'strokes/0/color': '0:5' } }), // 0:3
  node('FRAME', '0:6', { name: 'Row', width: 100, height: 40, layoutMode: 'HORIZONTAL', layoutWrap: 'WRAP', itemSpacing: 4, counterAxisSpacing: 6, primaryAxisAlign: 'SPACE_BETWEEN', counterAxisAlign: 'STRETCH', paddingLeft: 5, paddingRight: 5, paddingTop: 2, paddingBottom: 2, layoutGrow: 1.234, layoutAlignSelf: 'STRETCH', independentCorners: true, topLeftRadius: 1, topRightRadius: 2, bottomRightRadius: 0, bottomLeftRadius: 4, fills: [{ ...solid(1, 0, 0), visible: false }, ...[withPaint(GRADIENTS[0])]] }), // 0:4
  node('TEXT', '0:7', { text: 'Hello "world"\\ back\nline two that is a long text more than forty characters', fontSize: 14.5, fontWeight: 600, fontFamily: 'Inter', lineHeight: { value: 20, unit: 'PIXELS' }, textAlignHorizontal: 'CENTER', maxLines: 2, textAutoResize: 'NONE', fills: [solid(0.1, 0.2, 0.3)], boundVariables: { 'fills/0/color': '0:5' } }), // 0:5
  node('TEXT', '0:7', { text: 'Pct', fontSize: 12, lineHeight: { value: 150.555, unit: 'PERCENT' }, textAlignHorizontal: 'RIGHT', fills: [withPaint(GRADIENTS[5])] }), // 0:6
  node('TEXT', '0:7', { text: '', fills: [] }), // 0:7
  node('RECTANGLE', '0:6', { name: 'Hidden', visible: false }), // 0:8
  node('ELLIPSE', '0:6', { name: 'Plain', width: 10, height: 10, fills: [], strokes: [], cornerRadius: 5 }), // 0:9
  node('FRAME', P, { name: 'Grid', layoutMode: 'GRID', width: 50, height: 50 }), // 0:10
  node('GROUP', P, { name: 'Group', width: 50, height: 50 }), // 0:11
  node('RECTANGLE', '0:14', { name: 'emoji \u{1F600}', width: 30, height: 20, independentCorners: true, topLeftRadius: 3, topRightRadius: 3, bottomLeftRadius: 3, bottomRightRadius: 3 }) // 0:12
]
GRADIENTS.forEach((paint, index) => {
  CSS_WORLD.push(node('RECTANGLE', P, { name: `g${index}`, width: 100 + index, height: 60, fills: [withPaint(paint, index % 4 === 3 ? { opacity: 0.5 } : {})] }))
})
const CSS_IDS = ['0:1', '0:2', '0:6', '0:7', '0:8', '0:9', '0:10', '0:11', '0:12', '0:13', '0:14', '0:15', ...GRADIENTS.map((_, i) => `0:${16 + i}`), '9:9']
const cssCalls = (): Op[] => [
  tool('get_css', { id: '0:6' }),
  tool('get_css', { id: '0:2' }),
  tool('get_css', { id: '0:1' }),
  ...CSS_IDS.map((id) => tool('get_css', { id })),
  tool('get_css', { id: '0:2', depth: 0 }),
  tool('get_css', { id: '0:2', depth: 1 }),
  tool('get_css', { id: '0:6', depth: -1 }),
  tool('get_css', { id: '0:6', depth: 1.5 }),
  ...[0, 1, 10, 30, 60, 100, 150, 250, 400, 700, 1000, 3000, 20000, 50000, -5].map((max_bytes) => tool('get_css', { id: '0:2', max_bytes })),
  ...[60, 120, 200, 400, 900].map((max_bytes) => tool('get_css', { ids: ['0:6', '0:13', '0:14', '9:9'].slice(0, 3), max_bytes })),
  tool('get_css', { ids: ['0:6', '0:13', '0:14'], max_bytes: 130 }),
  tool('get_css', { ids: ['0:6', '9:9'] }),
  tool('get_css', { ids: ['0:14', '0:6', '0:7'], depth: 0 }),
  tool('get_css', { ids: [] }),
  tool('get_css', { ids: ['0:6'], id: '0:7' }),
  tool('get_css'),
  tool('get_css', {}),
  tool('get_css', { id: '' }),
  tool('get_css', { id: '9:9' }),
  tool('get_css', { id: '0:6', depth: 'x' }),
  tool('get_css', { id: '0:6', max_bytes: '300' }),
  tool('get_css', { id: '0:6', extra: 1 }),
  tool('get_css', { id: 3 })
]
add(...CSS_WORLD, ...cssCalls())
add({ op: 'setDocumentColorSpace', colorSpace: 'display-p3', mode: 'assign' }, ...CSS_WORLD, ...cssCalls())
add(
  ...CSS_WORLD,
  tool('set_visible', { id: '0:11', visible: true }),
  tool('get_css', { id: '0:6' }),
  tool('set_opacity', { id: '0:6', opacity: 1 }),
  tool('set_layout', { id: '0:6', direction: 'HORIZONTAL', padding: '4 8', gap: 3 }),
  tool('get_css', { id: '0:6' })
)
const cssRandom = prng(SEED + 14)
for (let w = 0; w < 40; w++) {
  const { ops, ids } = randomWorld(cssRandom, 8 + Math.floor(cssRandom() * 12))
  const calls: Op[] = []
  for (const id of ids) if (cssRandom() < 0.6) calls.push(tool('get_css', { id, ...(cssRandom() < 0.3 ? { depth: pickFrom(cssRandom, [0, 1, 2, 9]) } : {}), ...(cssRandom() < 0.4 ? { max_bytes: pickFrom(cssRandom, [40, 90, 150, 300, 800]) } : {}) }))
  calls.push(tool('get_css', { ids: ids.slice(0, 4), ...(cssRandom() < 0.5 ? { max_bytes: pickFrom(cssRandom, [60, 200, 500]) } : {}) }))
  scripts.push([...START, ...(w % 4 === 3 ? [{ op: 'setDocumentColorSpace', colorSpace: 'display-p3', mode: 'assign' } as Op] : []), ...ops, ...calls, ...END])
}
const cssUi = prng(SEED + 15)
for (let w = 0; w < 30; w++) {
  const ops = uiWorld(cssUi)
  const calls: Op[] = [tool('get_css', { id: '0:2' }), tool('get_css', { id: '0:2', max_bytes: 300 }), tool('get_css', { id: '0:6', depth: 2 })]
  for (let k = 0; k < 4; k++) calls.push(tool('get_css', { id: `0:${3 + Math.floor(cssUi() * ops.length)}` }))
  scripts.push([...START, ...ops, ...calls, ...END])
}

// 11. Lane E10c, group 1: vectors, paths, connectors, slots, instance swaps and styles.
const VNET = JSON.stringify({ vertices: [{ x: 0, y: 0 }, { x: 40, y: 0 }, { x: 20, y: 30 }], segments: [{ start: 0, end: 1 }, { start: 1, end: 2, tangentStart: { x: 5, y: 5 }, tangentEnd: { x: -5, y: 0 } }, { start: 2, end: 0 }], regions: [{ windingRule: 'NONZERO', loops: [[0, 1, 2]] }] })
const VNET_OPEN = JSON.stringify({ vertices: [{ x: 10, y: 10 }, { x: 50, y: 30 }], segments: [{ start: 0, end: 1 }] })
const VNET_BADS = [
  'not json', '', '   ', '[]', 'null', '5', '{}', '{"vertices":[]}', '{"vertices":[],"segments":[]}',
  '{"vertices":[{"x":0,"y":0}],"segments":[{"start":0,"end":3}]}',
  '{"vertices":[{"x":0,"y":0},{"x":1,"y":1}],"segments":[{"start":0,"end":0}]}',
  '{"vertices":[{"x":0,"y":0},{"x":1,"y":1}],"segments":[{"start":0.5,"end":1}]}',
  '{"vertices":[{"x":"a","y":0}],"segments":[]}',
  '{"vertices":[{"x":0,"y":0},{"x":1,"y":1}],"segments":[{"start":0,"end":1,"tangentStart":{"x":1}}]}',
  '{"vertices":[{"x":0,"y":0},{"x":1,"y":1}],"segments":[{"start":0,"end":1}],"regions":[{"windingRule":"X","loops":[[0]]}]}',
  '{"vertices":[{"x":0,"y":0},{"x":1,"y":1}],"segments":[{"start":0,"end":1}],"regions":[{"windingRule":"NONZERO","loops":[[0,1]]}]}',
  '{"vertices":[{"x":0,"y":0},{"x":1,"y":1},{"x":2,"y":0}],"segments":[{"start":0,"end":1},{"start":1,"end":2}],"regions":[{"windingRule":"EVENODD","loops":[[0,1]]}]}',
  '{"vertices":[{"x":0,"y":0,"handleMirroring":"BAD"}],"segments":[]}',
  '{"vertices":[{"x":0,"y":0,"strokeCap":5}],"segments":[]}',
  '{"vertices":"x","segments":[]}',
  '{"vertices":[{"x":1e999,"y":0}],"segments":[]}'
]
const VNET_OKS = [
  VNET, VNET_OPEN,
  '{"vertices":[{"x":0,"y":0,"cornerRadius":4,"strokeCap":"ROUND","strokeJoin":"MITER","handleMirroring":"ANGLE"},{"x":10,"y":0},{"x":10,"y":10}],"segments":[{"start":0,"end":1},{"start":1,"end":2},{"start":2,"end":0}],"regions":[{"windingRule":"EVENODD","loops":[[0,1,2]]}],"extra":1}',
  '{"vertices":[],"segments":[],"regions":[]}',
  '{"vertices":[{"x":5,"y":5}],"segments":[]}',
  '  {"vertices":[{"x":-5,"y":-5},{"x":5,"y":5}],"segments":[{"start":0,"end":1}]}  '
]
const SVG_PATHS = [
  'M0 0 L100 0 L50 80 Z', 'm10 10 l20 0 l0 20 z', '  M 5 5 H 25 V 45 Z  ', 'M0 0 C 20 -20 40 20 60 0', 'M0 0 Q 30 40 60 0 T 120 0', 'M10 10 A 20 20 0 1 1 50 10',
  'M0 0 L10 10 M20 20 L40 10 Z', 'M5 5', 'M5 5 L5 5', 'M0 0 H 10', 'M0 0 V 10', 'M', 'M0 0 L', 'M0 0 X 5', 'M09 1', 'M0 0 L10 10 L10 0 Z M3 3 L6 3 L6 6 Z', 'M-10 -20 L30 40',
  'M0 0 S 10 10 20 0', 'M1e2 1e2 L2e2 3e2',, 'M0 0 L 10 10 L 20 0 L 0 0'
]
const createVectorCases: Op[] = [
  {}, { name: 'V' }, { name: '' }, { name: 'Vec', x: '4', y: ' 5 ' },
  ...SVG_PATHS.map((path) => ({ path })),
  ...VNET_OKS.map((path) => ({ path })),
  ...VNET_BADS.map((path) => ({ path })),
  { path: SVG_PATHS[0], fill: '#ff0000' }, { path: SVG_PATHS[0], fill: 'red', stroke: '#00f' }, { path: SVG_PATHS[0], stroke: '#00f', stroke_weight: 3 },
  { path: SVG_PATHS[0], stroke: 'oklch(0.7 0.1 200)', stroke_weight: '2.5' }, { path: SVG_PATHS[0], fill: 'nope' }, { path: SVG_PATHS[0], stroke: 'nope', fill: '#fff' }, { fill: 'color(display-p3 1 0 0)' },
  { path: 'bad', fill: 'nope' }, { fill: '' }, { path: SVG_PATHS[1], fill: '#00ff0080', stroke: '#112233', stroke_weight: 0 }
]
for (const args of createVectorCases) add(tool('create_vector', { x: 1, y: 2, ...args }), tool('get_node', { id: '0:3' }))
add(tool('create_vector'), tool('create_vector', {}), tool('create_vector', { x: 1 }), tool('create_vector', { x: 1, y: 'a' }), tool('create_vector', { x: 1, y: 2, extra: 1 }), tool('create_vector', { x: 1, y: 2, path: 5 }), tool('create_vector', { x: 1, y: 2, fill: 5 }), tool('create_vector', { x: 1, y: 2, stroke_weight: 'x' }), tool('create_vector', { x: 1, y: 2, parent_id: 5 }))
add({ op: 'setDocumentColorSpace', colorSpace: 'display-p3', mode: 'assign' }, tool('create_vector', { x: 1, y: 2, path: SVG_PATHS[0], fill: 'color(display-p3 1 0 0)', stroke: '#abc' }), tool('get_node', { id: '0:3' }))
// parents: a frame, a group, a missing id, an auto layout frame, a component, an instance.
add(
  node('FRAME', P, { name: 'F', width: 100, height: 100 }), // 0:3
  node('FRAME', P, { name: 'Stack', width: 100, height: 100, layoutMode: 'VERTICAL', itemSpacing: 4 }), // 0:4
  node('COMPONENT', P, { name: 'Comp', width: 50, height: 50 }), // 0:5
  node('FRAME', '0:5', { name: 'Inside', width: 20, height: 20 }), // 0:6
  tool('create_instance', { component_id: '0:5' }), // 0:7
  tool('create_vector', { x: 3, y: 4, path: SVG_PATHS[0], parent_id: '0:3' }),
  tool('create_vector', { x: 3, y: 4, path: VNET, parent_id: '0:4', fill: '#f00' }),
  tool('create_vector', { x: 3, y: 4, parent_id: '0:5' }),
  tool('create_vector', { x: 3, y: 4, parent_id: '0:6' }),
  tool('create_vector', { x: 3, y: 4, parent_id: '0:7' }),
  tool('create_vector', { x: 3, y: 4, parent_id: '0:7', path: SVG_PATHS[1], stroke: '#000' }),
  tool('create_vector', { x: 3, y: 4, parent_id: '9:9' }),
  tool('create_vector', { x: 3, y: 4, parent_id: '' }),
  tool('create_vector', { x: 3, y: 4, parent_id: '0:2' }),
  tool('get_page_tree', {})
)
// path tools on made vectors and on plain layers.
const PATH_WORLD: Op[] = [
  node('FRAME', P, { name: 'Plain', width: 40, height: 40 }), // 0:3
  tool('create_vector', { x: 10, y: 20, path: 'M0 0 L100 0 L50 80 Z' }), // 0:4
  tool('create_vector', { x: 0, y: 0, path: VNET }), // 0:5
  tool('create_vector', { x: 5, y: 5, path: VNET_OPEN, fill: '#0f0', stroke: '#000' }), // 0:6
  tool('create_vector', { x: 5, y: 5 }), // 0:7
  node('VECTOR', P, { name: 'Raw', x: 1, y: 2, width: 30, height: 20, vectorNetwork: JSON.parse(VNET_OPEN), fillGeometry: [{ windingRule: 'NONZERO', commandsBlob: { $bytes: [1, 0, 0, 0, 0, 0, 0, 0, 0] } }] }), // 0:8
  node('VECTOR', P, { name: 'Region', x: 1, y: 2, width: 40, height: 30, vectorNetwork: JSON.parse(VNET), fillGeometry: [{ windingRule: 'EVENODD', commandsBlob: { $bytes: [1, 0, 0, 0, 0, 0, 0, 0, 0] } }], cornerRadius: 3 }), // 0:9
  node('VECTOR', P, { name: 'TwoRegions', x: 1, y: 2, width: 40, height: 30, vectorNetwork: JSON.parse(VNET), fillGeometry: [{ windingRule: 'EVENODD', commandsBlob: { $bytes: [] } }, { windingRule: 'NONZERO', commandsBlob: { $bytes: [] } }] }) // 0:10
]
const PATH_IDS = ['0:3', '0:4', '0:5', '0:6', '0:7', '0:8', '0:9', '0:10', '9:9', '0:1', '0:2']
for (const id of PATH_IDS) add(...PATH_WORLD, tool('path_get', { id }), tool('path_scale', { id, factor: 2 }), tool('path_get', { id }), tool('path_flip', { id, axis: 'horizontal' }), tool('path_flip', { id, axis: 'vertical' }), tool('path_move', { id, dx: 5, dy: -3 }), tool('path_get', { id }), tool('get_node', { id }))
add(
  ...PATH_WORLD,
  ...[0, 1, 0.5, -1, '3', ' 2 ', 1e-3, 1e155].flatMap((factor): Op[] => [tool('path_scale', { id: '0:4', factor }), tool('path_get', { id: '0:4' })]),
  ...VNET_OKS.flatMap((path): Op[] => [tool('path_set', { id: '0:6', path }), tool('path_get', { id: '0:6' }), tool('get_node', { id: '0:6' })]),
  ...VNET_BADS.map((path): Op => tool('path_set', { id: '0:5', path })),
  tool('path_set', { id: '9:9', path: VNET }), tool('path_set', { id: '0:3', path: VNET }), tool('path_set', { id: '0:8', path: VNET }), tool('path_set', { id: '0:9', path: VNET_OPEN }), tool('path_set', { id: '0:10', path: VNET }), tool('path_set', { id: '0:10', path: VNET_OPEN }),
  tool('path_get', { id: '0:8' }), tool('path_get', { id: '0:9' }), tool('path_get', { id: '0:10' }), tool('get_node', { id: '0:10' }),
  tool('path_move', { id: '0:8', dx: 1e308, dy: 1e308 }), tool('path_move', { id: '0:8', dx: 1e308, dy: 1e308 }), tool('path_get', { id: '0:8' }),
  tool('path_get'), tool('path_get', {}), tool('path_get', { id: 5 }), tool('path_get', { id: '0:4', extra: 1 }),
  tool('path_set', { id: '0:4' }), tool('path_set', { id: '0:4', path: 5 }), tool('path_scale', { id: '0:4' }), tool('path_scale', { id: '0:4', factor: 'x' }), tool('path_flip', { id: '0:4', axis: 'diagonal' }), tool('path_flip', { id: '0:4' }), tool('path_move', { id: '0:4', dx: 1 }), tool('path_move', { id: '0:4', dy: 'a', dx: 2 }),
  { op: 'updateNode', id: '0:4', changes: { locked: true } }, tool('path_move', { id: '0:4', dx: 1, dy: 1 }), tool('path_get', { id: '0:4' })
)
// connectors.
const CONN_WORLD: Op[] = [
  node('FRAME', P, { name: 'A', x: 0, y: 0, width: 100, height: 60 }), // 0:3
  node('FRAME', P, { name: 'B', x: 300, y: 100, width: 80, height: 80 }), // 0:4
  node('RECTANGLE', '0:3', { name: 'InA', x: 10, y: 10, width: 20, height: 20 }), // 0:5
  node('SECTION', P, { name: 'Sec', x: 600, y: 0, width: 200, height: 200 }), // 0:6
  node('FRAME', '0:6', { name: 'InSec', x: 10, y: 10, width: 50, height: 50 }) // 0:7
]
const connectorCases: Op[] = [
  {}, { start: { id: '0:3' }, end: { id: '0:4' } }, { start: { id: '0:3', magnet: 'RIGHT' }, end: { id: '0:4', magnet: 'LEFT' } },
  { start: { id: '0:3' }, end: { id: '0:4' }, line_type: 'STRAIGHT' }, { start: { id: '0:3', magnet: 'TOP' }, end: { id: '0:4' }, line_type: 'STRAIGHT' },
  { start: { id: '0:3' }, end: { id: '0:4' }, line_type: 'CURVED' }, { start: { id: '0:3' }, end: { id: '0:4' }, line_type: 'ELBOWED', start_cap: 'TRIANGLE_FILLED', end_cap: 'NONE' },
  { start: { x: 10, y: 20 }, end: { x: 200, y: '50' } }, { start: { x: 10 }, end: { y: 5 } }, { start: { id: '0:3' }, end: { x: 400, y: 400 }, end_cap: 'DIAMOND_FILLED', start_cap: 'CIRCLE_FILLED' },
  { start: { id: '0:5' }, end: { id: '0:7' } }, { start: { id: '0:3' }, end: { id: '0:3' } }, { start: { id: '9:9' }, end: { id: '0:4' } }, { start: { id: '0:3' }, end: { id: '0:2' } },
  { start: { id: '0:3', magnet: 'CENTER' }, end: { id: '0:4', magnet: 'AUTO' }, name: 'Link' }, { start: { id: '0:3' }, end: { id: '0:4' }, name: '' },
  { start: { id: '0:6', magnet: 'BOTTOM' }, end: { id: '0:7' }, start_cap: 'ARROW_EQUILATERAL', end_cap: 'ARROW_LINES' },
  { start: { id: '0:3', magnet: 'NOPE' } }, { start: { id: '0:3', x: 1 }, end: { id: 5 } }, { start: 5 }, { start: null }, { start: [] }, { line_type: 'DIAGONAL' }, { start_cap: 'ERD_ONE' }, { end_cap: 'X' }, { name: 5 }, { extra: 1 },
  { label: '' }
]
for (const args of connectorCases) add(...CONN_WORLD, tool('create_connector', args), tool('get_node', { id: '0:8' }), tool('node_move', { id: '0:3', x: 50, y: 50 }), tool('get_node', { id: '0:8' }))
add(...CONN_WORLD, tool('create_connector', { start: { id: '0:3' }, end: { id: '0:4' } }), tool('create_connector', { start: { id: '0:3' }, end: { id: '0:4' }, line_type: 'STRAIGHT' }), tool('delete_node', { id: '0:3' }), tool('get_page_tree', {}))
// A connector with a label sets its text, which needs a loaded font (the font host is milestone 3): not recorded.
// slots and instance swaps.
const SLOT_WORLD: Op[] = [
  node('COMPONENT', P, { name: 'Card', width: 200, height: 100 }), // 0:3
  node('FRAME', '0:3', { name: 'Body', width: 100, height: 50 }), // 0:4
  node('FRAME', '0:4', { name: 'Deep', width: 20, height: 20 }), // 0:5
  node('FRAME', P, { name: 'Loose', width: 50, height: 50 }), // 0:6
  node('COMPONENT', P, { name: 'Row', width: 100, height: 20 }), // 0:7
  node('COMPONENT', P, { name: 'Row2', width: 100, height: 20 }), // 0:8
  node('RECTANGLE', '0:3', { name: 'Rect', width: 10, height: 10 }), // 0:9
  node('FRAME', '0:3', { name: ' ', width: 10, height: 10 }), // 0:10
  node('FRAME', '0:3', { name: 'Body', width: 10, height: 10 }) // 0:11
]
const slotCases: Op[] = [
  { id: '0:4' }, { id: '0:5' }, { id: '0:6' }, { id: '0:9' }, { id: '0:3' }, { id: '9:9' }, { id: '0:10' }, { id: '0:11' },
  { id: '0:4', preferred_ids: ['0:7', '0:8'] }, { id: '0:4', preferred_ids: [] }, { id: '0:4', preferred_ids: ['0:6'] }, { id: '0:4', preferred_ids: ['9:9'] },
  { id: '0:4', preferred_only: true }, { id: '0:4', preferred_only: false, min_children: 1, max_children: 3 }, { id: '0:4', min_children: 3, max_children: 1 },
  { id: '0:4', min_children: '2' }, { id: '0:4', max_children: null }, { id: '0:4', min_children: null }, { id: '0:4', min_children: 0, max_children: 1 },
  { id: '0:4', min_children: -1 }, { id: '0:4', max_children: 0 }, { id: '0:4', min_children: 1.5 }, { id: '0:4', preferred_ids: ['0:7'], preferred_only: true, min_children: 2, max_children: 2 },
  { id: '0:6', preferred_ids: ['0:7'] }, { id: '0:6', min_children: 5, max_children: 2 }, {}, { id: 5 }, { id: '0:4', extra: 1 }, { id: '0:4', preferred_ids: 'x' }, { id: '0:4', preferred_only: 'yes' }
]
for (const args of slotCases) add(...SLOT_WORLD, tool('create_slot', args), tool('get_node', { id: '0:3' }), tool('get_node', { id: '0:4' }))
add(...SLOT_WORLD, tool('create_slot', { id: '0:4' }), tool('create_slot', { id: '0:4', preferred_ids: ['0:7'] }), tool('create_slot', { id: '0:4', max_children: 4 }), tool('create_slot', { id: '0:4', min_children: 5 }), tool('create_slot', { id: '0:4', max_children: null, min_children: 5 }), tool('create_slot', { id: '0:10' }), tool('create_slot', { id: '0:11' }), tool('get_node', { id: '0:3' }), tool('create_instance', { component_id: '0:3' }), tool('get_page_tree', {}))
// expose_instance_swap: a component holding instances of other components.
const SWAP_WORLD: Op[] = [
  node('COMPONENT', P, { name: 'Icon A', width: 20, height: 20 }), // 0:3
  node('COMPONENT', P, { name: 'Icon B', width: 20, height: 20 }), // 0:4
  node('COMPONENT', P, { name: 'Button', width: 100, height: 40 }), // 0:5
  node('FRAME', P, { name: 'Loose', width: 100, height: 40 }), // 0:6
  tool('create_instance', { component_id: '0:3' }), // 0:7 (on the page)
  tool('reparent_node', { id: '0:7', parent_id: '0:5' }),
  tool('create_instance', { component_id: '0:3' }), // 0:8
  tool('reparent_node', { id: '0:8', parent_id: '0:5' }),
  tool('create_instance', { component_id: '0:4' }), // 0:9
  tool('reparent_node', { id: '0:9', parent_id: '0:6' }),
  tool('create_instance', { component_id: '0:4' }) // 0:10 (on the page)
]
const swapCases: Op[] = [
  { instance_ids: ['0:7'], candidate_ids: ['0:3', '0:4'] }, { instance_ids: ['0:7', '0:8'], candidate_ids: ['0:3'], property_name: 'Icon' }, { instance_ids: ['0:7'], candidate_ids: ['0:3'], property_name: '  Spaced  ' },
  { instance_ids: ['0:7'], candidate_ids: ['0:3'], property_name: '' }, { instance_ids: ['0:7'], candidate_ids: ['0:3'], property_name: '   ' }, { instance_ids: ['0:7', '0:7'], candidate_ids: ['0:3'] }, { instance_ids: ['0:7'], candidate_ids: ['0:3', '0:3'] },
  { instance_ids: ['0:6'], candidate_ids: ['0:3'] }, { instance_ids: ['0:3'], candidate_ids: ['0:3'] }, { instance_ids: ['0:7'], candidate_ids: ['0:6'] }, { instance_ids: ['0:7'], candidate_ids: ['0:5', '0:3'] },
  { instance_ids: ['0:9'], candidate_ids: ['0:3'] }, { instance_ids: ['0:10'], candidate_ids: ['0:3'] }, { instance_ids: ['0:7', '0:9'], candidate_ids: ['0:3'] }, { instance_ids: ['0:7', '0:10'], candidate_ids: ['0:3'] },
  { instance_ids: ['9:9'], candidate_ids: ['0:3'] }, { instance_ids: ['0:7'], candidate_ids: ['9:9'] }, { instance_ids: ['0:7', '9:9'], candidate_ids: ['0:3'] }, { instance_ids: [], candidate_ids: ['0:3'] }, { instance_ids: ['0:7'], candidate_ids: [] },
  { instance_ids: ['0:7'] }, { candidate_ids: ['0:3'] }, { instance_ids: '0:7', candidate_ids: ['0:3'] }, { instance_ids: ['0:7'], candidate_ids: ['0:3'], property_name: 5 }, { instance_ids: ['0:7'], candidate_ids: ['0:3'], extra: 1 }
]
for (const args of swapCases) add(...SWAP_WORLD, tool('expose_instance_swap', args), tool('get_node', { id: '0:5' }), tool('get_node', { id: '0:7' }))
add(...SWAP_WORLD, tool('expose_instance_swap', { instance_ids: ['0:7'], candidate_ids: ['0:3'] }), tool('expose_instance_swap', { instance_ids: ['0:8'], candidate_ids: ['0:3', '0:4'] }), tool('expose_instance_swap', { instance_ids: ['0:7'], candidate_ids: ['0:4'] }), tool('expose_instance_swap', { instance_ids: ['0:8'], candidate_ids: ['0:4'] }), tool('get_node', { id: '0:5' }))
// styles.
for (const args of [undefined, {}, { id: 'swiss-grid' }, { id: 'terminal' }, { id: 'warm-organic' }, { id: 'nope' }, { id: '' }, { id: 5 }, { query: 'calm health app' }, { query: 'dark crypto dashboard' }, { query: 'xyz' }, { query: '' }, { query: '  ' }, { query: 'a b' }, { query: 'Neon-night TERMINAL' }, { query: 'ÄÖ ünï' }, { query: 'poster' },
  { appearance: 'dark' }, { appearance: 'light' }, { appearance: 'both' }, { appearance: 'dark', query: 'minimal' }, { appearance: 'light', query: 'luxury noir' }, { id: 'terminal', query: 'x' }, { extra: 1 }, { query: 5 }, { query: 'editorial serif magazine' }, { query: 'fintech banking payments' }, { query: 'kids playful' }, { query: 'museum architecture' }])
  add(tool('get_style', args))
for (const id of ['editorial-serif', 'scholarly', 'poster-bold', 'luxury-noir', 'architectural-mono', 'soft-minimal', 'enterprise-trust', 'analytics-console', 'bento-showcase', 'nordic-light', 'wellness-calm', 'fintech-night', 'neo-brutalist', 'playful-pop', 'frosted-aurora', 'neon-night', 'risograph-print', 'sketchbook']) add(tool('get_style', { id }))
add({ op: 'toolTable', names: ['create_vector', 'create_connector', 'create_slot', 'expose_instance_swap', 'path_get', 'path_set', 'path_scale', 'path_flip', 'path_move', 'get_style'] })
for (const name of ['create_vector', 'create_connector', 'create_slot', 'expose_instance_swap', 'path_set', 'path_scale', 'path_move', 'get_style']) add({ op: 'toolSchema', name })

// 12. Lane E10c, group 2: the variables tools and token bindings.
// Ids: collection 0:3 (mode 0:4), brand 0:5, space 0:6, label 0:7, flag 0:8, frame 0:9, rect 0:10.
const VAR_WORLD: Op[] = [
  tool('create_collection', { name: 'Colors' }),
  tool('create_variable', { name: 'brand', type: 'COLOR', collection_id: '0:3', value: '#4F46E5' }),
  tool('create_variable', { name: 'space/md', type: 'FLOAT', collection_id: '0:3', value: '16' }),
  tool('create_variable', { name: 'label', type: 'STRING', collection_id: '0:3', value: 'Hello' }),
  tool('create_variable', { name: 'flag', type: 'BOOLEAN', collection_id: '0:3', value: 'true' }),
  node('FRAME', P, { name: 'Box', width: 100, height: 60, fills: [solid(1, 1, 1)], strokes: [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, weight: 1, align: 'INSIDE' }], layoutMode: 'HORIZONTAL', itemSpacing: 4, effects: [{ type: 'DROP_SHADOW', color: { r: 0, g: 0, b: 0, a: 0.25 }, offset: { x: 0, y: 4 }, radius: 8, spread: 1, visible: true }] }),
  node('RECTANGLE', '0:9', { name: 'Rect', width: 20, height: 20, cornerRadius: 4, fills: [solid(0.5, 0.5, 0.5)] })
]
const VAR_TYPES = ['COLOR', 'FLOAT', 'STRING', 'BOOLEAN']
add(...VAR_WORLD, tool('list_variables'), tool('list_variables', {}), ...VAR_TYPES.map((type) => tool('list_variables', { type })), tool('list_variables', { type: 'EASING' }), tool('list_variables', { type: 5 }), tool('list_variables', { extra: 1 }))
add(...VAR_WORLD, ...['0:5', '0:6', '0:7', '0:8', '0:3', '9:9', '', 'x'].map((id) => tool('get_variable', { id })), tool('get_variable'), tool('get_variable', { id: 5 }), tool('get_variable', { id: '0:5', extra: 1 }))
add(...VAR_WORLD, ...['brand', 'BRAND', 'Space', 'a', '/', '', 'zzz', 'İ', 'ß'].map((query) => tool('find_variables', { query })), ...VAR_TYPES.map((type) => tool('find_variables', { query: 'a', type })), tool('find_variables'), tool('find_variables', { query: 5 }), tool('find_variables', { query: 'a', type: 'X' }))
add(...VAR_WORLD, tool('list_collections'), tool('list_collections', { x: 1 }), tool('get_collection', { id: '0:3' }), tool('get_collection', { id: '0:4' }), tool('get_collection', { id: '9:9' }), tool('get_collection'), tool('get_collection', { id: 5 }),
  tool('create_collection', { name: 'Second' }), tool('create_collection', { name: '' }), tool('create_collection', { name: 'Second' }), tool('create_collection'), tool('create_collection', { name: 5 }), tool('list_collections'),
  tool('get_collection', { id: '0:15' }), tool('delete_collection', { id: '0:15' }), tool('delete_collection', { id: '0:15' }), tool('delete_collection', { id: '9:9' }), tool('delete_collection'), tool('list_collections'), tool('get_collection', { id: '0:15' }),
  tool('delete_collection', { id: '0:3' }), tool('list_variables'), tool('get_variable', { id: '0:5' }), tool('get_node', { id: '0:9' }), tool('list_collections'))
const COLOR_TEXTS = ['#fff', '#FF0000', 'red', 'rgb(10, 20, 30)', 'rgba(10, 20, 30, 0.5)', 'oklch(0.7 0.1 200)', 'color(display-p3 1 0 0)', 'hsl(120 50% 50%)', 'nope', '', ' ', '#12', 'transparent', '#abcd']
const FLOAT_TEXTS = ['1.5', '0', '-3', 'abc', '', ' 12 ', '0x10', '1e3', 'Infinity', '-Infinity', 'NaN', '1e400', '0b11', '.5', '5.', '1_0', '12px']
const BOOL_TEXTS = ['true', 'false', 'TRUE', 'x', '', '1']
const STRING_TEXTS = ['', 'x', 'a b', 'é', '{"a":1}']
const createVariableCases: Op[] = [
  ...COLOR_TEXTS.map((value) => ({ name: 'c', type: 'COLOR', collection_id: '0:3', value })),
  ...FLOAT_TEXTS.map((value) => ({ name: 'f', type: 'FLOAT', collection_id: '0:3', value })),
  ...BOOL_TEXTS.map((value) => ({ name: 'b', type: 'BOOLEAN', collection_id: '0:3', value })),
  ...STRING_TEXTS.map((value) => ({ name: 's', type: 'STRING', collection_id: '0:3', value })),
  ...VAR_TYPES.map((type) => ({ name: 'novalue', type, collection_id: '0:3' })),
  { name: '', type: 'COLOR', collection_id: '0:3' }, { name: 'a.b', type: 'COLOR', collection_id: '0:3' }, { name: 'a{b', type: 'COLOR', collection_id: '0:3' }, { name: 'a}b', type: 'COLOR', collection_id: '0:3' },
  { name: 'brand', type: 'COLOR', collection_id: '0:3' }, { name: 'brand', type: 'FLOAT', collection_id: '0:3' }, { name: 'x', type: 'COLOR', collection_id: '9:9' }, { name: 'x', type: 'COLOR', collection_id: '0:5' }, { name: 'x', type: 'COLOR', collection_id: '' },
  { name: '', type: 'COLOR', collection_id: '9:9' }, { name: 'x', type: 'COLOR', collection_id: '9:9', value: 'nope' }, { name: 'x', type: 'FLOAT', collection_id: '9:9', value: 'abc' },
  { name: 'x', type: 'EASING', collection_id: '0:3' }, { name: 'x', type: 'COLOR' }, { name: 'x', collection_id: '0:3' }, { type: 'COLOR', collection_id: '0:3' }, { name: 'x', type: 'COLOR', collection_id: '0:3', extra: 1 }, { name: 5, type: 'COLOR', collection_id: '0:3' }, { name: 'x', type: 'COLOR', collection_id: '0:3', value: 5 }
]
for (const args of createVariableCases) add(...VAR_WORLD, tool('create_variable', args), tool('get_variable', { id: '0:11' }), tool('list_variables'))
add(...VAR_WORLD, tool('create_variable', { name: 'brand', type: 'COLOR', collection_id: '0:3' }), tool('create_variable', { name: 'brand2', type: 'COLOR', collection_id: '0:3', value: '#000' }), tool('create_variable', { name: 'brand2', type: 'COLOR', collection_id: '0:3', value: '#000' }), tool('list_variables'))
add({ op: 'setDocumentColorSpace', colorSpace: 'display-p3', mode: 'assign' }, ...VAR_WORLD.slice(0, 2), tool('create_variable', { name: 'p3', type: 'COLOR', collection_id: '0:3', value: 'color(display-p3 1 0 0)' }), tool('set_variable', { id: '0:5', mode: '0:4', value: '#ff8800' }), tool('get_variable', { id: '0:5' }), tool('get_variable', { id: '0:6' }))
const setVariableCases: Op[] = [
  ...COLOR_TEXTS.map((value) => ({ id: '0:5', mode: '0:4', value })),
  ...FLOAT_TEXTS.map((value) => ({ id: '0:6', mode: '0:4', value })),
  ...BOOL_TEXTS.map((value) => ({ id: '0:8', mode: '0:4', value })),
  ...STRING_TEXTS.map((value) => ({ id: '0:7', mode: '0:4', value })),
  { id: '0:5', mode: '9:9', value: '#fff' }, { id: '0:5', mode: '', value: '#fff' }, { id: '9:9', mode: '0:4', value: '#fff' }, { id: '0:3', mode: '0:4', value: '#fff' }, { id: '0:5', mode: '9:9', value: 'nope' }, { id: '0:6', mode: '9:9', value: 'abc' },
  { id: '0:5', mode: '0:4' }, { id: '0:5', value: '#fff' }, { mode: '0:4', value: '#fff' }, { id: '0:5', mode: '0:4', value: 5 }, { id: '0:5', mode: '0:4', value: '#fff', extra: 1 }
]
for (const args of setVariableCases) add(...VAR_WORLD, tool('set_variable', args), tool('get_variable', { id: String(args.id ?? '0:5') }))
add(...VAR_WORLD, tool('bind_variable', { node_id: '0:9', field: 'opacity', variable_id: '0:6' }), tool('set_variable', { id: '0:6', mode: '0:4', value: '0.5' }), tool('get_node', { id: '0:9' }), tool('bind_variable', { node_id: '0:9', field: 'fills/0/color', variable_id: '0:5' }), tool('set_variable', { id: '0:5', mode: '0:4', value: '#ff0000' }), tool('get_node', { id: '0:9' }), tool('get_css', { id: '0:9' }))
add(...VAR_WORLD, tool('bind_variable', { node_id: '0:9', field: 'itemSpacing', variable_id: '0:6' }), tool('set_variable', { id: '0:6', mode: '0:4', value: '40' }), tool('get_node', { id: '0:9' }), tool('delete_variable', { id: '0:6' }), tool('get_node', { id: '0:9' }), tool('list_variables'), tool('get_variable', { id: '0:6' }), tool('delete_variable', { id: '0:6' }), tool('delete_variable', { id: '9:9' }), tool('delete_variable'), tool('delete_variable', { id: 5 }), tool('delete_variable', { id: '0:3' }))
// bind_variable and unbind_variable.
const bindCases: Array<[string, string, string]> = [
  ['0:9', 'opacity', '0:6'], ['0:9', 'width', '0:6'], ['0:9', 'height', '0:6'], ['0:9', 'itemSpacing', '0:6'], ['0:9', 'paddingLeft', '0:6'], ['0:9', 'cornerRadius', '0:6'], ['0:9', 'topLeftRadius', '0:6'], ['0:9', 'strokeWeight', '0:6'], ['0:9', 'rotation', '0:6'], ['0:9', 'x', '0:6'], ['0:9', 'y', '0:6'],
  ['0:9', 'minWidth', '0:6'], ['0:9', 'borderTopWeight', '0:6'], ['0:9', 'counterAxisSpacing', '0:6'], ['0:9', 'visible', '0:8'], ['0:9', 'visible', '0:7'], ['0:9', 'visible', '0:6'], ['0:9', 'text', '0:7'], ['0:9', 'text', '0:6'], ['0:9', 'fontFamily', '0:7'], ['0:9', 'fontSize', '0:6'],
  ['0:9', 'fills/0/color', '0:5'], ['0:9', 'fills/1/color', '0:5'], ['0:9', 'fills/0/color', '0:6'], ['0:9', 'strokes/0/color', '0:5'], ['0:9', 'strokes/3/color', '0:5'], ['0:9', 'effects/0/radius', '0:6'], ['0:9', 'effects/0/spread', '0:6'], ['0:9', 'effects/0/x', '0:6'], ['0:9', 'effects/0/y', '0:6'], ['0:9', 'effects/0/color', '0:5'], ['0:9', 'effects/5/color', '0:5'], ['0:9', 'effects/0/color', '0:6'],
  ['0:9', 'layoutGrids/0/numSections', '0:6'], ['0:9', 'layoutGrids/0/offset', '0:6'], ['0:9', 'layoutGrids/0/sectionSize', '0:6'], ['0:9', 'layoutGrids/0/gutterSize', '0:6'], ['0:9', 'nope', '0:6'], ['0:9', '', '0:6'], ['0:9', 'fills', '0:5'], ['0:9', 'opacity', '0:5'], ['0:9', 'opacity', '0:7'], ['0:9', 'opacity', '0:8'],
  ['0:10', 'opacity', '0:6'], ['0:10', 'cornerRadius', '0:6'], ['0:10', 'itemSpacing', '0:6'], ['0:10', 'fills/0/color', '0:5'], ['0:10', 'topRightRadius', '0:6'], ['0:10', 'width', '0:6'],
  ['9:9', 'opacity', '0:6'], ['0:9', 'opacity', '9:9'], ['0:9', 'opacity', '0:3'], ['0:2', 'opacity', '0:6'], ['0:1', 'opacity', '0:6'], ['', 'opacity', '0:6']
]
for (const [node_id, field, variable_id] of bindCases)
  add(...VAR_WORLD, tool('bind_variable', { node_id, field, variable_id }), tool('get_node', { id: '0:9' }), tool('get_node', { id: '0:10' }), tool('unbind_variable', { node_id, field }), tool('unbind_variable', { node_id, field }), tool('get_node', { id: '0:9' }))
add(...VAR_WORLD, tool('bind_variable'), tool('bind_variable', {}), tool('bind_variable', { node_id: '0:9' }), tool('bind_variable', { node_id: '0:9', field: 'opacity' }), tool('bind_variable', { node_id: '0:9', field: 'opacity', variable_id: '0:6', extra: 1 }), tool('bind_variable', { node_id: 5, field: 'opacity', variable_id: '0:6' }),
  tool('unbind_variable'), tool('unbind_variable', { node_id: '0:9' }), tool('unbind_variable', { node_id: '0:9', field: 'opacity', extra: 1 }), tool('unbind_variable', { node_id: '0:9', field: 5 }),
  tool('unbind_variable', { node_id: '9:9', field: 'opacity' }), tool('bind_variable', { node_id: '0:9', field: '__proto__', variable_id: '0:6' }), tool('bind_variable', { node_id: '0:9', field: 'toString', variable_id: '0:6' }))
// A bound frame inside a main component and its instance, a locked layer, and bound auto layout gaps.
add(...VAR_WORLD, node('COMPONENT', P, { name: 'Comp', width: 50, height: 50, layoutMode: 'HORIZONTAL' }), tool('create_instance', { component_id: '0:11' }), tool('bind_variable', { node_id: '0:11', field: 'itemSpacing', variable_id: '0:6' }), tool('get_node', { id: '0:12' }), tool('bind_variable', { node_id: '0:12', field: 'itemSpacing', variable_id: '0:6' }), tool('unbind_variable', { node_id: '0:12', field: 'itemSpacing' }), tool('set_variable', { id: '0:6', mode: '0:4', value: '3' }), tool('get_node', { id: '0:12' }))
add(...VAR_WORLD, { op: 'updateNode', id: '0:9', changes: { locked: true } }, tool('bind_variable', { node_id: '0:9', field: 'opacity', variable_id: '0:6' }), tool('unbind_variable', { node_id: '0:9', field: 'opacity' }))
// A field name every object inherits is `in` `boundVariables`, so the unbind succeeds without
// removing anything and only marks the layer edited.
add(
  ...VAR_WORLD,
  tool('bind_variable', { node_id: '0:9', field: 'opacity', variable_id: '0:6' }),
  tool('unbind_variable', { node_id: '0:9', field: 'toString' }),
  tool('unbind_variable', { node_id: '0:9', field: 'constructor' }),
  tool('unbind_variable', { node_id: '0:9', field: '__proto__' }),
  tool('unbind_variable', { node_id: '0:9', field: 'valueOf' }),
  tool('get_node', { id: '0:9' }),
  { op: 'editorState' },
  { op: 'editorEventLog' }
)
add(...VAR_WORLD, tool('unbind_variable', { node_id: '0:10', field: 'hasOwnProperty' }), tool('unbind_variable', { node_id: '0:10', field: 'toLocaleString' }), { op: 'undoAction' }, tool('get_node', { id: '0:10' }))

// 13. Lane E10c, group 2: set_fill, set_stroke and set_image_fill.
// Ids: Colors 0:3 (mode 0:4), color/brand 0:5, size 0:6, Second 0:7 (mode 0:8), aliasy 0:9, frame 0:10, line 0:11, rect 0:12.
const FILL_WORLD: Op[] = [
  tool('create_collection', { name: 'Colors' }),
  tool('create_variable', { name: 'color/brand', type: 'COLOR', collection_id: '0:3', value: '#4F46E5' }),
  tool('create_variable', { name: 'size', type: 'FLOAT', collection_id: '0:3', value: '4' }),
  tool('create_collection', { name: 'Second' }),
  tool('create_variable', { name: 'aliasy', type: 'COLOR', collection_id: '0:3', value: '#123456' }),
  node('FRAME', P, { name: 'Box', width: 100, height: 60, fills: [solid(1, 1, 1)] }),
  node('LINE', P, { name: 'Rule', width: 80 }),
  node('RECTANGLE', P, { name: 'Dot', width: 0, height: 0 })
]
const TWIN_WORLD: Op[] = [...FILL_WORLD, tool('create_variable', { name: 'color/brand', type: 'COLOR', collection_id: '0:7', value: '#00FF00' })]
const ALIAS_WORLD: Op[] = [...FILL_WORLD, { op: 'editorUpdateVariableValue', id: '0:9', modeId: '0:4', value: { aliasId: '0:5' } }]
const fillCases: Op[] = [
  { color: '#fff' }, { color: 'red' }, { color: 'rgba(1, 2, 3, 0.5)' }, { color: 'color(display-p3 1 0 0 / 0.5)' }, { color: 'nope' }, { color: '' }, { color: 'oklch(0.7 0.1 200)' },
  {}, { gradient: 'top-bottom' }, { gradient: 'left-right', color: '#f00' }, { gradient: 'top-bottom', color: '#f00', color_end: '#00f' }, { gradient: 'bottom-top', color: '#f00', color_end: '#00f' },
  { gradient: 'left-right', color: '#f00', color_end: '#00f' }, { gradient: 'right-left', color: '#f00', color_end: '#00f' }, { gradient: 'left-right', color: '#f00', color_end: 'nope' }, { gradient: 'left-right', color: 'nope', color_end: '#00f' },
  { gradient: 'left-right', color: '#f00', color_end: '' }, { color: '#f00', color_end: '#00f' },
  { color: 'var(--color/brand)' }, { color: 'var( --color/brand )' }, { color: 'var(--color/brand, #fff)' }, { color: 'var(--color/brand, rgb(1, 2, 3))' }, { color: 'var(--size)' }, { color: 'var(--nope)' }, { color: 'var(--aliasy)' },
  { color: 'var(--)' }, { color: 'var()' }, { color: 'var(--a,b' }, { color: 'var(--color/brand)\n' }, { color: 'VAR(--color/brand)' }, { color: 'var(--color/brand,\n)' }, { color: 'var(--color/(brand))' },
  { gradient: 'left-right', color: 'var(--color/brand)', color_end: '#00f' }, { gradient: 'left-right', color: '#f00', color_end: 'var(--color/brand)' }, { gradient: 'left-right', color: 'var(--a)', color_end: 'var(--b)' }, { gradient: 'top-bottom', color: 'var(--color/brand)' },
  { gradient: 'linear-gradient(180deg, #FF0000 0%, #0000FF 100%)' }, { gradient: 'linear-gradient(90deg, #f00, #00f)' }, { gradient: 'linear-gradient(45deg, #f00 10%, #0f0, #00f 90%)' }, { gradient: 'linear-gradient(0deg, red, blue)' },
  { gradient: 'linear-gradient(-30deg, #f00, #0f0, #00f)' }, { gradient: 'linear-gradient(12.5deg, rgba(255, 0, 0, 0.5) 0%, rgb(0, 0, 255) 50.5%)' }, { gradient: 'linear-gradient(270deg, #f00 20%, #00f)' }, { gradient: 'linear-gradient(135deg, #a, #b)' },
  { gradient: 'LINEAR-GRADIENT(180deg, #f00, #00f)' }, { gradient: '  linear-gradient(180deg, #f00, #00f)  ' }, { gradient: 'linear-gradient(180DEG, #f00, #00f)' }, { gradient: 'linear-gradient(#f00, #00f)' }, { gradient: 'linear-gradient(180deg, #f00)' }, { gradient: 'linear-gradient(180deg)' }, { gradient: 'linear-gradient(180deg,)' },
  { gradient: 'linear-gradient(180deg, var(--color/brand), #00f)' }, { gradient: 'linear-gradient(180deg, VAR(--x) 10%, #00f)' }, { gradient: 'linear-gradient(180deg, #f00 0%, nope 100%)' }, { gradient: 'linear-gradient(180deg, #f00 5, #00f)' },
  { gradient: 'diamond-gradient(#f00, #00f)' }, { gradient: 'diamond-gradient(#f00 0%, #0f0 40%, #00f 100%)' }, { gradient: 'diamond-gradient(#f00)' }, { gradient: 'diamond-gradient(180deg, #f00, #00f)' },
  { gradient: 'radial-gradient(#f00, #00f)' }, { gradient: 'conic-gradient(#f00, #00f)' }, { gradient: 'nonsense' }, { gradient: '' },
  { gradient: 'linear-gradient(180deg, #f00, #00f)', color: '#fff' }, { gradient: 'linear-gradient(180deg, #f00, #00f)', color_end: '#fff' }, { gradient: 'bogus', color: '#fff' },
  { gradient: 'linear-gradient(90deg, rgb(255, 0, 0), color(display-p3 0 1 0) 50%, #00f)' }, { gradient: 'linear-gradient(180deg, "a,b" 0%, #00f)' }, { gradient: "linear-gradient(180deg, 'x' , #00f)" }, { gradient: 'linear-gradient(180deg, #f00 25%, #0f0, #00f, #fff 100%)' },
  { color: 5 }, { color: '#fff', extra: 1 }, { gradient: 5, color: '#fff' }, { gradient: 'diagonal', color: '#fff' }, { color_end: 5 }
]
for (const args of fillCases) add(...FILL_WORLD, tool('set_fill', { id: '0:10', ...args }), tool('get_node', { id: '0:10' }), tool('get_css', { id: '0:10' }))
for (const args of [{ color: 'var(--color/brand)' }, { color: 'var(--color/brand, #fff)' }, { gradient: 'left-right', color: 'var(--color/brand)', color_end: '#fff' }, { color: 'var(--size)' }]) add(...TWIN_WORLD, tool('set_fill', { id: '0:10', ...args }), tool('get_node', { id: '0:10' }))
for (const args of [{ color: 'var(--aliasy)' }, { color: 'var(--color/brand)' }]) add(...ALIAS_WORLD, tool('set_fill', { id: '0:10', ...args }), tool('get_node', { id: '0:10' }), tool('get_variable', { id: '0:9' }))
for (const id of ['0:11', '0:12', '0:3', '0:2', '0:1', '9:9', '']) add(...FILL_WORLD, tool('set_fill', { id, gradient: 'linear-gradient(180deg, #f00, #00f)' }), tool('set_fill', { id, color: '#f00' }), tool('set_fill', { id, color: 'var(--color/brand)' }), tool('set_fill', { id, gradient: 'top-bottom', color: '#f00', color_end: '#00f' }), tool('get_node', { id }))
add(...FILL_WORLD, tool('set_fill'), tool('set_fill', {}), tool('set_fill', { id: 5, color: '#fff' }), tool('set_fill', { id: '0:10', color: 'var(--color/brand)' }), tool('set_variable', { id: '0:5', mode: '0:4', value: '#ff0000' }), tool('get_node', { id: '0:10' }), tool('set_fill', { id: '0:10', color: '#00ff00' }), tool('get_node', { id: '0:10' }), tool('set_fill', { id: '0:10', color: 'var(--color/brand)' }), tool('delete_variable', { id: '0:5' }), tool('set_fill', { id: '0:10', color: 'var(--color/brand)' }), tool('get_node', { id: '0:10' }))
add({ op: 'setDocumentColorSpace', colorSpace: 'display-p3', mode: 'assign' }, ...FILL_WORLD, tool('set_fill', { id: '0:10', color: 'color(display-p3 1 0 0)' }), tool('set_fill', { id: '0:10', color: 'var(--color/brand)' }), tool('set_fill', { id: '0:10', gradient: 'linear-gradient(180deg, #f00, #00f)' }), tool('get_node', { id: '0:10' }), tool('set_stroke', { id: '0:10', color: 'color(display-p3 0 1 0)' }), tool('get_node', { id: '0:10' }))
// set_stroke.
const strokeCases: Op[] = [
  { color: '#000' }, { color: 'red', weight: 3 }, { color: 'rgba(0, 0, 0, 0.5)', weight: 0.1 }, { color: '#000', weight: 0.05 }, { color: '#000', weight: 0 }, { color: '#000', weight: '2.5' }, { color: '#000', weight: 'x' }, { color: '#000', weight: -1 },
  { color: '#000', align: 'CENTER' }, { color: '#000', align: 'OUTSIDE' }, { color: '#000', align: 'INSIDE', weight: 2 }, { color: '#000', align: 'MIDDLE' }, { color: 'nope' }, { color: '' }, { color: 'color(display-p3 1 0 0 / 0.5)' }, { color: 'oklch(0.7 0.1 200)' }, { color: 'var(--color/brand)' },
  {}, { color: 5 }, { color: '#000', extra: 1 }, { color: '#000', weight: null }, { color: '#000', align: null }
]
for (const args of strokeCases) add(...FILL_WORLD, tool('set_stroke', { id: '0:10', ...args }), tool('get_node', { id: '0:10' }))
for (const id of ['0:11', '0:12', '0:3', '0:2', '9:9', '']) add(...FILL_WORLD, tool('set_stroke', { id, color: '#000' }), tool('set_stroke', { id, color: 'nope' }), tool('get_node', { id }))
add(...FILL_WORLD, tool('set_stroke'), tool('set_stroke', { id: 5, color: '#000' }), tool('set_stroke', { id: '0:10', color: '#f00' }), tool('set_stroke', { id: '0:10', color: '#00f', weight: 4, align: 'OUTSIDE' }), tool('get_node', { id: '0:10' }), { op: 'updateNode', id: '0:10', changes: { locked: true } }, tool('set_stroke', { id: '0:10', color: '#0f0' }), tool('set_fill', { id: '0:10', color: '#0f0' }))
// set_image_fill.
const PNG = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=='
const imageCases: Op[] = [
  { image_data: PNG }, { image_data: PNG, scale_mode: 'FILL' }, { image_data: PNG, scale_mode: 'FIT' }, { image_data: PNG, scale_mode: 'CROP' }, { image_data: PNG, scale_mode: 'TILE' }, { image_data: PNG, scale_mode: 'STRETCH' }, { image_data: PNG, scale_mode: 'ZOOM' },
  { image_data: PNG.replace(/=+$/, '') }, { image_data: PNG.replace(/\+/g, '-').replace(/\//g, '_') }, { image_data: ` ${PNG.slice(0, 20)}\n${PNG.slice(20)} ` }, { image_data: 'QUJDRA' }, { image_data: 'QUJDRA==' }, { image_data: 'QUJDR' }, { image_data: 'Q' }, { image_data: 'QUJD=' }, { image_data: 'QUJD===' },
  { image_data: '' }, { image_data: '   ' }, { image_data: '!!!!' }, { image_data: 'QU JD' }, { image_data: 'QUJD+_' }, { image_data: 'é' }, { image_data: 'QUJD RA==' }, { image_data: 'AAAA' }, { image_data: 'AA==' }, { image_data: 'A' },
  {}, { image_data: PNG, url: 'data:image/png;base64,' + PNG }, { url: '' }, { image_data: 5 }, { image_data: PNG, extra: 1 }, { image_data: PNG, scale_mode: 5 }
]
for (const args of imageCases) add(...FILL_WORLD, tool('set_image_fill', { id: '0:10', ...args }), tool('get_node', { id: '0:10' }))
for (const id of ['0:11', '0:12', '0:3', '0:2', '9:9', '']) add(...FILL_WORLD, tool('set_image_fill', { id, image_data: PNG }), tool('set_image_fill', { id }), tool('get_node', { id }))
add(...FILL_WORLD, tool('set_image_fill'), tool('set_image_fill', { id: 5, image_data: PNG }), tool('set_image_fill', { id: '0:10', image_data: PNG }), tool('set_image_fill', { id: '0:12', image_data: PNG, scale_mode: 'TILE' }), tool('set_image_fill', { id: '0:10', image_data: PNG }), tool('get_page_tree', {}), { op: 'toolTable', names: ['set_fill', 'set_stroke', 'set_image_fill', 'list_variables', 'get_variable', 'find_variables', 'list_collections', 'get_collection', 'create_collection', 'delete_collection', 'create_variable', 'set_variable', 'delete_variable', 'bind_variable', 'unbind_variable'] })
for (const name of ['set_fill', 'set_stroke', 'set_image_fill', 'list_variables', 'find_variables', 'create_variable', 'set_variable', 'bind_variable', 'unbind_variable', 'get_collection']) add({ op: 'toolSchema', name })
// set_image_fill over a URL (`figma.createImageAsync` -> `figma-api/images.ts` `fetchImage`):
// data URIs are read by the fetch itself, HTTP(S) through the host `ImageFetch`, which the driver
// installs as `toolsCreate`'s `fetch` table. No case touches the live network.
const PNG_BYTES = Array.from(Buffer.from(PNG, 'base64'))
const URL_FETCH = {
  'https://img.test/one.png': { bytes: PNG_BYTES },
  'https://img.test/turned.png': { status: 200, bytes: PNG_BYTES, contentLength: PNG_BYTES.length },
  'https://img.test/missing.png': { status: 404 },
  'https://img.test/boom.png': { error: 'offline' },
  'https://img.test/huge.png': { contentLength: 70_000_000 },
  'https://img.test/huge-body.png': { status: 200 },
  'https://img.test/svg.png': { bytes: Array.from(Buffer.from('<svg xmlns="http://www.w3.org/2000/svg"/>')) }
}
const urlCreates = { op: 'toolsCreate', fetch: URL_FETCH } as Op
const urlCases: Op[] = [
  { url: 'data:image/png;base64,' + PNG },
  { url: 'data:;base64,' + PNG },
  { url: 'data:image/png;base64,' + PNG, scale_mode: 'STRETCH' },
  { url: 'data:image/png;base64,' + PNG, scale_mode: 'TILE' },
  { url: 'data:image/png,' + '%41' },
  { url: 'data:,' },
  { url: 'data:' },
  { url: 'DATA:image/png;base64,' + PNG },
  { url: 'data:image/png;base64,!!!!' },
  { url: 'data:image/png;base64,Q' },
  { url: 'data:image/png;base64,QQ' },
  { url: 'data:image/png;base64,QQ=' },
  { url: 'data:image/png;base64,Q Q ==' },
  { url: 'https://img.test/one.png' },
  { url: 'https://img.test/turned.png' },
  { url: 'https://img.test/one.png', scale_mode: 'STRETCH' },
  { url: 'https://img.test/missing.png' },
  { url: 'https://img.test/boom.png' },
  { url: 'https://img.test/huge.png' },
  { url: 'https://img.test/huge-body.png' },
  { url: 'https://img.test/svg.png' },
  { url: 'https://img.test/unknown.png' },
  { url: 'HTTP://IMG.TEST/one.png' },
  { url: 'ftp://img.test/one.png' },
  { url: 'foo' },
  { url: '//img.test/one.png' },
  { url: 5 },
  { url: null }
]
for (const args of urlCases)
  scripts.push([
    { op: 'editorCreate' },
    urlCreates,
    ...FILL_WORLD,
    tool('set_image_fill', { id: '0:10', ...args }),
    tool('get_node', { id: '0:10' })
  ])
// Without an editor, a tool answers "no editor" before its arguments are read.
scripts.push([
  { op: 'straße' },
  { op: 'toolsCreate', fetch: { a: { contentLength: './x/**/*.json' } } }
])
scripts.push([{ op: 'toolsCreate', fetch: { a: 'nope' } }])
scripts.push([
  { op: 'editorCreate' },
  urlCreates,
  ...FILL_WORLD,
  tool('set_image_fill', { id: '9:9', url: 'https://img.test/one.png' }),
  tool('set_image_fill', { id: '0:10', url: 'https://img.test/one.png' }),
  tool('delete_node', { id: '0:10' }),
  tool('set_image_fill', { id: '0:10', url: 'https://img.test/one.png' })
])
scripts.push([{ op: 'editorCreate' }, { op: 'toolsCreate', fetch: 5 }], [{ op: 'editorCreate' }, { op: 'toolsCreate', fetch: { a: 5 } }], [{ op: 'editorCreate' }, { op: 'toolsCreate', fetch: { a: { status: 'x' } } }], [{ op: 'editorCreate' }, { op: 'toolsCreate', fetch: { a: { bytes: [1, 300] } } }], [{ op: 'editorCreate' }, { op: 'toolsCreate', fetch: { a: { contentLength: 'x' } } }], [{ op: 'editorCreate' }, { op: 'toolsCreate', fetch: { a: { error: 5 } } }])

// 14. Lane E10c, group 3: get_jsx and diff_jsx over the design export (`design-jsx/src/export`).
// The readers are covered by the design-jsx parity; these scripts reach the assembly: the roots, the
// element tags, hidden and sliced layers, text children, declarations, refs, Reka elements, the
// truncation and the patch.
const JSX_COLLECTION: Op[] = [
  tool('create_collection', { name: 'Theme' }), // 0:3, mode 0:4
  tool('create_variable', { name: 'brand', type: 'COLOR', collection_id: '0:3', value: '#4F46E5' }), // 0:5
  tool('create_variable', { name: 'space', type: 'FLOAT', collection_id: '0:3', value: '16' }), // 0:6
  tool('create_variable', { name: 'on', type: 'BOOLEAN', collection_id: '0:3', value: 'true' }), // 0:7
  { op: 'createMode', collectionId: '0:3', name: 'Dark' }, // 0:8
  { op: 'updateVariable', id: '0:5', mutator: 'setValue', modeId: '0:8', value: { r: 0.1, g: 0.1, b: 0.1, a: 1 } },
  { op: 'updateVariable', id: '0:6', mutator: 'setValue', modeId: '0:8', value: 32 },
  { op: 'createVariable', name: 'accent', type: 'COLOR', collectionId: '0:3', value: { aliasId: '0:5' } } // 0:9
]
const JSX_VARS_WORLD: Op[] = [
  ...JSX_COLLECTION,
  node('FRAME', P, { name: 'Bound', width: 100, height: 60, fills: [solid(1, 1, 1)], layoutMode: 'HORIZONTAL', itemSpacing: 4, boundVariables: { 'fills/0/color': '0:5', itemSpacing: '0:6' } }), // 0:10
  node('RECTANGLE', '0:10', { name: 'Dot', width: 10, height: 10, fills: [solid(0, 0, 0)], strokes: [{ ...solid(0, 0, 0), weight: 1, align: 'INSIDE' }], boundVariables: { 'fills/0/color': '0:9', 'strokes/0/color': '0:5' } }), // 0:11
  node('FRAME', P, { name: 'Dark frame', width: 40, height: 40, variableModes: { '0:3': '0:8' } }) // 0:12
]
const JSX_TEXT_WORLD: Op[] = [
  node('FRAME', P, { name: 'Texts', width: 300, height: 200 }), // 0:3
  node('TEXT', '0:3', { name: 'Plain', text: 'Hello world', width: 80, height: 14 }), // 0:4
  node('TEXT', '0:3', { name: 'Lines', text: 'one\ntwo\n\nfour', width: 80, height: 14 }), // 0:5
  node('TEXT', '0:3', { name: 'Runs', text: 'Hello world', width: 80, height: 14, styleRuns: [{ start: 0, length: 5, style: { fontWeight: 700 } }, { start: 6, length: 5, style: { italic: true, fills: [solid(1, 0, 0)] } }] }), // 0:6
  node('TEXT', '0:3', { name: 'Para', text: 'a\nb', width: 80, height: 14, textParagraphs: [{ listType: 'ORDERED', indentation: 1, paragraphSpacing: 12 }, { listType: 'NONE', indentation: 0 }] }), // 0:7
  node('TEXT', '0:3', { name: 'Odd {x} <b> & "q"', text: 'say "hi" {x} <b> & \\ ok', width: 80, height: 14 }), // 0:8
  node('TEXT', '0:3', { name: 'Empty', text: '', width: 10, height: 14 }), // 0:9
  node('TEXT', '0:3', { name: 'Edge', text: '  padded  ', autoRename: false, width: 10, height: 14 }) // 0:10
]
const JSX_STRUCT_WORLD: Op[] = [
  node('FRAME', P, { name: 'Root', width: 400, height: 300, layoutMode: 'VERTICAL', itemSpacing: 8, fills: [solid(0.9, 0.9, 0.9)] }), // 0:3
  node('RECTANGLE', '0:3', { name: 'Rect', width: 40, height: 20 }), // 0:4
  node('ELLIPSE', '0:3', { name: 'Dot', width: 10, height: 10, visible: false }), // 0:5
  node('LINE', '0:3', { name: 'Rule', width: 80 }), // 0:6
  node('STAR', '0:3', { name: 'Star', width: 30, height: 30 }), // 0:7
  node('POLYGON', '0:3', { name: 'Poly', width: 30, height: 30 }), // 0:8
  node('GROUP', '0:3', { name: 'Grp', width: 50, height: 50 }), // 0:9
  node('RECTANGLE', '0:9', { name: 'In group', width: 20, height: 20, opacity: 0.5, rotation: 30 }), // 0:10
  node('SECTION', P, { name: 'Sec', x: 500, width: 200, height: 200 }), // 0:11
  node('FRAME', '0:11', { name: 'Inner', width: 80, height: 40 }), // 0:12
  tool('create_slice', { x: 0, y: 0, width: 10, height: 10, parent_id: '0:3' }), // 0:13
  tool('create_slice', { x: 0, y: 0, width: 10, height: 10 }), // 0:14 (on the page)
  node('FRAME', P, { name: 'Empty', width: 10, height: 10 }) // 0:15
]
const JSX_COMP_WORLD: Op[] = [
  node('COMPONENT', P, { name: 'Card', width: 200, height: 100 }), // 0:3
  node('RECTANGLE', '0:3', { name: 'Body', width: 100, height: 50 }), // 0:4
  node('COMPONENT', P, { name: 'Button', width: 100, height: 40 }), // 0:5
  node('COMPONENT', P, { name: 'Button hover', width: 100, height: 40 }), // 0:6
  tool('create_instance', { component_id: '0:3' }), // 0:7
  tool('create_instance', { component_id: '0:3' }), // 0:8
  tool('combine_as_variants', { ids: ['0:5', '0:6'] }), // 0:9 set
  node('RECTANGLE', P, { name: 'A', width: 20, height: 20 }), // 0:10
  node('ELLIPSE', P, { name: 'B', x: 10, width: 20, height: 20 }), // 0:11
  tool('boolean_union', { ids: ['0:10', '0:11'] }) // 0:12
]
const jsxIds = (ids: string[]): Op[] => ids.map((id) => tool('get_jsx', { id }))
const JSX_BAD: Op[] = [
  tool('get_jsx', { id: '9:9' }), tool('get_jsx', { id: '' }), tool('get_jsx'), tool('get_jsx', {}), tool('get_jsx', { id: 5 }), tool('get_jsx', { id: '0:2', extra: 1 }), tool('get_jsx', { id: '0:2', path: 'x' }), tool('get_jsx', { id: '0:2', path: 5 }), tool('get_jsx', 5),
  tool('diff_jsx'), tool('diff_jsx', {}), tool('diff_jsx', { from: '0:2' }), tool('diff_jsx', { to: '0:2' }), tool('diff_jsx', { from: 5, to: '0:2' }), tool('diff_jsx', { from: '9:9', to: '0:2' }), tool('diff_jsx', { from: '0:2', to: '9:9' }), tool('diff_jsx', { from: '9:9', to: '9:8' }), tool('diff_jsx', { from: '0:2', to: '0:2', extra: 1 })
]
add(...JSX_BAD)
// Image and video paints print from their fields, in the order the paint holds them: out (slice E10).
const JSX_CSS_WORLD = CSS_WORLD.slice(0, -3)
add(...JSX_CSS_WORLD, ...jsxIds(['0:1', '0:2', ...CSS_IDS.slice(2).filter((id) => !['0:28', '0:29', '0:30'].includes(id))]))
add({ op: 'setDocumentColorSpace', colorSpace: 'display-p3', mode: 'assign' }, ...JSX_CSS_WORLD, ...jsxIds(['0:2', '0:6', '0:7', '0:8', '0:16', '0:20', '0:25']))
add(...JSX_VARS_WORLD, ...jsxIds(['0:2', '0:10', '0:11', '0:12']), tool('diff_jsx', { from: '0:10', to: '0:12' }))
add({ op: 'setDocumentColorSpace', colorSpace: 'display-p3', mode: 'assign' }, ...JSX_VARS_WORLD, ...jsxIds(['0:2', '0:10']))
add(...JSX_VARS_WORLD, tool('delete_variable', { id: '0:6' }), ...jsxIds(['0:10']), tool('delete_collection', { id: '0:3' }), ...jsxIds(['0:10', '0:12']))
add(...JSX_TEXT_WORLD, ...jsxIds(['0:3', '0:4', '0:5', '0:6', '0:7', '0:8', '0:9', '0:10']), tool('diff_jsx', { from: '0:4', to: '0:6' }), tool('diff_jsx', { from: '0:5', to: '0:5' }))
add(...JSX_STRUCT_WORLD, ...jsxIds(['0:2', '0:3', '0:4', '0:5', '0:6', '0:7', '0:8', '0:9', '0:10', '0:11', '0:12', '0:13', '0:14', '0:15']), tool('diff_jsx', { from: '0:4', to: '0:5' }), tool('diff_jsx', { from: '0:15', to: '0:3' }), tool('diff_jsx', { from: '0:13', to: '0:15' }), tool('diff_jsx', { from: '0:13', to: '0:14' }))
add(...JSX_COMP_WORLD, ...jsxIds(['0:2', '0:3', '0:5', '0:7', '0:8', '0:9', '0:12']), tool('diff_jsx', { from: '0:7', to: '0:8' }), tool('diff_jsx', { from: '0:3', to: '0:7' }), tool('detach_instance', { ids: ['0:7'] }), ...jsxIds(['0:7']))
// Connectors joined by ref, and a shape with text.
const JSX_CONN_WORLD: Op[] = [
  node('FRAME', P, { name: 'Card', width: 100, height: 60 }), // 0:3
  node('FRAME', P, { name: 'Card', x: 300, width: 100, height: 60 }), // 0:4
  node('FRAME', P, { name: 'Other', x: 600, width: 100, height: 60 }), // 0:5
  tool('create_connector', { start: { id: '0:3' }, end: { id: '0:4' } }), // 0:6
  tool('create_connector', { start: { id: '0:4', magnet: 'TOP' }, end: { id: '0:5', magnet: 'LEFT' }, line_type: 'ELBOWED', end_cap: 'ARROW_LINES' }), // 0:9
  tool('create_connector', { start: { x: 0, y: 500 }, end: { x: 100, y: 600 } }), // free ends
  tool('create_connector', { start: { id: '0:3' }, end: { x: 100, y: 600 }, line_type: 'ELBOWED' })
]
add(...JSX_CONN_WORLD, ...jsxIds(['0:2', '0:3', '0:4', '0:6', '0:9']), tool('diff_jsx', { from: '0:3', to: '0:4' }))
add({ op: 'toolsCreate' }, { op: 'figmaCall', method: 'createShapeWithText', args: [] }, { op: 'figmaCall', method: 'createShapeWithText', args: [] }, ...jsxIds(['0:2', '0:3', '0:5']), tool('diff_jsx', { from: '0:3', to: '0:5' }))
// A page too large to return whole.
const JSX_BIG: Op[] = [node('FRAME', P, { name: 'Big', width: 800, height: 4000 }), ...Array.from({ length: 140 }, (_, i) => node('RECTANGLE', '0:3', { name: `Row ${i}`, x: i, y: i * 20, width: 100 + i, height: 18, fills: [solid(i / 140, 0.3, 0.6)], cornerRadius: i % 9 }))]
add(...JSX_BIG, tool('get_jsx', { id: '0:3' }), tool('get_jsx', { id: '0:4' }), tool('diff_jsx', { from: '0:3', to: '0:4' }), tool('diff_jsx', { from: '0:4', to: '0:5' }))
// A text with a lone surrogate, which get_jsx writes exactly.
add(node('TEXT', P, { name: 'Odd', text: 'a\uD800b', width: 80, height: 14 }), tool('get_jsx', { id: '0:3' }))
// Reka elements: a main component with a stored behaviour, its slot parts, text values and items.
const storeData = (key: string, value: unknown): Op => ({ pluginId: 'pairdraw', key, value: typeof value === 'string' ? value : JSON.stringify(value) })
const variantDef = (id: string, name: string, options: string[], defaultValue = options[0]): Op => ({ id, name, type: 'VARIANT', defaultValue, variantOptions: options })
const REKA_DEFS: Op[] = [
  variantDef('checked', 'Checked', ['On', 'Off'], 'Off'),
  variantDef('state', 'State', ['Rest', 'Hover', 'Disabled'], 'Rest'),
  { id: 'label#1:0', name: 'Label', type: 'TEXT', defaultValue: 'Go' },
  { id: 'flag#1:1', name: 'Flag', type: 'BOOLEAN', defaultValue: 'false' }
]
const slotRef = (id: string): Op => ({ componentPropertyReferences: [{ field: 'SLOT_CONTENT', propertyId: id }] })
const textRef: Op = { componentPropertyReferences: [{ field: 'TEXT', propertyId: 'label#1:0' }] }
const rekaBehaviour = (kind: string, extra: Op = {}): Op => ({ kind, booleans: {}, numbers: {}, parts: {}, texts: {}, ...extra })
const REKA_CASES: Array<[string, Op]> = [
  ['toggle', rekaBehaviour('toggle', { booleans: { value: { propertyId: 'checked', on: 'On', off: 'Off' } } })],
  ['checkbox', rekaBehaviour('checkbox', { booleans: { value: { propertyId: 'flag#1:1' }, disabled: { propertyId: 'state', on: 'Disabled', off: 'Rest' } }, parts: { indicator: 'slot#indicator' } })],
  ['switch', rekaBehaviour('switch', { booleans: { value: { propertyId: 'checked', on: 'On', off: 'Off' }, open: { propertyId: 'nope' } }, parts: { thumb: 'slot#thumb' }, states: { propertyId: 'state', rest: 'Rest', disabled: 'Disabled' } })],
  ['button', rekaBehaviour('button', { states: { propertyId: 'missing', rest: 'x' } })],
  ['slider', rekaBehaviour('slider', { numbers: { value: { min: 0, max: 100, step: 5, default: 25 } }, parts: { track: 'slot#track', range: 'slot#range', thumb: 'slot#thumb' } })],
  ['slider min only', rekaBehaviour('slider', { numbers: { value: { min: 1 } }, parts: { track: 'slot#track' } })],
  ['progress', rekaBehaviour('progress', { numbers: { value: { min: 0, max: 1, step: 0.1, default: 0 } }, parts: { track: 'slot#track', indicator: 'slot#indicator' } })],
  ['tabs', rekaBehaviour('tabs', { parts: { list: 'slot#list', panels: 'slot#panels' } })],
  ['collapsible', rekaBehaviour('collapsible', { booleans: { open: { propertyId: 'flag#1:1' } }, parts: { trigger: 'slot#trigger', content: 'slot#content' } })],
  ['accordion', rekaBehaviour('accordion', { parts: { items: 'slot#items', trigger: 'slot#trigger', content: 'slot#content' } })],
  ['radioGroup', rekaBehaviour('radioGroup', { parts: { items: 'slot#items', indicator: 'slot#indicator' } })],
  ['toggleGroup', rekaBehaviour('toggleGroup', { parts: { items: 'slot#items' } })],
  ['radio', rekaBehaviour('radio', { booleans: { value: { propertyId: 'flag#1:1' } } })],
  ['numberField', rekaBehaviour('numberField', { texts: { text: { propertyId: 'label#1:0' } }, numbers: { value: { min: 0, max: 9, step: 1 } }, parts: { increment: 'slot#increment', decrement: 'slot#decrement' } })],
  ['textField', rekaBehaviour('textField', { texts: { value: { propertyId: 'label#1:0' } } })],
  ['textarea', rekaBehaviour('textarea', { texts: { value: { propertyId: 'label#1:0' } }, booleans: { filled: { propertyId: 'flag#1:1' }, value: { propertyId: 'flag#1:1' } } })]
]
for (const [label, behaviour] of REKA_CASES) {
  const parts = Object.values((behaviour.parts as Record<string, string>) ?? {})
  add(
    node('COMPONENT', P, { name: 'Item', width: 10, height: 10 }), // 0:3
    node('COMPONENT', P, { name: `K ${label}`, width: 50, height: 30, componentPropertyDefinitions: REKA_DEFS, pluginData: [storeData('behaviour', behaviour)] }), // 0:4
    node('TEXT', '0:4', { name: 'Value', text: 'v', width: 10, height: 10, ...textRef }), // 0:5
    node('TEXT', '0:4', { name: 'Other', text: 'o', width: 10, height: 10 }), // 0:6
    ...parts.map((id) => node('FRAME', '0:4', { name: id.replace('slot#', 'S '), width: 10, height: 10, ...slotRef(id) })),
    ...parts.flatMap((_, i) => [tool('create_instance', { component_id: '0:3' }), tool('reparent_node', { id: `0:${7 + parts.length + i * 2}`, parent_id: `0:${7 + i}` })]),
    ...jsxIds(['0:4', '0:2']),
    tool('create_instance', { component_id: '0:4' }),
    ...jsxIds([`0:${7 + parts.length * 3}`, '0:2'])
  )
}
add({ op: 'toolTable', names: ['get_jsx', 'diff_jsx'] })
for (const name of ['get_jsx', 'diff_jsx']) add({ op: 'toolSchema', name })

// 15. Lane E10c, group 4: query_nodes over the XPath subset (`core-editor/src/e10/xpath.rs`).
// Ids: Page 1 is 0:2; Card 0:3 (children Title 0:4, Body 0:5, Hidden 0:6, Group 0:7 with Deep 0:8),
// Wide 0:9, Locked 0:10, Quote 0:11; page Second 0:12 with Other 0:13.
const XP_WORLD: Op[] = [
  node('FRAME', P, { name: 'Card', x: 5.5, y: 6, width: 200, height: 100, cornerRadius: 8, layoutMode: 'VERTICAL', itemSpacing: 12, paddingTop: 4, paddingLeft: 2, strokeWeight: 1, rotation: 15, blendMode: 'MULTIPLY' }), // 0:3
  node('TEXT', '0:3', { name: 'Title', text: 'Hello world', fontSize: 20, fontWeight: 700, lineHeight: { value: 150, unit: 'PERCENT' }, letterSpacing: { value: 5, unit: 'PERCENT' }, width: 80, height: 20 }), // 0:4
  node('TEXT', '0:3', { name: 'Body', text: 'it\'s "quoted"', fontSize: 12, lineHeight: { value: 18, unit: 'PIXELS' }, letterSpacing: { value: 1, unit: 'PIXELS' }, width: 50, height: 12 }), // 0:5
  node('RECTANGLE', '0:3', { name: 'Hidden', visible: false, opacity: 0.5, width: 10, height: 10 }), // 0:6
  node('GROUP', '0:3', { name: 'Group', width: 30, height: 30 }), // 0:7
  node('ELLIPSE', '0:7', { name: 'Deep', width: 30, height: 30 }), // 0:8
  node('FRAME', P, { name: 'Wide', x: 300, width: 400, height: 50 }), // 0:9
  node('RECTANGLE', P, { name: 'Locked', locked: true, width: 7, height: 9, cornerRadius: 0 }), // 0:10
  node('TEXT', P, { name: 'Quote\'s', text: '', width: 7, height: 9 }), // 0:11
  node('CANVAS', ROOT, { name: 'Second' }), // 0:12
  node('FRAME', '0:12', { name: 'Other', width: 60, height: 60 }) // 0:13
]
const XP_QUERIES = [
  '//FRAME', '//TEXT', '//*', '/*', '/', '//FRAME[@width < 300]', '//FRAME[@width >= 200]', '//FRAME[@width = 200]', '//FRAME[@width != 200]', '//*[@cornerRadius > 0]',
  "//TEXT[contains(@text, 'Hello')]", "//TEXT[starts-with(@name, 'Ti')]", "//TEXT[ends-with(@name, 'dy')]", "//COMPONENT[starts-with(@name, 'Button')]",
  '//Card', '//FRAME/TEXT', '//FRAME//ELLIPSE', '//GROUP/ELLIPSE', '//FRAME/GROUP/ELLIPSE', '/FRAME', '/FRAME/TEXT', 'FRAME', 'FRAME/TEXT', './FRAME', '.', '..', '//TEXT/..', '//ELLIPSE/../..', '//TEXT/parent::*',
  "//*[@id='0:3']//TEXT[not(ancestor-or-self::*[@visible='false'])]", "//*[@id='0:3']//*", "//*[@id='0:8']/ancestor::*", "//*[@id='0:8']/ancestor-or-self::FRAME", "//*[@id='0:8']/ancestor::*[1]",
  '//TEXT[1]', '//TEXT[2]', '//TEXT[3]', '//TEXT[last()]', '//TEXT[position() = 1]', '//*[position() > 3]', '//FRAME[2]', '(//TEXT)[2]', '(//TEXT)[last()]', '//TEXT[0]', '//TEXT[1.5]',
  '//*[@visible = false()]', "//*[@visible = 'false']", '//*[@visible = true()]', '//*[@locked = true()]', '//*[@locked]', '//*[not(@locked)]', '//*[@opacity < 1]', '//*[@opacity = 0.5]',
  '//*[@fontSize > 15]', '//*[@fontSize]', '//TEXT[@lineHeight = 30]', '//TEXT[@lineHeight = 18]', '//TEXT[@letterSpacing = 1]', '//TEXT[@letterSpacing = 1.0]', '//TEXT[@lineHeight > @fontSize]', '//TEXT[@lineHeight]',
  '//*[@layoutMode = "VERTICAL"]', '//*[@layoutMode]', '//*[@itemSpacing = 12]', '//*[@paddingTop = 4]', '//*[@paddingLeft = 2]', '//*[@strokeWeight]', '//*[@rotation > 10]', '//*[@blendMode = "MULTIPLY"]', '//*[@x = 5.5]', '//*[@y = 6]', '//*[@fontWeight = 700]', '//*[@fontFamily]', '//*[@textDirection]', '//*[@layoutDirection]',
  '//*[@name = "Title" or @name = "Body"]', '//*[@name = "Title" and @fontSize = 20]', '//*[@name = "Title" and @fontSize = 21]', '//*[@name = "A" or @name = "B" or @id = "0:9"]', '//*[not(@name = "Title")]', '//*[@name eq "Title"]', '//*[@width ne 10]', '//*[@width lt 10]', '//*[@width le 10]', '//*[@width gt 100]', '//*[@width ge 400]',
  '//TEXT[@text = ""]', '//TEXT[@text]', '//*[string-length(@name) > 5]', '//*[string-length() > 6]', '//*[normalize-space(@name) = "Card"]', '//*[lower-case(@name) = "card"]', '//*[upper-case(@name) = "CARD"]', '//*[concat(@name, "!") = "Card!"]', '//*[concat(@name, "-", @id) = "Card-0:3"]', '//*[substring(@name, 2) = "ard"]', '//*[substring(@name, 2, 2) = "ar"]', '//*[substring(@name, 0, 2) = "C"]', '//*[substring(@name, 1.5, 1.5) = "a"]',
  '//*[name() = "TEXT"]', '//*[local-name() = "GROUP"]', '//*[name(.) = "FRAME"]', '//*[count(*) > 1]', '//*[count(TEXT) = 2]', '//*[count(@*) > 20]', '//*[exists(TEXT)]', '//*[empty(*)]', '//*[boolean(@name)]', '//*[string(@width) = "200"]', '//*[number(@width) = 200]', '//*[number(@name) = 1]', '//*[true()]', '//*[false()]', '//*[string(.) = "x"]',
  '//FRAME | //TEXT', '//TEXT | //FRAME', '//FRAME | //FRAME', '//ELLIPSE | //GROUP | //RECTANGLE', '//*[@width + 1 = 201]', '//*[@width - 1 = 199]', '//*[@width * 2 = 400]', '//*[@width div 2 = 100]', '//*[@width mod 3 = 2]', '//*[-@width = -200]', '//*[@width + @height = 300]', '//*[@width > 10 + 20]', '//*[@width > (5, 300)]', '//*[@name = ("Card", "Wide")]', '//*[@id = ("0:3", "0:9")]',
  '//*[@width > "x"]', '//*[@name > 5]', '//*[@name = 5]', '//*[@visible = "x"]', '//*[@width = true()]',
  '//*[following-sibling::*]', '//*[preceding-sibling::*]', '//TEXT/following-sibling::RECTANGLE', '//GROUP/preceding-sibling::*[1]', '//GROUP/preceding-sibling::*[2]', '//TEXT/following-sibling::*[1]', '//*[@id="0:4"]/following-sibling::*', '//*[@id="0:3"]/child::TEXT', '//*[@id="0:3"]/descendant::*', '//*[@id="0:3"]/descendant-or-self::*', '//*[@id="0:3"]/self::FRAME', '//self::FRAME', '//*[self::TEXT or self::GROUP]',
  '//*[@id="0:3"]/@name', '//@name', '//*/@*', '//TEXT/@text', '@name', '//*[@id="0:3"]/attribute::name', '//FRAME[@*]', '//*[@*="Title"]',
  "//*[@name = 'Quote''s']", '//*[@name = "Quote\'s"]', "//*[@name = concat('Quote', \"'\", 's')]", '//*/text()', '//text()', '//node()', '//TEXT/node()', '//*[node()]', '//*[text()]', '//*[*]',
  '//COMPONENT', '//NOTHING', '//frame', '//Frame',
  // The sources of the errors fontoxpath words itself: the empty selector, a variable, a prefix.
  '', '$x', '//FRAME[$y]', '//a:b', '//*[@width = true()]', '//*[@width = "true"]', '//*[@visible = true()]', '//*[fn:contains(@name, "a")]',
  // Fontoxpath's XPST0003 text: its caret sits at the token the parser wanted, and its expectation
  // list depends on the position (a statement start, an operand after an operator, end of input).
  ' ', '//', '//FRAME[', '//FRAME[]', '//FRAME[@', '//FRAME[@x', '//FRAME[foo(', '//FRAME[foo()', '//FRAME[1]]', '//FRAME]', '//*[@x=1]] ',
  '//FRAME[@x=', '//FRAME[@x=]', '//FRAME[1 + ]', '//FRAME[1 +', '//*[@width =]', '//*[@width !=', "//*[@name = 'x]", '//*[@x == 1]',
  '(', ')', '(//FRAME', '(//FRAME))', '//FRAME)', '//*[@x = 1 and]', '//*[@x = 1 or]', '//*[string-length(@name) = ]',
  // Fontoxpath's XPST0017 text: a function called with an arity its registry does not hold, with
  // the signatures it suggests. `and` is an operator parsed as a function name: no suggestions.
  '//*[not()]', '//*[count()]', '//*[contains(@name)]', '//*[starts-with(@name)]', '//*[translate(@name)]',
  '//*[and(@x)]', '//*[substring()]', '//*[concat("a")]', '//*[name(1, 2)]', '//*[boolean()]',
  // A predicate that is a sequence of numbers is a list of positions.
  '//FRAME[1,2]', '//TEXT[1,2]', '//TEXT[2,3]', '//*[1,2,3]'
]
add(...XP_WORLD, ...XP_QUERIES.map((selector) => tool('query_nodes', { selector })))
add(...XP_WORLD, ...XP_QUERIES.slice(0, 40).map((selector) => tool('query_nodes', { selector, page: 'Second' })))
add(...XP_WORLD, tool('switch_page', { page: 'Second' }), ...XP_QUERIES.slice(0, 20).map((selector) => tool('query_nodes', { selector })), tool('query_nodes', { selector: '//*', page: 'Page 1' }))
add(
  ...XP_WORLD,
  tool('query_nodes', { selector: '//*', page: 'Nope' }), tool('query_nodes', { selector: '//*', page: '' }), tool('query_nodes', { selector: '//*', page: 5 }), tool('query_nodes', { selector: '//*', limit: 0 }), tool('query_nodes', { selector: '//*', limit: 1 }), tool('query_nodes', { selector: '//*', limit: 3 }), tool('query_nodes', { selector: '//*', limit: -1 }), tool('query_nodes', { selector: '//*', limit: 2.5 }), tool('query_nodes', { selector: '//*', limit: '2' }), tool('query_nodes', { selector: '//*', limit: 'x' }), tool('query_nodes', { selector: '//*', limit: 1000 }), tool('query_nodes', { selector: '//*', limit: 1e9 }),
  tool('query_nodes'), tool('query_nodes', {}), tool('query_nodes', { selector: 5 }), tool('query_nodes', { selector: null }), tool('query_nodes', { selector: '//*', extra: 1 }), tool('query_nodes', 5), tool('query_nodes', []),
  tool('delete_node', { id: '0:9' }), tool('query_nodes', { selector: '//FRAME' })
)
add({ op: 'toolTable', names: ['query_nodes'] }, { op: 'toolSchema', name: 'query_nodes' })

// 16. Lane E10d: the viewport tools (`tools/vector/viewport.ts`). Ids: Page 1 is 0:2; Far 0:3
// (x 10, y 20, w 100, h 50), Near 0:4 (x 200, y 0, w 50, h 50), Tall 0:5 (rotated 90, w 20, h 60),
// Dot 0:6, Locked 0:7.
const VIEW_WORLD: Op[] = [
  node('FRAME', P, { name: 'Far', x: 10, y: 20, width: 100, height: 50 }), // 0:3
  node('FRAME', P, { name: 'Near', x: 200, y: 0, width: 50, height: 50 }), // 0:4
  node('RECTANGLE', P, { name: 'Tall', x: -30, y: 5, width: 20, height: 60, rotation: 90 }), // 0:5
  node('ELLIPSE', P, { name: 'Dot', width: 0, height: 0 }), // 0:6
  node('RECTANGLE', P, { name: 'Locked', locked: true, width: 7, height: 9 }) // 0:7
]
add(
  ...VIEW_WORLD,
  tool('viewport_get'),
  tool('viewport_set', { x: 12, y: -4, zoom: 2 }),
  tool('viewport_get'),
  tool('viewport_set', { x: '3', y: '4', zoom: '0.5' }),
  tool('viewport_set', { x: 1, y: 2 }),
  tool('viewport_set', { x: 1, y: 2, zoom: 0 }),
  tool('viewport_set', { x: 1, y: 2, zoom: 0.01 }),
  tool('viewport_set', { x: 1, y: 2, zoom: 'zero' }),
  tool('viewport_set', { x: 1, y: 2, zoom: 1, extra: 1 }),
  tool('viewport_set'),
  tool('viewport_set', 5),
  { op: 'toolEvents' },
  tool('viewport_zoom_to_fit', { ids: ['0:3'] }),
  tool('viewport_get'),
  tool('viewport_zoom_to_fit', { ids: ['0:4', '0:5'] }),
  tool('viewport_zoom_to_fit', { ids: ['0:5'] }),
  tool('viewport_zoom_to_fit', { ids: ['0:6'] }),
  tool('viewport_zoom_to_fit', { ids: ['0:7'] }),
  tool('viewport_zoom_to_fit', { ids: ['0:3', '0:99'] }),
  tool('viewport_zoom_to_fit', { ids: ['0:99', '0:98'] }),
  tool('viewport_zoom_to_fit', { ids: [] }),
  tool('viewport_zoom_to_fit', {}),
  tool('viewport_zoom_to_fit'),
  tool('viewport_zoom_to_fit', { ids: '0:3' }),
  tool('viewport_zoom_to_fit', { ids: [5] }),
  tool('viewport_zoom_to_fit', { ids: ['0:3', '0:4'], extra: true }),
  tool('viewport_zoom_to_fit', 5),
  { op: 'toolEvents' },
  tool('delete_node', { id: '0:3' }),
  tool('viewport_zoom_to_fit', { ids: ['0:3', '0:4'] }),
  { op: 'toolEvents' }
)
add(
  ...VIEW_WORLD,
  tool('viewport_zoom_to_fit', { ids: ['0:3', '0:4', '0:5'] }),
  tool('viewport_get'),
  tool('viewport_set', { x: 0, y: 0, zoom: 1 }),
  tool('viewport_get')
)
add({ op: 'toolTable', names: ['viewport_get', 'viewport_set', 'viewport_zoom_to_fit'] })
for (const name of ['viewport_get', 'viewport_set', 'viewport_zoom_to_fit']) add({ op: 'toolSchema', name })

// 17. Lane E10d: lint and lint_fix (`tools/analyze/lint.ts`), on slice E7's linter. Ids: Page 1
// is 0:2; Card 0:3 (children Label 0:4, Button 0:5, Rectangle 1 0:6, Group 0:7, Empty 0:8),
// Hidden 0:9, Nested 0:10 with Inner 0:11.
const LINT_WORLD: Op[] = [
  node('FRAME', P, {
    name: 'Card',
    x: 10,
    y: 20,
    width: 300,
    height: 200,
    fills: [solid(1, 1, 1)],
    cornerRadius: 7,
    paddingTop: 3
  }), // 0:3
  node('TEXT', '0:3', {
    name: 'Label',
    text: 'Hello',
    fontSize: 9,
    x: 4,
    width: 50,
    height: 12,
    fills: [solid(0.9, 0.9, 0.9)]
  }), // 0:4
  node('RECTANGLE', '0:3', {
    name: 'Button',
    width: 10,
    height: 10,
    fills: [solid(0, 0, 0.8)]
  }), // 0:5
  node('RECTANGLE', '0:3', {
    name: 'Rectangle 1',
    x: 12.3,
    width: 100.5,
    height: 40
  }), // 0:6
  node('GROUP', '0:3', { name: 'Group', width: 20, height: 20 }), // 0:7
  node('FRAME', '0:3', { name: 'Empty' }), // 0:8
  node('ELLIPSE', P, { name: 'Hidden', visible: false, width: 5, height: 5 }), // 0:9
  node('FRAME', P, { name: 'Nested', width: 100, height: 100 }), // 0:10
  node('RECTANGLE', '0:10', { name: 'Inner', width: 20.5, height: 6 }), // 0:11
  node('FRAME', '0:11', { name: 'Deep', width: 20, height: 20 }) // 0:12
]
add(
  ...LINT_WORLD,
  tool('lint'),
  tool('lint', { limit: 2 }),
  tool('lint', { limit: 0 }),
  tool('lint', { limit: -1 }),
  tool('lint', { limit: 2.5 }),
  tool('lint', { limit: 'x' }),
  tool('lint', { limit: 1000 }),
  tool('lint', { preset: 'strict' }),
  tool('lint', { preset: 'accessibility' }),
  tool('lint', { preset: 'nope' }),
  tool('lint', { rules: ['no-groups'] }),
  tool('lint', { rules: ['no-groups', 'pixel-perfect'] }),
  tool('lint', { rules: [] }),
  tool('lint', { rules: ['nope'] }),
  tool('lint', { ids: ['0:3'] }),
  tool('lint', { ids: [] }),
  tool('lint', { ids: ['0:99'] }),
  tool('lint', { ids: ['0:3', '0:4'] }),
  tool('lint', { ids: [5] }),
  tool('lint', { extra: 1 }),
  tool('lint', 5),
  tool('delete_node', { id: '0:9' }),
  tool('lint', { preset: 'strict' }),
  { op: 'toolEvents' }
)
add(
  ...LINT_WORLD,
  tool('lint_fix'),
  tool('lint'),
  tool('lint', { preset: 'strict' })
)
add(
  ...LINT_WORLD,
  tool('lint_fix', { suggestions: true }),
  tool('lint'),
  tool('lint', { preset: 'strict' }),
  tool('lint', { preset: 'accessibility' })
)
add(
  ...LINT_WORLD,
  tool('lint_fix', { suggestions: false, ids: ['0:3'], rules: ['pixel-perfect'] }),
  tool('lint', { rules: ['pixel-perfect'] }),
  tool('lint_fix', { suggestions: true, ids: ['0:10'] }),
  tool('lint', { ids: ['0:10'] })
)
add(
  ...LINT_WORLD,
  tool('lint_fix', { suggestions: 'yes' }),
  tool('lint_fix', { ids: [] }),
  tool('lint_fix', { preset: 'nope' }),
  tool('lint_fix', { rules: ['nope'] }),
  tool('lint_fix', { extra: 1 }),
  tool('lint_fix', { suggestions: true, rules: [] }),
  tool('lint_fix', { limit: 1 }),
  { op: 'toolEvents' }
)
add({ op: 'toolTable', names: ['lint', 'lint_fix'] })
for (const name of ['lint', 'lint_fix']) add({ op: 'toolSchema', name })

// 18. Lane E10d: analyze_colors and analyze_typography (`tools/analyze/`). Ids: Page 1 is 0:2;
// collection 0:3 (mode 0:4), brand 0:5, ink 0:6; Card 0:7 (Label 0:8, Dot 0:9, Near 0:10,
// Hidden 0:11), Quote 0:12, Extra 0:13.
const ANALYZE_WORLD: Op[] = [
  tool('create_collection', { name: 'Colors' }), // 0:3
  tool('create_variable', { name: 'brand', type: 'COLOR', collection_id: '0:3', value: '#4F46E5' }), // 0:5
  tool('create_variable', { name: 'ink', type: 'COLOR', collection_id: '0:3', value: '#111111' }), // 0:6
  node('FRAME', P, {
    name: 'Card',
    width: 200,
    height: 120,
    fills: [solid(0.31, 0.27, 0.9)],
    strokes: [{ ...solid(0.07, 0.07, 0.07), weight: 1, align: 'INSIDE' }]
  }), // 0:7
  node('TEXT', '0:7', {
    name: 'Label',
    text: 'Hello',
    fontFamily: 'Inter',
    fontSize: 14,
    fontWeight: 600,
    lineHeight: { value: 150, unit: 'PERCENT' },
    width: 40,
    height: 20,
    fills: [solid(0.31, 0.27, 0.9)]
  }), // 0:8
  node('RECTANGLE', '0:7', {
    name: 'Dot',
    width: 10,
    height: 10,
    fills: [solid(0.31, 0.27, 0.9), solid(0.32, 0.27, 0.9)]
  }), // 0:9
  node('RECTANGLE', '0:7', {
    name: 'Near',
    width: 10,
    height: 10,
    fills: [solid(0.33, 0.28, 0.91)],
    strokes: [{ ...solid(0.31, 0.27, 0.9), weight: 1, align: 'INSIDE', visible: false }]
  }), // 0:10
  node('RECTANGLE', '0:7', {
    name: 'Hidden',
    width: 10,
    height: 10,
    fills: [{ ...solid(0.9, 0.1, 0.1), visible: false }]
  }), // 0:11
  node('TEXT', P, {
    name: 'Quote',
    text: 'World',
    fontFamily: 'Inter',
    fontSize: 14,
    fontWeight: 600,
    lineHeight: { value: 150, unit: 'PERCENT' },
    width: 40,
    height: 20
  }), // 0:12
  node('TEXT', P, {
    name: 'Extra',
    text: 'Third',
    fontFamily: 'Mono',
    fontSize: 12,
    fontWeight: 400,
    lineHeight: { value: 16, unit: 'PIXELS' },
    width: 30,
    height: 16
  }) // 0:13
]
add(
  ...ANALYZE_WORLD,
  tool('bind_variable', { node_id: '0:7', field: 'fills/0/color', variable_id: '0:5' }),
  tool('bind_variable', { node_id: '0:7', field: 'strokes/0/color', variable_id: '0:6' }),
  tool('analyze_colors'),
  tool('analyze_colors', { limit: 1 }),
  tool('analyze_colors', { limit: 0 }),
  tool('analyze_colors', { limit: -1 }),
  tool('analyze_colors', { limit: 2.5 }),
  tool('analyze_colors', { limit: 'x' }),
  tool('analyze_colors', { limit: 1000 }),
  tool('analyze_colors', { show_similar: true }),
  tool('analyze_colors', { show_similar: false }),
  tool('analyze_colors', { show_similar: 'yes' }),
  tool('analyze_colors', { show_similar: true, threshold: 1 }),
  tool('analyze_colors', { show_similar: true, threshold: 50 }),
  tool('analyze_colors', { show_similar: true, threshold: 0 }),
  tool('analyze_colors', { threshold: 'x' }),
  tool('analyze_colors', { extra: 1 }),
  tool('analyze_colors', 5),
  { op: 'toolEvents' }
)
add(
  ...ANALYZE_WORLD,
  tool('analyze_typography'),
  tool('analyze_typography', { limit: 1 }),
  tool('analyze_typography', { limit: 0 }),
  tool('analyze_typography', { limit: 'x' }),
  tool('analyze_typography', { group_by: 'family' }),
  tool('analyze_typography', { group_by: 'size' }),
  tool('analyze_typography', { group_by: 'weight' }),
  tool('analyze_typography', { group_by: 'x' }),
  tool('analyze_typography', { group_by: 'family', limit: 1 }),
  tool('analyze_typography', { extra: 1 }),
  tool('analyze_typography', 5),
  tool('delete_node', { id: '0:12' }),
  tool('analyze_typography'),
  { op: 'toolEvents' }
)
add({ op: 'toolTable', names: ['analyze_colors', 'analyze_typography'] })
for (const name of ['analyze_colors', 'analyze_typography']) add({ op: 'toolSchema', name })

// 19. `set_reactions`: the plugin shape checked, resolved and written (`figma-api/reactions.ts`).
const REACTIONS_WORLD: Op[] = [
  node('FRAME', P, { name: 'Home', x: 0, y: 0, width: 300, height: 200 }), // 0:3
  node('FRAME', P, { name: 'Detail', x: 400, y: 0, width: 300, height: 200 }), // 0:4
  node('RECTANGLE', '0:3', { name: 'Button', x: 10, y: 10, width: 80, height: 30 }), // 0:5
  node('COMPONENT_SET', P, { name: 'States', x: 0, y: 400, width: 200, height: 100 }), // 0:6
  node('COMPONENT', '0:6', { name: 'State=Default', width: 80, height: 30 }), // 0:7
  node('COMPONENT', '0:6', { name: 'State=Hover', width: 80, height: 30 }), // 0:8
  node('COMPONENT_SET', P, { name: 'Sizes', x: 400, y: 400, width: 200, height: 100 }), // 0:9
  node('COMPONENT', '0:9', { name: 'Size=Large', width: 80, height: 30 }), // 0:10
  node('COMPONENT', '0:9', { name: 'Size=Large', width: 60, height: 30 }), // 0:11
  node('INSTANCE', P, { name: 'Copy', componentId: '0:7', x: 0, y: 600 }), // 0:12
  node('FRAME', P, { name: 'Scroller', x: 700, y: 0, width: 200, height: 200 }), // 0:13
  node('RECTANGLE', '0:13', { name: 'Deep', x: 10, y: 10, width: 40, height: 40 }), // 0:14
  node('RECTANGLE', P, { name: 'Elsewhere', x: 900, y: 0, width: 40, height: 40 }) // 0:15
]
const navigate = (destinationId: string, extra: Op = {}): Op => ({
  type: 'NODE',
  destinationId,
  navigation: 'NAVIGATE',
  ...extra
})
const click = (actions: Op[], extra: Op = {}): Op => ({
  trigger: { type: 'ON_CLICK' },
  actions,
  ...extra
})
const reactions = (value: unknown): Op => ({ reactions: value })
add(
  ...REACTIONS_WORLD,
  tool('set_reactions', { id: '0:3', ...reactions([click([navigate('0:4')])]) }),
  tool('get_reactions', { id: '0:3' }),
  tool('get_node', { id: '0:3', depth: 0 }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([
      click([navigate('0:4', { transition: { type: 'DISSOLVE', duration: 0.3 } })]),
      {
        trigger: { type: 'AFTER_TIMEOUT', timeout: 1.5 },
        actions: [
          navigate('0:4', {
            navigation: 'OVERLAY',
            overlayRelativePosition: 'TOP_RIGHT',
            transition: { type: 'SMART_ANIMATE', duration: 0.2, easing: { type: 'EASE_IN' } }
          })
        ]
      },
      {
        trigger: { type: 'MOUSE_ENTER' },
        actions: [{ type: 'BACK' }, { type: 'CLOSE' }]
      },
      {
        trigger: { type: 'MOUSE_LEAVE', delay: 0.1, deprecatedVersion: true },
        actions: [{ type: 'BACK' }]
      }
    ])
  }),
  tool('get_reactions', { id: '0:3' }),
  tool('set_reactions', { id: '0:3', ...reactions([click([navigate('0:4')])]) }),
  tool('set_reactions', { id: '0:3', ...reactions([]) }),
  tool('get_reactions', { id: '0:3' }),
  { op: 'toolEvents' }
)
add(
  ...REACTIONS_WORLD,
  tool('set_reactions', { id: '0:5', ...reactions([click([navigate('0:4', { navigation: 'SCROLL_TO' })])]) }),
  tool('get_reactions', { id: '0:5' }),
  tool('set_reactions', { id: '0:13', ...reactions([click([navigate('0:14', { navigation: 'SCROLL_TO' })])]) }),
  tool('get_reactions', { id: '0:13' }),
  tool('set_reactions', { id: '0:3', ...reactions([click([navigate('0:7', { navigation: 'SCROLL_TO' })])]) }),
  tool('set_reactions', { id: '0:4', ...reactions([click([navigate('0:31')])]) }),
  tool('set_reactions', { id: '0:4', ...reactions([click([navigate('0:5')])]) }),
  tool('set_reactions', { id: '0:5', ...reactions([click([navigate('0:15')])]) }),
  tool('set_reactions', { id: '9:9', ...reactions([click([navigate('0:4')])]) }),
  tool('get_reactions', { id: '9:9' })
)
add(
  ...REACTIONS_WORLD,
  tool('set_reactions', {
    id: '0:8',
    ...reactions([
      click([
        navigate('', {
          navigation: 'CHANGE_TO',
          variantProperties: { State: 'Hover' },
          destinationId: undefined
        })
      ])
    ])
  }),
  tool('get_reactions', { id: '0:8' }),
  tool('set_reactions', {
    id: '0:8',
    ...reactions([click([{ type: 'NODE', navigation: 'CHANGE_TO', variantProperties: { State: 'Nope' } }])])
  }),
  tool('set_reactions', {
    id: '0:8',
    ...reactions([click([{ type: 'NODE', navigation: 'CHANGE_TO', variantProperties: { State: 'Default' } }])])
  }),
  tool('set_reactions', {
    id: '0:5',
    ...reactions([click([{ type: 'NODE', navigation: 'CHANGE_TO', variantProperties: { State: 'Hover' } }])])
  }),
  tool('set_reactions', {
    id: '0:10',
    ...reactions([click([{ type: 'NODE', navigation: 'CHANGE_TO', variantProperties: { Size: 'Large' } }])])
  }),
  tool('set_reactions', {
    id: '0:10',
    ...reactions([click([{ type: 'NODE', navigation: 'CHANGE_TO', variantProperties: { Size: 'Small' } }])])
  }),
  tool('set_reactions', {
    id: '0:10',
    ...reactions([click([{ type: 'NODE', navigation: 'CHANGE_TO', destinationId: '0:11' }])])
  }),
  tool('get_reactions', { id: '0:10' }),
  tool('set_reactions', {
    id: '0:8',
    ...reactions([click([navigate('0:10', { navigation: 'CHANGE_TO' })])])
  })
)
add(
  ...REACTIONS_WORLD,
  tool('set_reactions', {
    id: '0:3',
    ...reactions([
      click([
        { type: 'NODE', destinationId: '0:4', navigation: 'NAVIGATE', variantProperties: { State: 'Hover' } }
      ])
    ])
  }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([click([{ type: 'NODE', navigation: 'NAVIGATE', variantProperties: { State: 'Hover' } }])])
  }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([click([{ type: 'NODE', navigation: 'NAVIGATE' }])])
  }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([click([{ type: 'NODE', navigation: 'CHANGE_TO' }])])
  }),
  tool('set_reactions', { id: '0:3', ...reactions([click([])]) }),
  tool('set_reactions', { id: '0:3', ...reactions([{ trigger: { type: 'ON_CLICK' }, actions: [navigate('0:4')], extra: 1 }]) }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([{ trigger: { type: 'ON_DRAG' }, actions: [{ type: 'BACK' }] }])
  }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([{ trigger: { type: 'ON_CLICK' }, actions: [{ type: 'URL', url: 'https://x.test' }] }])
  }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([{ trigger: { type: 'ON_CLICK' }, actions: [navigate('0:4', { extra: true })] }])
  }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([{ trigger: { type: 'ON_CLICK' }, actions: [navigate('0:4', { navigation: 'JUMP' })] }])
  }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([
      click([navigate('0:4', { transition: { type: 'DISSOLVE', duration: -1 } })])
    ])
  }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([
      click([navigate('0:4', { transition: { type: 'DISSOLVE', duration: 0.1, easing: { type: 'NOPE' } } })])
    ])
  }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([click([{ type: 'NODE', navigation: 'NAVIGATE', variantProperties: {} }])])
  }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([click([{ type: 'NODE', navigation: 'NAVIGATE', variantProperties: { State: 1 } }])])
  }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([click([{ type: 'NODE', navigation: 'NAVIGATE', overlayRelativePosition: 'NOWHERE' }])])
  }),
  tool('set_reactions', { id: '0:3', reactions: 'x' }),
  tool('set_reactions', { id: '0:3' }),
  tool('set_reactions', { id: '0:3', reactions: [], extra: 1 }),
  tool('set_reactions', { id: '0:3', ...reactions([{ trigger: 'ON_CLICK', actions: [] }]) }),
  tool('set_reactions'),
  tool('set_reactions', 5)
)
add(
  ...REACTIONS_WORLD,
  tool('set_reactions', {
    id: '0:3',
    ...reactions([
      click([
        { type: 'SET_VARIABLE', variableId: '1:1', variableValue: { kind: 'number', value: 2 } },
        { type: 'SET_VARIABLE', variableValue: { kind: 'expression', fn: 'ADDITION', args: [{ kind: 'number', value: 1 }, { kind: 'number', value: 2 }] } },
        { type: 'SET_VARIABLE', variableValue: { kind: 'color', value: { r: 1, g: 0.5, b: 0, a: 0.5 } } },
        { type: 'SET_VARIABLE', variableValue: { kind: 'alias', variableId: '1:2' } },
        { type: 'SET_VARIABLE_MODE' },
        { type: 'SET_VARIABLE_MODE', variableCollectionId: '1:1', variableModeId: '1:2' },
        {
          type: 'CONDITIONAL',
          conditionalBlocks: [
            { condition: { kind: 'boolean', value: true }, actions: [{ type: 'BACK' }] },
            { actions: [{ type: 'SET_VARIABLE', variableValue: { kind: 'string', value: 'x' } }] }
          ]
        }
      ])
    ])
  }),
  tool('get_reactions', { id: '0:3' }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([
      click([
        {
          type: 'CONDITIONAL',
          conditionalBlocks: [{ actions: [{ type: 'URL', url: 'https://x.test' }] }]
        }
      ])
    ])
  }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([
      click([
        {
          type: 'CONDITIONAL',
          conditionalBlocks: [{ actions: [{ type: 'NOPE' }] }]
        }
      ])
    ])
  }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([
      click([{ type: 'SET_VARIABLE', variableValue: { kind: 'color', value: { r: 2, g: 0, b: 0 } } }])
    ])
  }),
  tool('set_reactions', {
    id: '0:3',
    ...reactions([click([{ type: 'SET_VARIABLE', variableValue: { kind: 'expression', fn: 'NOPE', args: [] } }])])
  })
)
add(
  ...REACTIONS_WORLD,
  tool('set_reactions', { id: '0:12', ...reactions([click([navigate('0:4')])]) }),
  tool('get_reactions', { id: '0:12' }),
  tool('set_reactions', { id: '0:12', ...reactions([click([navigate('0:4')])]) }),
  tool('get_reactions', { id: '0:12' }),
  tool('delete_node', { id: '0:4' }),
  tool('get_reactions', { id: '0:3' }),
  tool('set_reactions', { id: '0:12', ...reactions([click([navigate('0:4')])]) })
)
add({ op: 'toolTable', names: ['set_reactions'] })
add({ op: 'toolSchema', name: 'set_reactions' })

// Section 20: token_drift — linked code read, planned and compared with the canvas
const shadcn = `:root {
  --background: oklch(1 0 0);
  --foreground: oklch(0.145 0 0);
  --radius: 0.625rem;
  --space-sm: 0.5rem;
}
.dark {
  --background: oklch(0.145 0 0);
  --foreground: oklch(0.985 0 0);
  --space-sm: 0.75rem;
}`
const dtcg = JSON.stringify({
  $schema: 'https://design-tokens.org/schema.json',
  space: {
    sm: { $type: 'dimension', $value: { value: 8, unit: 'px' } },
    md: { $type: 'dimension', $value: { value: 16, unit: 'px' } }
  },
  color: {
    brand: { $type: 'color', $value: '#ff0000' },
    surface: { $type: 'color', $value: { colorSpace: 'srgb', components: [1, 1, 1], alpha: 1, hex: '#ffffff' } }
  }
})
const FT = (path: string, text: string) => ({ path, text })
add(tool('token_drift', { files: [FT('app.css', shadcn)] }))
add(tool('token_drift', { files: [FT('tokens.json', dtcg)] }))
add(tool('token_drift', { files: [FT('app.css', shadcn), FT('tokens.json', dtcg)] }))
add(tool('token_drift', { files: [FT('app.css', shadcn)], limit: 1 }))
add(tool('token_drift', { files: [FT('app.css', shadcn)], limit: 2.5 }))
add(tool('token_drift', { files: [FT('app.css', shadcn)], limit: '2' }))
add(tool('token_drift', { files: [] }))
add(tool('token_drift', { files: [{ path: 'app.css' }] }))
add(tool('token_drift', { files: [FT('app.css', shadcn), FT('x.css', '@media (min-width: 10px) { :root { --gap: 1px } }')] }))
add(tool('token_drift', { files: [FT('app.css', ':root { --bad: ; --also: 1px } .nested { color: red }')] }))
add(tool('token_drift', { files: [FT('app.css', ':root { --radius: 0.5rem }')] }))
add(tool('token_drift', {}))
add(tool('token_drift', { files: [FT('app.css', shadcn)], extra: true }))
const VARS = [
  {
    op: 'addCollection',
    collection: {
      id: 'c-theme',
      name: 'Theme',
      modes: [
        { modeId: 'm-light', name: 'Default' },
        { modeId: 'm-dark', name: 'Dark' }
      ],
      defaultModeId: 'm-light',
      variableIds: ['v-space', 'v-bg']
    }
  },
  {
    op: 'addVariable',
    variable: {
      id: 'v-space',
      name: 'Space/pad',
      collectionId: 'c-theme',
      type: 'FLOAT',
      valuesByMode: { 'm-light': 8, 'm-dark': 12 },
      description: '',
      hiddenFromPublishing: false,
      unit: 'px',
      codeSyntax: { WEB: 'var(--space-pad)' }
    }
  },
  {
    op: 'addVariable',
    variable: {
      id: 'v-bg',
      name: 'Background',
      collectionId: 'c-theme',
      type: 'COLOR',
      valuesByMode: {
        'm-light': { r: 1, g: 1, b: 1, a: 1 },
        'm-dark': { r: 0, g: 0, b: 0, a: 1 }
      },
      description: '',
      hiddenFromPublishing: false,
      codeSyntax: { WEB: 'var(--background)' }
    }
  }
]
add(...VARS, tool('token_drift', { files: [FT('app.css', ':root { --space-pad: 8px }\n.dark { --space-pad: 12px }')] }))
add(...VARS, tool('token_drift', { files: [FT('app.css', ':root { --space-pad: 24px }\n.dark { --space-pad: 32px }')] }))
add(...VARS, tool('token_drift', { files: [FT('app.css', ':root { --space-pad: 8px; --background: #fff }\n.dark { --space-pad: 12px; --background: #000 }')] }))
add(...VARS, tool('token_drift', { files: [FT('app.css', '')] }))

// Section 21: sync_tokens — a link recorded, imports applied, conflicts resolved
const SPACE8 = ':root { --space-pad: 8px }'
const SPACE24 = ':root { --space-pad: 24px }'
const SPACE_DARK = ':root { --space-pad: 8px }\n.dark { --space-pad: 12px }'
add(tool('sync_tokens', { files: [FT('app.css', SPACE8)] }))
add(tool('sync_tokens', { files: [FT('app.css', shadcn)] }))
add(tool('sync_tokens', { files: [FT('app.css', shadcn)] }), tool('token_drift', { files: [FT('app.css', shadcn)] }))
add(tool('sync_tokens', { files: [FT('app.css', SPACE8)] }), tool('sync_tokens', { files: [FT('app.css', SPACE8)] }), tool('token_drift', { files: [FT('app.css', SPACE8)] }))
add(tool('sync_tokens', { files: [FT('app.css', SPACE8)] }), tool('sync_tokens', { files: [FT('app.css', SPACE24)] }))
add(tool('sync_tokens', { files: [FT('app.css', SPACE8)] }), tool('token_drift', { files: [FT('app.css', SPACE24)] }), tool('sync_tokens', { files: [FT('app.css', SPACE24)] }))
add(tool('sync_tokens', { files: [FT('app.css', SPACE_DARK)] }), tool('sync_tokens', { files: [FT('app.css', SPACE_DARK)], conflicts: 'canvas' }))
// The held-out flake input: the first sync's selector (`:r-ot`) is not a mode the second
// file's `:root` sets, so the rebuilt snapshot must drop that mode.
add(tool('sync_tokens', { files: [FT('app.css', ':r-ot { --space-pad: 8px }\n.dark { --space-pad: 12px }')] }), tool('sync_tokens', { files: [FT('app.css', SPACE_DARK)], conflicts: 'canvas' }))
add(...VARS, tool('sync_tokens', { files: [FT('app.css', ':root { --space-pad: 24px }\n.dark { --space-pad: 32px }')] }))
add(...VARS, tool('sync_tokens', { files: [FT('app.css', ':root { --space-pad: 24px }\n.dark { --space-pad: 32px }')], conflicts: 'code' }))
add(...VARS, tool('sync_tokens', { files: [FT('app.css', ':root { --space-pad: 24px }\n.dark { --space-pad: 32px }')], conflicts: 'canvas' }))
add(tool('sync_tokens', { files: [FT('tokens.json', dtcg)] }))
add(tool('sync_tokens', { files: [FT('app.css', ':root { --bad: ; --also: 1px }')] }))
add(tool('sync_tokens', { files: [FT('app.css', shadcn)], limit: 1 }))
add(tool('sync_tokens', { files: [FT('app.css', shadcn)], conflicts: 'nope' }))
// Section 22: token_drift include_layers — raw values a token holds, via the lint rules
const TOKEN_VARS = (ids: { color: string; radius: string; space: string; text: string }) => [
  {
    op: 'addCollection',
    collection: {
      id: 'c-tok',
      name: 'Tokens',
      modes: [{ modeId: 'm-tok', name: 'Default' }],
      defaultModeId: 'm-tok',
      variableIds: [ids.color, ids.radius, ids.space, ids.text]
    }
  },
  {
    op: 'addVariable',
    variable: {
      id: ids.color,
      name: 'Color/background',
      collectionId: 'c-tok',
      type: 'COLOR',
      valuesByMode: { 'm-tok': { r: 1, g: 0, b: 0, a: 1 } },
      description: '',
      hiddenFromPublishing: false,
      codeSyntax: { WEB: 'var(--background)' }
    }
  },
  {
    op: 'addVariable',
    variable: {
      id: ids.radius,
      name: 'Radius/md',
      collectionId: 'c-tok',
      type: 'FLOAT',
      valuesByMode: { 'm-tok': 8 },
      description: '',
      hiddenFromPublishing: false,
      unit: 'px',
      scopes: ['CORNER_RADIUS'],
      codeSyntax: { WEB: 'var(--radius-md)' }
    }
  },
  {
    op: 'addVariable',
    variable: {
      id: ids.space,
      name: 'Spacing/md',
      collectionId: 'c-tok',
      type: 'FLOAT',
      valuesByMode: { 'm-tok': 16 },
      description: '',
      hiddenFromPublishing: false,
      unit: 'px',
      scopes: ['GAP'],
      codeSyntax: { WEB: 'var(--spacing-md)' }
    }
  },
  {
    op: 'addVariable',
    variable: {
      id: ids.text,
      name: 'Text/body',
      collectionId: 'c-tok',
      type: 'FLOAT',
      valuesByMode: { 'm-tok': 14 },
      description: '',
      hiddenFromPublishing: false,
      unit: 'px',
      scopes: ['FONT_SIZE'],
      codeSyntax: { WEB: 'var(--text-body)' }
    }
  }
]
const TOKEN_LAYERS = [
  { op: 'createNode', type: 'RECTANGLE', parent: P, overrides: { width: 10, height: 10, fills: [solid(1, 0, 0)] } },
  {
    op: 'createNode',
    type: 'FRAME',
    parent: P,
    overrides: {
      width: 100,
      height: 100,
      layoutMode: 'VERTICAL',
      cornerRadius: 8,
      paddingTop: 16,
      paddingLeft: 16,
      itemSpacing: 16
    }
  },
  { op: 'createNode', type: 'TEXT', parent: P, overrides: { text: 'Hi', fontSize: 14 } }
]
const TOKEN_CSS = ':root { --background: #ff0000; --radius-md: 8px; --spacing-md: 16px; --text-body: 14px }'
add(
  ...TOKEN_VARS({ color: 'v-color', radius: 'v-radius', space: 'v-space', text: 'v-text' }),
  ...TOKEN_LAYERS,
  tool('token_drift', { files: [FT('app.css', TOKEN_CSS)], include_layers: true })
)
add(
  ...TOKEN_VARS({ color: 'v-color', radius: 'v-radius', space: 'v-space', text: 'v-text' }),
  ...TOKEN_LAYERS,
  tool('token_drift', { files: [FT('app.css', TOKEN_CSS)], include_layers: true, limit: 1 })
)
add(
  ...TOKEN_VARS({ color: 'v-color', radius: 'v-radius', space: 'v-space', text: 'v-text' }),
  ...TOKEN_LAYERS,
  tool('token_drift', { files: [FT('app.css', TOKEN_CSS)], include_layers: true, limit: 0 })
)
add(...TOKEN_LAYERS, tool('token_drift', { files: [FT('app.css', ':root { --x: 1px }')], include_layers: true }))
add(tool('token_drift', { files: [FT('app.css', TOKEN_CSS)], include_layers: 'yes' }))
// A `clone_node` schedules layout on its auto-layout parent; the next tool read must see the
// laid-out geometry, as TS's fresh graph does (held-out 2026-12-12, seed 505158100).
add(...[{"op": "createNode", "type": "FRAME", "parent": "0:2", "overrides": {"name": "Stack", "x": 0, "y": 300, "width": 120, "height": 60, "layoutMode": "HORIZONTAL", "itemSpacing": 8, "paddingLeft": 4, "paddingTop": 2}}, {"op": "createNode", "type": "RECTANGLE", "parent": "0:3", "overrides": {"name": "Cell", "width": 20, "height": 20}}, {"op": "toolRun", "name": "clone_node", "args": {"id": "0:3"}}, {"op": "createNode", "type": "ELLIPSE", "parent": "0:3", "overrides": {"name": "a", "width": 100, "height": 100}}, {"op": "toolRun", "name": "get_selection"}])


// 17. Lane M2-XPATH: a generated XPath corpus over a second world. Every axis, node test,
// operator, construct, registered function and error family fontoxpath answers for
// `evaluateXPathToNodes` with no options; then a deterministic fuzz. Ids: Page 1 is 0:2.
const XP2_WORLD: Op[] = [
  node('FRAME', P, { name: 'Alpha', x: 10, y: 20, width: 300, height: 200, visible: true, opacity: 0.75, cornerRadius: 8, strokeWeight: 2, rotation: 15, blendMode: 'MULTIPLY', layoutMode: 'VERTICAL', layoutDirection: 'HORIZONTAL', itemSpacing: 12, paddingTop: 4, paddingBottom: 5, paddingLeft: 6, paddingRight: 7 }), // 0:3
  node('TEXT', '0:3', { name: 'bravo', text: 'Hello world', fontSize: 20, fontWeight: 700, fontFamily: 'Inter', textDirection: 'LTR', lineHeight: { value: 150, unit: 'PERCENT' }, letterSpacing: { value: 5, unit: 'PERCENT' }, width: 80, height: 20 }), // 0:4
  node('TEXT', '0:3', { name: 'charlie', text: 'second', fontSize: 12, lineHeight: { value: 18, unit: 'PIXELS' }, letterSpacing: { value: 1, unit: 'PIXELS' }, width: 50, height: 12 }), // 0:5
  node('RECTANGLE', '0:3', { name: 'Delta', width: 10, height: 10, cornerRadius: 4, visible: false, locked: true }), // 0:6
  node('GROUP', '0:3', { name: 'Echo', width: 30, height: 30 }), // 0:7
  node('ELLIPSE', '0:7', { name: 'foxtrot', width: 30, height: 30 }), // 0:8
  node('FRAME', P, { name: 'Golf', x: 300, width: 400, height: 50 }), // 0:9
  node('FRAME', P, { name: 'Hotel', width: 150, height: 40 }), // 0:10
  node('TEXT', '0:9', { name: 'India', text: '', width: 7, height: 9 }), // 0:11
  node('TEXT', '0:9', { name: 'Juliett', text: 'it\'s "quoted"', width: 70, height: 9 }), // 0:12
  node('RECTANGLE', '0:10', { name: 'Kilo', width: 20, height: 20 }), // 0:13
  node('TEXT', P, { name: 'Ünïcode', text: 'ñandú', width: 33, height: 11 }), // 0:14
  node('RECTANGLE', P, { name: "O'Neil", width: 44, height: 12 }), // 0:15
  node('GROUP', P, { name: 'Say "hi"', width: 55, height: 13 }), // 0:16
  node('CANVAS', ROOT, { name: 'Second' }), // 0:17
  node('FRAME', '0:17', { name: 'Lima', width: 60, height: 60 }), // 0:18
  node('TEXT', '0:18', { name: 'Mike', text: 'mike', width: 61, height: 14 }) // 0:19
]
const XP_CORPUS: string[] = [
  // Axes and their abbreviated forms.
  '/', '/*', '/*/FRAME', '/*/*', '//FRAME/child::*', '//FRAME/descendant::TEXT', '//FRAME/descendant-or-self::FRAME',
  '//TEXT/self::TEXT', '//TEXT/self::*', '//ELLIPSE/parent::*', '//*[@id="0:8"]/ancestor::*', '//*[@id="0:8"]/ancestor-or-self::*',
  '//TEXT/following-sibling::*', '//TEXT/preceding-sibling::*', '//TEXT[2]/following-sibling::*[1]', '//*[@id="0:5"]/preceding-sibling::*',
  '//*[@id="0:4"]/following::*', '//*[@id="0:5"]/preceding::*', '//FRAME/attribute::*', '//FRAME/@*', '//@width',
  '//TEXT/..', '//TEXT/../..', '.', '..', 'self::node()', 'ancestor::node()', 'descendant::node()', 'descendant-or-self::node()',
  'child::node()', 'child::*', 'attribute::node()', '//*[@id="0:3"]/attribute::name', '//*[@id="0:8"]/ancestor::*[1]',
  '//TEXT/preceding::*[1]', '//TEXT/following::*[1]', '//TEXT[last()]/preceding-sibling::*[1]',
  // Node tests.
  '//node()', '//text()', '//comment()', '//processing-instruction()', '//document-node()', '//element()', '//element(FRAME)',
  '//element(TEXT)', '//element(*)', '//attribute()', '//attribute(name)', '//*[self::text()]', '//*[@id="0:3"]/node()',
  '//*[@id="0:3"]/*', '//FRAME[@*]', '//*[@*="Alpha"]', '//Q{}FRAME', '//*:FRAME', '//*:TEXT', '//F*', '//TEXT[.=""]',
  '//*[node()]', '//*[not(*)]', '//*[not(node())]',
  // Comparisons and boolean operators.
  '//FRAME[@width < 300]', '//FRAME[@width <= 300]', '//FRAME[@width > 300]', '//FRAME[@width >= 300]', '//FRAME[@width = 300]',
  '//FRAME[@width != 300]', '//*[@name eq "Alpha"]', "//*[@name ne 'Alpha']", '//*[@width lt 100]', '//*[@width le 100]',
  '//*[@width gt 100]', '//*[@width ge 400]', '//*[@visible = true()]', '//*[@visible = false()]', "//*[@visible = 'true']",
  '//*[@locked = true()]', '//*[not(@locked)]', "//*[@layoutMode = 'VERTICAL']", '//*[@blendMode = "MULTIPLY"]',
  "//*[@name = 'Alpha' or @name = 'Golf']", "//*[@name = 'Alpha' and @width = 300]", '//*[not(@name = "Alpha")]',
  '//*[@width > 100 and @width < 400]', '//*[(@width > 100 or @height > 100) and @name]',
  // Arithmetic, div/idiv/mod, unary, ranges, concatenation.
  '//*[@width + 1 = 301]', '//*[@width - 1 = 299]', '//*[@width * 2 = 600]', '//*[@width div 2 = 150]', '//*[@width idiv 2 = 150]',
  '//*[@width mod 2 = 0]', '//*[-@width = -300]', '//*[+@width = 300]', '//*[@width + @height = 500]',
  '//*[1 to 3]', '//*[last() = count(../*)]', '//*[@name || "!" = "Alpha!"]', '//*[2 || 3 = "23"]', '//*[@name || @id = concat(@name, @id)]',
  // Union, intersect, except, node comparisons, simple map, arrow.
  '//FRAME | //TEXT', '//TEXT | //FRAME', '//FRAME | //FRAME', '//* intersect //TEXT', '//* except //TEXT',
  '//*[@id="0:3"] is //*[@id="0:3"]', '//*[@id="0:3"] << //*[@id="0:9"]', '//*[@id="0:9"] >> //*[@id="0:3"]',
  '//TEXT ! string-length(.)', '//*[@width] ! @width', '"abc" => string-length()', '"Hello" => upper-case() => lower-case()',
  '//*[@name => concat("!") = "Alpha!"]', '(1, 2, 3) ! (. * 2)',
  // Predicates.
  '//TEXT[1]', '//TEXT[2]', '//TEXT[last()]', '//TEXT[position() = 1]', '//TEXT[position() > 1]', '//TEXT[position() mod 2 = 1]',
  '(//TEXT)[1]', '(//TEXT)[last()]', '(//TEXT)[2]', '(//*)[3]', '//FRAME[1, 2]', '//TEXT[0]', '//TEXT[1.5]', '//TEXT[-1]',
  '//*[1]', '//*[2][1]', '//*[1][2]', '//FRAME//TEXT[1]', '//FRAME/TEXT[1]', '//*[count(*)>1]', '//*[count(*)=0]',
  '//*[@id="0:3"]//TEXT[not(ancestor-or-self::*[@visible="false"])]', '//*[TEXT]', '//*[*]', '//*[. = ""]',
  // for/let/some/every/if.
  '//*[for $x in (1,2) return $x = 2]', '//*[let $x := 2 return $x = 2]', '//*[some $x in (1,2) satisfies $x = 2]',
  '//*[every $x in (1,2) satisfies $x > 0]', '//*[every $x in () satisfies false()]', '//*[if (true()) then true() else false()]',
  '//*[if (()) then false() else true()]', '//*[if (0) then false() else true()]', 'for $x in (1,2) return $x',
  'let $x := (1,2) return $x', 'some $x in (1,2) satisfies $x = 1',
  // Maps, arrays, lookups, function items.
  '//*[map:size(map{"a":1}) = 1]', '//*[map:contains(map{"a":1}, "a")]', '//*[map:get(map{"a":1}, "a") = 1]',
  '//*[map:get(map{"a":1}, "b") = ()]', '//*[map:size(map:put(map{"a":1}, "b", 2)) = 2]',
  '//*[map:size(map:remove(map{"a":1,"b":2}, "a")) = 1]', '//*[map:size(map:entry("k", 1)) = 1]',
  '//*[map:size(map:merge((map{"a":1}, map{"b":2}))) = 2]', '//*[map:keys(map{"b":1,"a":2})[1] = "b"]',
  '//*[map:for-each(map{"a":1}, function($k, $v) { $v }) = 1]',
  '//*[array:size([1,2]) = 2]', '//*[array:get([10,20], 2) = 20]', '//*[array:get([10,20], 0) = ()]',
  '//*[array:head([1,2]) = 1]', '//*[array:tail([1,2]) = 2]', '//*[array:reverse([1,2])?1 = 2]',
  '//*[array:flatten([[1,2],[3]])[3] = 3]', '//*[array:append([1], [2])?2 = 2]', '//*[array:size(array:put([1,2], 1, 9)) = 2]',
  '//*[array:size(array:insert-before([1,2], 2, 9)) = 3]', '//*[array:size(array:remove([1,2,3], 2)) = 2]',
  '//*[array:size(array:join(([1],[2]))) = 2]', '//*[array:subarray([1,2,3], 2)[1] = 2]', '//*[array:subarray([1,2,3], 2, 1)[1] = 2]',
  '//*[array:filter([1,2,3], function($x){$x > 1})[1] = 2]', '//*[array:for-each([1,2], function($x){$x * 2})[2] = 4]',
  '//*[array:fold-left([1,2,3], 0, function($a,$b){$a + $b}) = 6]', '//*[array:fold-right([1,2,3], 0, function($a,$b){$a + $b}) = 6]',
  '//*[array:sort([3,1,2])?1 = 1]', '[1,2]?1', '[1,2]?*', 'map{"a":1}?a', 'map{"a":1}?("a")', '[1,2][1]', '[1,2]?last()'
]
const XP_FUNCTIONS: string[] = [
  // String, numeric, sequence, node and aggregate functions, each in a predicate that answers.
  '//*[contains(@name, "a")]', '//*[starts-with(@name, "A")]', '//*[ends-with(@name, "a")]', '//*[contains(@name, "")]',
  '//*[string-length(@name) > 4]', '//*[string-length() > 0]', '//*[normalize-space(@name) = "Alpha"]', '//*[normalize-space() = @name]',
  '//*[upper-case(@name) = "ALPHA"]', '//*[lower-case(@name) = "alpha"]', '//*[translate(@name, "Al", "XY") = "XphYa"]',
  '//*[substring(@name, 2) = "lpha"]', '//*[substring(@name, 2, 3) = "lph"]', '//*[substring(@name, 0, 2) = "A"]',
  '//*[substring-before(@name, "p") = "Al"]', '//*[substring-after(@name, "l") = "pha"]',
  '//*[string-join((@name, @id), "-") = concat(@name, "-", @id)]', '//*[concat(@name, @id) = @name || @id]',
  '//*[compare(@name, "Alpha") = 0]', '//*[codepoint-equal(@name, "Alpha")]', '//*[string-to-codepoints("AB")[1] = 65]',
  '//*[codepoints-to-string((65, 66)) = "AB"]', '//*[encode-for-uri("a b/c") = "a%20b%2Fc"]', '//*[iri-to-uri("é?x") = "%C3%A9?x"]',
  '//*[string(true()) = "true"]', '//*[string(1 div 2) = "0.5"]', '//*[string(xs:double("1e2")) = "100"]',
  '//*[number("12") = 12]', '//*[number("x") != number("x")]', '//*[abs(-3) = 3]', '//*[floor(-1.5) = -2]',
  '//*[round(-2.5) = -2]', '//*[round(2.5) = 3]', '//*[round-half-to-even(2.5) = 2]', '//*[round(1.234, 2) = 1.23]',
  '//*[sum((1,2,3)) = 6]', '//*[sum(()) = 0]', '//*[avg((1,2,3)) = 2]', '//*[avg(()) = ()]', '//*[min((3,1,2)) = 1]',
  '//*[max((3,1,2)) = 3]', '//*[max(()) = ()]',
  '//*[boolean(@name)]', '//*[boolean(()) = false()]', '//*[count(@*) > 3]', '//*[exists(@name)]', '//*[empty(())]',
  '//*[not(false())]', '//*[true()]', '//*[false() = false()]',
  '//*[head((1,2)) = 1]', '//*[tail((1,2)) = 2]', '//*[reverse((1,2))[1] = 2]', '//*[remove((1,2,3), 2)[2] = 3]',
  '//*[insert-before((1,2), 2, 9)[2] = 9]', '//*[subsequence((1,2,3,4), 2, 2)[1] = 2]', '//*[subsequence((1,2,3), 0)[1] = 1]',
  '//*[index-of((1,2,1), 1)[2] = 3]', '//*[distinct-values((1,1,2))[2] = 2]', '//*[deep-equal((1,2), (1,2))]',
  '//*[deep-equal(//FRAME[1], //FRAME[1])]', '//*[not(deep-equal(//FRAME[1], //TEXT[1]))]', '//*[unordered((1,2))[1] = 1]',
  '//*[zero-or-one(()) = ()]', '//*[one-or-more((1)) = 1]', '//*[exactly-one((1)) = 1]',
  '//*[data(@name) = @name]', '//*[name() = local-name()]', '//*[local-name() != ""]', '//*[namespace-uri() = ""]',
  '//*[node-name(.) instance of xs:QName]', '//*[root(.) instance of document-node()]', '//*[root(//TEXT[1]) instance of document-node()]',
  '//*[starts-with(path(.), "/")]', '//*[has-children() = (count(*) > 0)]', '//*[starts-with(generate-id(), "id")]',
  '//*[lang("en") = false()]', '//*[empty(id("nope"))]', '//*[empty(idref("nope"))]',
  '//*[count(innermost(//*)) > 0]', '//*[count(outermost(//*)) > 0]',
  '//*[format-integer(7, "1") = "7"]', '//*[map:size(parse-json("{\"a\":1}")) = 1]',
  '//*[string-to-codepoints("a") = (97)]', '//*[QName("urn:x", "y") instance of xs:QName]',
  '//*[local-name-from-QName(QName("urn:x", "y")) = "y"]', '//*[namespace-uri-from-QName(QName("urn:x", "y")) = "urn:x"]',
  '//*[prefix-from-QName(QName("urn:x", "y")) = ""]',
  '//*[function-arity(concat#3) = 3]', '//*[local-name-from-QName(function-name(string#1)) = "string"]',
  '//*[exists(function-lookup(QName("http://www.w3.org/2005/xpath-functions", "string"), 1))]',
  '//*[empty(function-lookup(QName("http://www.w3.org/2005/xpath-functions", "nope"), 1))]',
  '//*[for-each((1,2), function($x){$x + 1})[2] = 3]', '//*[filter((1,2,3), function($x){$x > 1})[1] = 2]',
  '//*[fold-left((1,2,3), 0, function($a,$b){$a + $b}) = 6]',
  '//*[string(dateTime(xs:date("2020-01-02"), xs:time("03:04:05"))) = "2020-01-02T03:04:05"]',
  '//*[string(year-from-dateTime(xs:dateTime("2020-02-03T04:05:06.5"))) = "2020"]',
  '//*[month-from-date(xs:date("2020-02-03")) = 2]', '//*[day-from-dateTime(xs:dateTime("2020-02-03T04:05:06")) = 3]',
  '//*[hours-from-time(xs:time("04:05:06")) = 4]', '//*[minutes-from-time(xs:time("04:05:06")) = 5]',
  '//*[seconds-from-time(xs:time("04:05:06")) = 6]', '//*[hours-from-duration(xs:dayTimeDuration("PT2H")) = 2]',
  '//*[minutes-from-duration(xs:dayTimeDuration("PT3M")) = 3]', '//*[seconds-from-duration(xs:dayTimeDuration("PT4S")) = 4]',
  '//*[years-from-duration(xs:yearMonthDuration("P2Y")) = 2]', '//*[months-from-duration(xs:yearMonthDuration("P3M")) = 3]',
  '//*[string(timezone-from-dateTime(xs:dateTime("2020-01-01T00:00:00Z"))) = "PT0S"]',
  '//*[string(current-date()) != ""]', '//*[string(implicit-timezone()) = "PT0S"]',
  '//*[exists(random-number-generator())]', '//*[fontoxpath:version() = "3.34.0"]',
  '//*[fontoxpath:evaluate("1 + 1") = 2]', '//*[fontoxpath:evaluate("1 + 1", map{}) = 2]',
  '//*[math:pi() > 3]', '//*[math:abs(-2) = 2]', '//*[math:sqrt(9) = 3]', '//*[math:pow(2, 3) = 8]',
  '//*[math:exp(0) = 1]', '//*[math:log(1) = 0]', '//*[math:log10(100) = 2]', '//*[math:exp10(2) = 100]',
  '//*[math:sin(0) = 0]', '//*[math:cos(0) = 1]', '//*[math:tan(0) = 0]', '//*[math:asin(0) = 0]',
  '//*[math:acos(1) = 0]', '//*[math:atan(0) = 0]', '//*[math:atan2(0, 1) = 0]',
  // xs constructors and casts.
  '//*[xs:integer("42") = 42]', '//*[xs:integer(1.9) = 1]', '//*[xs:decimal("1.50") = 1.5]', '//*[xs:double("1e2") = 100]',
  '//*[xs:float("1") = 1]', '//*[xs:string(1) = "1"]', '//*[xs:boolean("1")]', '//*[xs:boolean(0) = false()]',
  '//*[xs:anyURI("a b") = "a b"]', '//*[xs:untypedAtomic("x") = "x"]', '//*[string(xs:date("2020-01-02")) = "2020-01-02"]',
  '//*[string(xs:time("03:04:05Z")) = "03:04:05Z"]', '//*[string(xs:duration("P1Y2M3DT4H5M6.5S")) = "P1Y2M3DT4H5M6.5S"]',
  '//*[string(xs:dayTimeDuration("P1DT2H")) = "P1DT2H"]', '//*[string(xs:yearMonthDuration("P1Y2M")) = "P1Y2M"]',
  '//*[string(xs:hexBinary("0A0B")) = "0A0B"]', '//*[string(xs:base64Binary("AQID")) = "AQID"]',
  '//*[xs:date("2020-01-02") lt xs:date("2021-01-02")]', '//*[string(xs:date("2020-01-02") - xs:date("2019-01-02")) = "P365D"]',
  '//*[string(xs:date("2020-01-02") + xs:dayTimeDuration("P1D")) = "2020-01-03"]',
  '//*[string(xs:yearMonthDuration("P1Y") * 3) = "P3Y"]', '//*[string(xs:yearMonthDuration("P1Y") + xs:yearMonthDuration("P2M")) = "P1Y2M"]',
  '//*[xs:NCName("abc") = "abc"]', '//*[xs:token("a") = "a"]', '//*[xs:normalizedString("a") = "a"]',
  '//*[xs:language("en-US") = "en-US"]', '//*[xs:Name("a:b") = "a:b"]', '//*[xs:NMTOKEN("a-b") = "a-b"]',
  '//*[xs:ID("a") = "a"]', '//*[xs:IDREF("a") = "a"]', '//*[xs:ENTITY("a") = "a"]',
  '//*[xs:byte(1) = 1]', '//*[xs:short(1) = 1]', '//*[xs:int(1) = 1]', '//*[xs:long(1) = 1]',
  '//*[xs:positiveInteger(1) = 1]', '//*[xs:negativeInteger(-1) = -1]', '//*[xs:nonPositiveInteger(0) = 0]',
  '//*[xs:nonNegativeInteger(0) = 0]', '//*[xs:unsignedByte(1) = 1]', '//*[xs:unsignedShort(1) = 1]',
  '//*[xs:unsignedInt(1) = 1]', '//*[xs:unsignedLong(1) = 1]', '//*[xs:dateTimeStamp("2020-01-01T00:00:00Z") instance of xs:dateTime]',
  '//*[xs:gYear("2020") instance of xs:gYear]', '//*[xs:gYearMonth("2020-01") instance of xs:gYearMonth]',
  '//*[xs:gMonth("--01") instance of xs:gMonth]', '//*[xs:gMonthDay("--01-02") instance of xs:gMonthDay]',
  '//*[xs:gDay("---01") instance of xs:gDay]',
  '//*[ceiling(1.2) = 2]', '//*[ceiling(-1.2) = -1]', '//*[days-from-duration(xs:dayTimeDuration("P2D")) = 2]',
  '//*[string(current-dateTime()) != ""]', '//*[string(current-time()) != ""]',
  '//*[year-from-date(xs:date("2020-01-01")) = 2020]', '//*[month-from-dateTime(xs:dateTime("2020-02-01T00:00:00")) = 2]',
  '//*[day-from-date(xs:date("2020-01-03")) = 3]', '//*[hours-from-dateTime(xs:dateTime("2020-01-01T04:00:00")) = 4]',
  '//*[minutes-from-dateTime(xs:dateTime("2020-01-01T00:05:00")) = 5]', '//*[seconds-from-dateTime(xs:dateTime("2020-01-01T00:00:06")) = 6]',
  '//*[timezone-from-date(xs:date("2020-01-01Z")) = xs:dayTimeDuration("PT0S")]',
  '//*[timezone-from-time(xs:time("00:00:00Z")) = xs:dayTimeDuration("PT0S")]',
  '//*[array:for-each-pair([1,2], [3,4], function($a,$b){$a + $b})?2 = 6]',
  '//*[xs:NMTOKENS("a b")[2] = "b"]', '//*[xs:IDREFS("a") = "a"]', '//*[xs:ENTITIES("a") = "a"]',
  // Round 2: JavaScript regexes (fn:replace, fn:tokenize), XPath regexes (fn:matches),
  // format-integer pictures, random-number-generator, the pinned clock and parse-json order.
  '//*[matches(@name, "A")]', '//*[matches(@name, "^A")]', '//*[matches(@name, "a$")]',
  '//*[matches(@name, "[A-Z][a-z]+")]', '//*[matches(@name, "\\p{Lu}\\p{Ll}+")]',
  '//*[matches(@name, "\\p{IsBasicLatin}+")]', '//*[matches(@name, "[^a-z]")]',
  '//*[matches(@name, "a|b")]', '//*[matches(@name, "A.{3}")]', '//*[matches(@name, "^.{5}$")]',
  '//*[matches(@name, "[\\i-[:]][\\c-[:]]*")]', '//*[matches(@name, "\\w+")]',
  '//*[matches("abc", "")]', '//*[matches(@name, "[a-[b]]+")]', '//*[matches(@name, "\\d")]',
  '//*[matches(@name, "x{2,3}")]', '//*[matches(@name, "\\$")]', '//*[matches(@name, "\\P{L}")]',
  '//*[matches("TEXT", "[A-Z]{4}")]', '//*[matches(@name, "α|β")]',
  '//*[replace(@name, "l", "L") != @name]', '//*[replace("abc", "b", "$&$&") = "abbc"]',
  '//*[replace("abc", "(a)(b)", "$2$1") = "bac"]', '//*[replace("abc", "b", "\\$") = "a$c"]',
  '//*[replace("a.c", "\\.", "-") = "a-c"]', '//*[replace("abc", "x", "y") = "abc"]',
  '//*[replace("abc", "b", "$1") = "a$1c"]', '//*[replace("aaaa", "aa", "b") = "bb"]',
  '//*[count(tokenize("a,b,,c", ",")) = 4]', '//*[tokenize("a,b,,c", ",")[3] = ""]',
  '//*[count(tokenize("  a   b  ", " ")) = 5]', '//*[count(tokenize("  a   b  ")) = 2]',
  '//*[tokenize("  a   b  ")[1] = "a"]', '//*[count(tokenize("", ",")) = 0]',
  '//*[count(tokenize("a1b2c", "\\d")) = 3]', '//*[count(tokenize("abc", "b")) = 2]',
  '//*[format-integer(2024, "I") = "MMXXIV"]', '//*[format-integer(27, "A") = "AA"]',
  '//*[format-integer(-5, "a") = "-e"]', '//*[format-integer(7, "0") = "7"]',
  '//*[format-integer(1234, "0000") = "1234"]', '//*[format-integer(0, "I") = "-"]',
  '//*[format-integer(0, "1") = "0"]', '//*[format-integer(1994, "lowerGreek") = "γλβ"]',
  '//*[format-integer(1994, "upperGreek") = "ΓΛΒ"]', '//*[format-integer(28, "arabicAbjadi") = "غ"]',
  '//*[format-integer(400, "hebrewNumeral") = "ת"]', '//*[format-integer(15, "hebrewNumeral") = "טו"]',
  '//*[format-integer(16, "hebrewNumeral") = "טז"]', '//*[format-integer(123, "arabicIndicNumeral") = "١٢٣"]',
  '//*[format-integer(456, "persianNumeral") = "۴۵۶"]', '//*[format-integer(1234, "arabicAbjadNumeral") = "غرلد"]',
  '//*[random-number-generator(42)?number = 0.9636773846577853]',
  '//*[string(random-number-generator(42)?next()?number) = "0.35233401670120656"]',
  '//*[string-join(random-number-generator(42)?permute(("a","b","c")) ! string(.), ",") = "a,c,b"]',
  '//*[string(random-number-generator(42)?permute(1 to 5)[1]) = "1"]',
  '//*[string-join(random-number-generator(42)?permute(1 to 5) ! string(.), ",") = "1,3,5,2,4"]',
  '//*[count(random-number-generator(42)?*) = 3]',
  '//*[string(current-dateTime()) = "1970-01-01T00:00:00Z"]',
  '//*[string(current-date()) = "1970-01-01Z"]', '//*[string(current-time()) = "00:00:00Z"]',
  '//*[string-join(map:keys(parse-json("{\\"b\\":1,\\"a\\":2}")), ",") = "b,a"]',
  '//*[parse-json("{\\"a\\":1,\\"a\\":2}")?a = 2]',
  '//*[string-join(parse-json("{\\"a\\":1,\\"b\\":2}")?* ! string(.), ",") = "1,2"]',
  '//*[map:size(parse-json("{\\"a\\":1,\\"a\\":2}")) = 1]',
  '//*[parse-json("[1,2,3]")?3 = 3]', '//*[string(parse-json("1e2")) = "100"]',
  // instance of, cast as, castable as.
  '//*[1 instance of xs:integer]', '//*[1.5 instance of xs:decimal]', '//*[1e0 instance of xs:double]',
  '//*[xs:integer(1) instance of xs:decimal]', '//*[() instance of item()*]', '//*[(1,2) instance of xs:integer+]',
  '//*[() instance of xs:integer?]', '//*["1" cast as xs:integer = 1]', '//*["x" castable as xs:integer = false()]',
  '//*["1" castable as xs:integer]', '//*[@width cast as xs:double > 0]', '//*[@name cast as xs:string = @name]',
  // Multi-page and limits run through the tool, not the selector.
  '//*[@id="0:18"]', '//*[@id="0:19"]'
]
const XP_ERRORS: string[] = [
  // Syntax errors (fontoxpath's peggy text).
  '', ' ', '//', '//FRAME[', '//FRAME[]', '//FRAME[@', '//FRAME[@x', '//FRAME[foo(', '//FRAME[foo()', '//FRAME[1]]',
  '//FRAME]', '//*[@x=1]] ', '//FRAME[@x=', '//FRAME[@x=]', '//FRAME[1 + ]', '//FRAME[1 +', '//*[@width =]',
  '//*[@width !=', "//*[@name = 'x]", '//*[@x == 1]', '(', ')', '(//FRAME', '(//FRAME))', '//FRAME)',
  '//*[@x = 1 and]', '//*[@x = 1 or]', '//*[string-length(@name) = ]', '1 2', '//*[', '//*[)]', '//*[@a=1',
  'for $x', 'for $x in', 'let $x :=', 'if () then', '@', '@@', '//@', '//*[1,', '//*[name(]', '//*["a"', "'",
  'Q{', 'Q{}', 'Q{x}', '1e', '.e1', '//*[1>]', '//*[1<]', '(: comment',
  // Static errors.
  '$x', '//FRAME[$y]', '//a:b', 'fn:foo()', 'map:foo()', 'array:foo()', 'math:foo()', 'fontoxpath:foo()',
  'not()', 'count()', 'contains(@name)', 'starts-with(@name)', 'translate(@name)', 'and(@x)', 'substring()',
  'concat("a")', 'name(1, 2)', 'boolean()', 'local-name(1, 2)', 'xs:foo(1)', '1 cast as xs:foo',
  '1 cast as xs:anyAtomicType', '1 cast as xs:NOTATION', '1 instance of empty-sequence()', '1 treat as xs:integer',
  'switch (1) case 1 return 1 default return 2', 'typeswitch (1) default return 1', 'try { 1 } catch * { 2 }',
  'insert node 1 into .', 'delete node 1', 'rename node 1 as x', 'replace node 1 with 2', 'copy $x := 1 modify $x return $x',
  'validate { 1 }', 'element foo {}', 'attribute foo {}', 'text { 1 }', 'comment { 1 }', 'document { 1 }',
  'processing-instruction x {}', 'namespace x {}', '//namespace::*', '//namespace-node()',
  // Dynamic errors reached from a predicate.
  '//*[1 + "a"]', '//*[true() + 1]', '//*[(1,2) + 1]', '//*["a" - 1]', '//*[1 div "a"]', '//*[1 idiv "a"]',
  '//*[1 idiv 0]', '//*[1 mod 0]', '//*[@name = 5]', '//*[@name < 5]', '//*[@name = true()]', '//*[1 = true()]',
  '//*[@width = true()]', '//*[1 eq "1"]', '//*["a" lt 1]', '//*[number("NaN") = 1]', '//*[xs:integer("1.9")]',
  '//*[xs:boolean("yes")]', '//*[xs:anyURI(1)]', '//*[xs:QName(1)]', '//*[xs:NCName("a b")]', '//*[xs:integer(1e30)]',
  '//*[xs:byte(128)]', '//*[xs:unsignedByte(-1)]', '//*[xs:date("x")]', '//*[xs:dateTime("2020-01-01")]',
  '//*[xs:time("25:00:00")]', '//*[xs:decimal("INF")]', '//*[xs:integer(xs:double("INF"))]',
  '//*[sum(("a","b"))]', '//*[sum((1,"2"))]', '//*[avg((1,"a"))]', '//*[min((1,"a"))]', '//*[max((1,"a"))]',
  '//*[contains(1,2)]', '//*[starts-with(1,2)]', '//*[substring(1,2)]', '//*[string-length(1)]',
  '//*[normalize-space(1)]', '//*[upper-case(1)]', '//*[translate(1,"a","b")]', '//*[tokenize(1,",")]',
  '//*[replace(1,"a","b")]', '//*[abs("a")]', '//*[floor("1.5")]', '//*[one-or-more(())]', '//*[zero-or-one((1,2))]',
  '//*[exactly-one((1,2))]', '//*[codepoints-to-string((0))]', '//*[codepoints-to-string((1114112))]',
  '//*[error()]', '//*[error(xs:QName("err:FOER0000"))]', '//*[serialize(1)]', '//*[parse-json("{")]',
  '//*[parse-json("x")]', '//*[root(1)]', '//*[name(1)]', '//*[node-name(1)]', '//*[path(1)]',
  '//*[array:get([1],2)]', '//*[array:get([1],0)]', '//*[array:get([1],1.5)]', '//*[map:keys(1)]',
  '//*[map:get(1,1)]', '//*[function-arity(1)]', '//*[function-name(1)]', '//*[1 => abs("x")]',
  '//*[matches("a","(")]', '//*[tokenize("abc","")]', '//*[1 idiv 0 + 1]', '//*[(1,2) eq 1]', '//*[() eq ()]',
  '//*[//* is //*]', '//*[1 << 2]', '//*[compare("a","b","http://x")]', '//*[id(5)]', '//*[//* | "a"]',
  '//*[@name cast as xs:integer]', '//*[() cast as xs:integer]', '//*[(1,2) cast as xs:integer]',
  // Round 2: regex, format-integer and trace word their errors like the original.
  '//*[matches("a", "(", "i")]', '//*[matches("a", "[z-a]")]', '//*[matches("a", "\\p{IsNope}")]',
  '//*[matches("a", "\\1")]', '//*[matches("a", "a{2,1}")]', '//*[matches("a", "(?i)a")]',
  '//*[replace("abc", "(", "x")]', '//*[replace("abc", "[z-a]", "x")]', '//*[replace("abc", "a*", "x")]',
  '//*[replace("abc", "b", "$$")]', '//*[replace("abc", "b", "$0")]', '//*[replace("abc", "b", "x", "i")]',
  '//*[tokenize("abc", ",", "i")]', '//*[tokenize("abc", "(")]', '//*[tokenize("abc", "[z-a]")]',
  '//*[tokenize("abc", "a*")]', '//*[trace(map{"a":1})]',
  // Round 3: a parse failure inside fontoxpath:evaluate words fontoxpath's caret text relative
  // to the inner expression, so no internal marker is reachable.
  '//*[fontoxpath:evaluate("(", map{})]', '//*[fontoxpath:evaluate("for $x", map{})]',
  '//*[fontoxpath:evaluate("", map{})]', '//*[fontoxpath:evaluate("1 +", map{})]',
  '//*[fontoxpath:evaluate("switch (1) case 1 return 1 default return 2", map{})]'
]

/** Deterministic fuzz (mulberry32) over paths, predicates, functions and literals. */
function fuzzXPath(): string[] {
  let state = 0x9e3779b9
  const next = () => {
    state = (state + 0x6d2b79f5) >>> 0
    let t = state
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
  const pick = <T,>(list: T[]): T => list[Math.floor(next() * list.length)]
  const types = ['FRAME', 'TEXT', 'RECTANGLE', 'GROUP', 'ELLIPSE', '*']
  const attrs = ['name', 'width', 'height', 'visible', 'opacity', 'cornerRadius', 'fontSize', 'itemSpacing', 'id', 'x', 'y']
  const strings = ['Alpha', 'bravo', 'Golf', 'Hotel', '', "O'Neil", 'a', 'TEXT']
  const atoms = (depth: number): string => {
    if (depth <= 0) {
      return pick([
        `${Math.floor(next() * 400)}`,
        `${Math.floor(next() * 10)}.5`,
        `"${pick(strings)}"`,
        pick(["true()", "false()", "position()", "last()", "count(*)", "count(..)", "name()", "local-name()", "string-length(@name)", "number(@width)", "string(@name)", "empty(*)", "exists(*)"])
      ])
    }
    return pick([
      `@${pick(attrs)}`,
      `//${pick(types)}[${Math.floor(next() * 3) + 1}]`,
      `(//${pick(types)})[${Math.floor(next() * 3) + 1}]`,
      `@${pick(attrs)} = ${atoms(depth - 1)}`,
      `@${pick(attrs)} < ${atoms(depth - 1)}`,
      `@${pick(attrs)} > ${atoms(depth - 1)}`,
      `contains(@name, "${pick(strings)}")`,
      `starts-with(@name, "${pick(strings)}")`,
      `string-length(@name) ${pick(['>', '<', '=', '!='])} ${Math.floor(next() * 8)}`,
      `count(*) ${pick(['>', '<', '=', '!='])} ${Math.floor(next() * 4)}`,
      `@width + ${Math.floor(next() * 10)} ${pick(['>', '<', '='])} ${Math.floor(next() * 400)}`,
      `abs(@width - ${Math.floor(next() * 300)}) < ${Math.floor(next() * 500)}`,
      `not(${atoms(depth - 1)})`,
      `${atoms(depth - 1)} ${pick(['and', 'or'])} ${atoms(depth - 1)}`,
      `${atoms(depth - 1)} = ${atoms(depth - 1)}`,
      `@name || "${pick(strings)}" = "${pick(strings)}"`,
      `substring(@name, ${Math.floor(next() * 3) + 1})`,
      `translate(@name, "ab", "BA") = @name`,
      `upper-case(@name) = lower-case(@name)`,
      `${atoms(depth - 1)} cast as ${pick(['xs:string', 'xs:double', 'xs:integer'])} ${pick(['=', '!='])} ${atoms(depth - 1)}`,
      `${atoms(depth - 1)} instance of ${pick(['xs:integer', 'xs:string', 'xs:double', 'node()', 'item()*'])}`
    ])
  }
  const out: string[] = []
  for (let i = 0; i < 260; i++) {
    const type = pick(types)
    const path = pick([`//${type}`, `/*/${pick(types)}`, `//*[@id="${['0:3', '0:4', '0:9', '0:12'][Math.floor(next() * 4)]}"]//${type}`, `//${pick(types)}/${pick(types)}`])
    const steps = Math.floor(next() * 3)
    let selector = path
    for (let s = 0; s < steps; s++) {
      selector += pick([`[${atoms(2)}]`, `[position() ${pick(['>', '<', '='])} ${Math.floor(next() * 4) + 1}]`, `[${Math.floor(next() * 3) + 1}]`, `[last()]`])
    }
    out.push(selector)
  }
  return out
}

const XP_FUZZ = fuzzXPath()
const XP_SELECTORS = [...XP_CORPUS, ...XP_FUNCTIONS, ...XP_ERRORS, ...XP_FUZZ]

// Each script is a window of the corpus, so one case stays readable in the diff.
for (let start = 0; start < XP_SELECTORS.length; start += 120) {
  add(
    ...XP2_WORLD,
    ...XP_SELECTORS.slice(start, start + 120).map((selector) => tool('query_nodes', { selector }))
  )
}
// The same corpus against the second page, and the tool's page/limit branches.
add(...XP2_WORLD, ...XP_CORPUS.slice(0, 40).map((selector) => tool('query_nodes', { selector, page: 'Second' })))
add(...XP2_WORLD, tool('switch_page', { page: 'Second' }), ...XP_CORPUS.slice(0, 25).map((selector) => tool('query_nodes', { selector })))
add(...XP2_WORLD, tool('query_nodes', { selector: '//*', page: 'Nope' }), tool('query_nodes', { selector: '//*', page: '' }), tool('query_nodes', { selector: '//*', limit: 2 }), tool('query_nodes', { selector: '//*', limit: 0 }))

// Round 2: `fn:trace` prints through `console.log`; the driver collects that text into the
// script output as `"trace"`, so it is compared like any other result.
const XP_TRACE: string[] = [
  '//*[trace(@name)]',
  '//*[trace(1)]',
  '//*[trace((1,2,3))]',
  '//*[trace((1,2,3), "nums")]',
  '//*[trace(@name, "label with \\ backslash")]',
  '//*[trace(@name, "a""b")]',
  '//*[trace((), "empty")]',
  '//*[trace(xs:date("2020-01-02"), "")]',
  '//*[trace(//FRAME[1], "node")]',
  '//*[trace(//FRAME[1]/@name, "attr")]',
  '//*[trace("", "blank value")]',
  '//*[trace(1.5)]',
  '//*[trace(true())]',
  '//*[trace(xs:date("2020-01-02"))]',
  '//*[trace(//FRAME[1]//TEXT[1])]',
  '//*[if (matches(@name, "A")) then trace(@name, "matched") else @name]',
  '//*[trace(//FRAME[1]/@*, "attrs")]'
]
add(...XP2_WORLD, ...XP_TRACE.map((selector) => tool('query_nodes', { selector })))

// Round 2: the document's design memory around a tool call (`design-memory/guard.ts`,
// `rust/shared/core-editor/src/e10/guard.rs`): a refused edit is put back and answers with the
// refusal, a warned one keeps its change and carries the warning, a passing one is plain, and
// without a memory the guard's field does nothing. `group_nodes` copies its sources' values, so
// an off-system value on a copied layer is allowed.
const GUARD_MEMORY: Op = {
  version: 1,
  colors: { fromSystem: false, values: [], enforce: 'refuse' },
  fonts: { fromSystem: false, values: [], enforce: 'refuse' },
  fontSizes: { fromSystem: false, values: [12], enforce: 'refuse' },
  spacing: { fromSystem: false, values: [], enforce: 'refuse' },
  radius: { fromSystem: false, values: [4], enforce: 'refuse' },
  decisions: [],
  examples: []
}
const guardRun = (mode: string, args: Op): Op => ({
  op: 'toolRun',
  name: 'update_node',
  args,
  designMemory: mode
})
const guardWorld: Op[] = [
  node('TEXT', P, {
    text: 'Hi',
    fontFamily: 'Inter',
    fontSize: 12,
    width: 100,
    height: 20
  }),
  { op: 'designMemorySet', memory: GUARD_MEMORY }
]
// The text is the first layer after START's `editorCreate`, so its id is 0:3.
const guardNode = { op: 'editorGetNode', id: '0:3' }
const offSystem = { id: '0:3', font_size: 13 }
add(...guardWorld, guardRun('refuse', offSystem), guardNode)
add(...guardWorld, guardRun('warn', offSystem), guardNode)
add(...guardWorld, guardRun('refuse', { id: '0:3', font_size: 12 }), guardNode)
add(...guardWorld, guardRun('other', offSystem), guardNode)
// No memory at all: the field is ignored and the call runs plainly.
add(...guardWorld.slice(0, 1), { op: 'designMemorySet' }, guardRun('refuse', offSystem), guardNode)
// A call that throws is put back whole and answers with the tool's error.
add(...guardWorld, guardRun('refuse', { id: '9:9', font_size: 13 }), guardNode)
// A copying call: the off-system value 13 on a copied layer is allowed, as its source vouched.
add(
  node('TEXT', P, { text: 'Hi', fontFamily: 'Inter', fontSize: 13, width: 100, height: 20 }),
  node('FRAME', P, { name: 'Box', width: 50, height: 50 }),
  { op: 'designMemorySet', memory: GUARD_MEMORY },
  tool('group_nodes', { ids: ['0:3', '0:4'] }),
  { op: 'editorGetNode', id: '0:3' }
)
// A call that is not copying does not vouch for its target's existing values: the frame's own
// child has corner radius 24, but setting it on the frame is a new value the memory refuses.
add(
  node('FRAME', P, { name: 'Card', width: 200, height: 100, cornerRadius: 0 }),
  node('RECTANGLE', '0:3', { name: 'Inner', width: 50, height: 50, cornerRadius: 24 }),
  { op: 'designMemorySet', memory: GUARD_MEMORY },
  {
    op: 'toolRun',
    name: 'update_node',
    args: { id: '0:3', corner_radius: 24 },
    designMemory: 'refuse'
  },
  { op: 'editorGetNode', id: '0:3' }
)

// Milestone 3 (lane E10R): the text, font and render tools (`tools/modify/text.ts`,
// `tools/modify/fonts.ts`, `tools/create/render.ts`), their `loadFonts` step and the font read
// tools. The text cases load fonts when their faces are named, so most run without any network.
const FONT_EXTRA_TOOLS = [
  'render',
  'set_text',
  'set_text_properties',
  'set_font',
  'set_font_range',
  'set_text_range_style',
  'set_text_resize',
  'replace_fonts',
  'get_font_status',
  'list_fonts',
  'list_available_fonts'
]
add({ op: 'toolTable', names: FONT_EXTRA_TOOLS })
add(...FONT_EXTRA_TOOLS.map((name) => ({ op: 'toolSchema', name })))

const FONT_WORLD: Op[] = [
  node('TEXT', P, { name: 'Title', text: 'Hello world', width: 80, height: 20, fontSize: 16 }), // 0:3
  node('TEXT', P, { name: 'Auto', text: 'Hi', width: 10, height: 10, textAutoResize: 'WIDTH_AND_HEIGHT' }), // 0:4
  node('TEXT', P, { name: 'Runs', text: 'Hello world', width: 80, height: 14, styleRuns: [{ start: 0, length: 5, style: { fontWeight: 700 } }, { start: 6, length: 5, style: { fontWeight: 700, italic: true } }] }), // 0:5
  node('TEXT', P, { name: 'Emoji', text: 'a👍b', width: 40, height: 16 }), // 0:6
  node('FRAME', P, { name: 'Box', width: 100, height: 100 }), // 0:7
  node('TEXT', '0:7', { name: 'Inside', text: 'x', width: 20, height: 10 }) // 0:8
]

// A text layer whose only purpose is to load every Inter face the cases below read (Regular,
// Bold, Bold Italic) in its own script, so a case that depends on loaded fonts replays the same
// alone and in recorded order.
const LOADER_FIELDS: Op = {
  name: 'Loader',
  text: 'Load Inter Regular',
  width: 20,
  height: 10,
  styleRuns: [
    { start: 0, length: 9, style: { fontWeight: 700 } },
    { start: 9, length: 9, style: { fontWeight: 700, italic: true } }
  ]
}
const LOADER: Op = node('TEXT', P, LOADER_FIELDS) // 0:9 after FONT_WORLD
const LOAD_INTER: Op = tool('set_text', { id: '0:9', text: 'Load Inter Regular' })
// After no earlier node: the loader takes id 0:3.
const LOADER_FIRST: Op = node('TEXT', P, LOADER_FIELDS)
const LOAD_INTER_FIRST: Op = tool('set_text', { id: '0:3', text: 'Load Inter Regular' })

// Font read tools before and after a tool loads the faces. Unloaded-font refusals run before
// any face is loaded in this first FONT script (a FRAME's `textFonts` is empty, so `loadFonts`
// cannot load the face the accessor checks).
add(
  ...FONT_WORLD,
  tool('get_font_status'),
  tool('list_fonts'),
  tool('list_fonts', { scope: 'document' }),
  tool('set_text', { id: '0:7', text: 'x' }),
  tool('set_text_resize', { id: '0:7', mode: 'HEIGHT' }),
  tool('set_font_range', { id: '0:3', start: 0, end: 5, color: '#ff0000' }),
  tool('get_font_status'),
  tool('set_text', { id: '0:3', text: 'Hi' }),
  tool('get_font_status'),
  tool('list_fonts', { scope: 'document' }),
  tool('get_node', { id: '0:3' })
)
add(...FONT_WORLD, tool('set_text', { id: '0:4', text: 'A much longer text' }), tool('get_node', { id: '0:4' }))
add(...FONT_WORLD, tool('set_text', { id: '0:5', text: 'Changed' }), tool('get_node', { id: '0:5', include_text_runs: true }))
add(...FONT_WORLD, tool('set_text', { id: '0:3', text: 'Line one\nLine two' }), tool('get_node', { id: '0:3' }), tool('set_text', { id: '0:3', text: '' }), tool('get_node', { id: '0:3' }))
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('set_text', { id: '9:9', text: 'x' }), tool('set_text', { id: '0:7', text: 'x' }), tool('set_text', {}), tool('set_text', { id: '0:3', text: 5 }), tool('set_text', { id: '0:3', text: 'ok', extra: 1 }))

// set_font: whole face, size, per-range axes, and the validation and load errors.
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('set_font', { id: '0:3', family: 'Inter', style: 'Bold', size: 20 }), tool('get_node', { id: '0:3' }), tool('set_font', { id: '0:3', size: 22 }), tool('get_node', { id: '0:3' }), tool('get_font_status'))
add(...FONT_WORLD, tool('set_font', { id: '0:3', family: 'Inter', style: 'SemiBold', variations: { wght: 650 } }), tool('get_node', { id: '0:3' }), tool('set_font', { id: '0:3', variations: { wght: 450 } }), tool('get_node', { id: '0:3' }), tool('set_font', { id: '0:3', family: 'Inter', style: 'Italic' }), tool('get_node', { id: '0:3' }))
add(...FONT_WORLD, tool('set_font', { id: '9:9', family: 'Inter' }), tool('set_font', { id: '0:3', variations: { w: 1 } }), tool('set_font', { id: '0:3', family: 'Nope' }), tool('set_font', { id: '0:3', variations: { nope: 1 } }), tool('set_font', { id: '0:3', size: 0 }), tool('set_font', { id: '0:3', family: 'Inter', style: 5 }))

// set_font_range: size, colour, link, face and axes, features, and the range/argument errors.
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('set_font_range', { id: '0:3', start: 0, end: 5, color: '#ff0000' }), tool('get_node', { id: '0:3' }), tool('set_font_range', { id: '0:3', start: 0, end: 5, size: 9 }), tool('set_font_range', { id: '0:3', start: 0, end: 5, hyperlink: 'example.com' }), tool('get_node', { id: '0:3', include_text_runs: true }))
add(...FONT_WORLD, tool('set_font_range', { id: '0:3', start: 0, end: 5, family: 'Inter', style: 'Bold', variations: { wght: 600 } }), tool('get_node', { id: '0:3', include_text_runs: true }), tool('set_font_range', { id: '0:3', start: 0, end: 5, font_features: { TNUM: true, LIGA: false } }), tool('get_node', { id: '0:3', include_text_runs: true }), tool('set_font_range', { id: '0:3', start: 0, end: 5, hyperlink: null }), tool('set_font_range', { id: '0:3', start: 1, end: 3, color: 'nope' }))
add(...FONT_WORLD, tool('set_font_range', { id: '0:3', start: 0, end: 5, hyperlink: 'mailto:hi@example.com', font_features: { LIGA: true }, size: 12 }), tool('get_node', { id: '0:3', include_text_runs: true }))
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('set_font_range', { id: '9:9', start: 0, end: 1, size: 12 }), tool('set_font_range', { id: '0:7', start: 0, end: 1, size: 12 }), tool('set_font_range', { id: '0:3', start: 0, end: 1 }), tool('set_font_range', { id: '0:3', start: 5, end: 2, color: '#f00' }), tool('set_font_range', { id: '0:3', start: 0, end: 99, color: '#f00' }), tool('set_font_range', { id: '0:3', start: 2, end: 3, color: '#f00' }), tool('set_font_range', { id: '0:6', start: 1, end: 3, size: 10 }), tool('set_font_range', { id: '0:3', start: 0, end: 1, variations: { w: 1 } }), tool('set_font_range', { id: '0:3', start: 0, end: 1, variations: { nope: 1 } }))

// set_text_range_style and set_text_resize.
add(...FONT_WORLD, tool('set_text_range_style', { id: '0:3', start: 0, end: 5, line_height: 12, letter_spacing: 2, text_case: 'UPPER', text_decoration: 'UNDERLINE' }), tool('get_node', { id: '0:3', include_text_runs: true }), tool('set_text_range_style', { id: '0:3', start: 0, end: 5, line_height: 0 }), tool('set_text_range_style', { id: '0:3', start: 6, end: 11, text_case: 'LOWER' }), tool('get_node', { id: '0:3', include_text_runs: true }))
add(...FONT_WORLD, tool('set_text_range_style', { id: '0:3', start: 0, end: 5 }), tool('set_text_range_style', { id: '9:9', start: 0, end: 1, line_height: 2 }), tool('set_text_range_style', { id: '0:7', start: 0, end: 1, line_height: 2 }), tool('set_text_range_style', { id: '0:3', start: 5, end: 2, line_height: 2 }), tool('set_text_range_style', { id: '0:3', start: 0, end: 99, line_height: 2 }), tool('set_text_range_style', { id: '0:6', start: 1, end: 2, letter_spacing: 1 }))
add(...FONT_WORLD, tool('set_text_resize', { id: '0:3', mode: 'HEIGHT' }), tool('get_node', { id: '0:3' }), tool('set_text_resize', { id: '0:3', mode: 'WIDTH_AND_HEIGHT' }), tool('get_node', { id: '0:3' }), tool('set_text_resize', { id: '0:3', mode: 'TRUNCATE' }), tool('set_text_resize', { id: '9:9', mode: 'NONE' }), tool('set_text_resize', { id: '0:3', mode: 'BAD' }))

// replace_fonts: whole layers, runs, text styles, and a doubly replaced face.
add(...FONT_WORLD, tool('replace_fonts', { replacements: [{ from: { family: 'Inter', style: 'Bold' }, to: { family: 'Inter', style: 'Regular' } }] }), tool('get_node', { id: '0:5', include_text_runs: true }), tool('replace_fonts', { replacements: [{ from: { family: 'Inter', style: 'Italic' }, to: { family: 'Inter', style: 'Regular' } }] }), tool('get_node', { id: '0:5', include_text_runs: true }))
add(...FONT_WORLD, tool('replace_fonts', { replacements: [{ from: { family: 'Inter', style: 'Regular' }, to: { family: 'Inter', style: 'Bold' } }, { from: { family: 'Inter', style: 'Regular' }, to: { family: 'Inter', style: 'Bold' } }] }), tool('replace_fonts', { replacements: [] }), tool('replace_fonts', { replacements: [{ from: { family: 'Inter' }, to: { family: 'Inter', style: 'Bold' } }] }))

// set_text_properties, now recorded on the font host.
add(...FONT_WORLD, tool('set_text_properties', { id: '0:3', align_horizontal: 'CENTER', align_vertical: 'BOTTOM', auto_resize: 'HEIGHT', direction: 'RTL', text_decoration: 'STRIKETHROUGH', font_features: { TNUM: true } }), tool('get_node', { id: '0:3' }))
add(...FONT_WORLD, tool('set_text_properties', { id: '0:3', hyperlink: 'https://example.com' }), tool('get_node', { id: '0:3', include_text_runs: true }), tool('set_text_properties', { id: '0:3', hyperlink: null, font_features: { LIGA: false } }), tool('get_node', { id: '0:3', include_text_runs: true }))
add(...FONT_WORLD, tool('set_text_properties', { id: '9:9', align_horizontal: 'LEFT' }), tool('set_text_properties', { id: '0:7', align_horizontal: 'LEFT' }), tool('set_text_properties', { id: '0:3', hyperlink: 'ftp://x' }), tool('set_text_properties', { id: '0:3', font_features: { X: true } }))

// render: elements, paths, multiple roots, placement, replacement and errors.
add(node('TEXT', P, { name: 'Loader', text: 'x', width: 20, height: 10 }), tool('set_text', { id: '0:3', text: 'Load Inter Regular' }), tool('render', { jsx: '<Frame name="R"><Text>Hi</Text></Frame>' }), tool('get_page_tree'), tool('render', { jsx: '<Vector d="M0 0 L10 10" stroke="#000"/>' }), tool('get_page_tree'))
add(tool('render', { jsx: '<Frame/><Frame name="B"/>' }), tool('get_page_tree'), tool('render', { jsx: '<Rectangle width={20} height={20}/>', insert_index: 0 }), tool('get_page_tree'))
add(node('FRAME', P, { name: 'Box', x: 10, y: 20, width: 100, height: 80 }), node('TEXT', '0:3', { name: 'Old', text: 'Old', x: 2, y: 3 }), tool('render', { replace_id: '0:4', jsx: '<Rectangle width={20} height={20}/>' }), tool('get_page_tree'), tool('render', { jsx: '<Frame name="Child"/>', parent_id: '0:3', x: 5, y: 6 }), tool('get_node', { id: '0:3' }))
add(tool('render', { replace_id: '9:9', jsx: '<Frame/>' }), tool('render', { jsx: '<Frame/>', insert_index: -1 }), tool('render', { jsx: '<Frame/>', insert_index: 1.5 }), tool('render', { jsx: '<Frame/>', parent_id: '9:9' }), tool('render', { jsx: '<Frame/>', parent_id: '0:1' }), tool('render', { jsx: 'not jsx' }), tool('render', {}), tool('render', { jsx: 5 }), tool('render', { jsx: '<Frame/>', extra: 1 }))

// Milestone 3 review fixes (lane E10R2): measuring precedence, assertions, render warnings
// and component properties, falsy strings, UTF-16 tags, hyperlink URLs, renames, generic
// families, shared text styles, Vector style/props validation and replacement placement.
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('set_text', { id: '0:4', text: 'Measured after load' }), { op: 'updateNode', id: '0:4', changes: { text: 'Measured text' } }, tool('get_node', { id: '0:4' }))
add(node('TEXT', P, { name: 'Loader', text: 'x', width: 20, height: 10 }), tool('set_text', { id: '0:3', text: 'x' }), tool('render', { jsx: '<Frame flex="col" w={40}><Text w={200} h={100} grow={1}>Hello world</Text></Frame>' }), tool('get_page_tree'))
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('render', { jsx: '<Frame flex="col"><Text w={30}>Hello world</Text></Frame>' }), tool('get_page_tree'))
add(LOADER_FIRST, LOAD_INTER_FIRST, tool('render', { jsx: '<Component name="Btn"><Text text={property("label", "Hi")}/></Component>' }), tool('get_page_tree'))
add(LOADER_FIRST, LOAD_INTER_FIRST, tool('render', { jsx: '<Frame bogusProp={1} w="big"><Text>Hi</Text></Frame>' }), tool('get_page_tree'))
add(tool('render', { jsx: '<Frame shadow={dropShadow({ blur: 4, x: 1, y: 2, radius: 3, spread: 0, visible: true })}/>' }), tool('get_page_tree'))
add(tool('render', { jsx: '<Frame w={unknownIdent}/>' }))
add(tool('render', { jsx: '<Icon/>' }), tool('render', { jsx: '<svg/>' }), tool('render', { jsx: '<svg><g/></svg>' }))
add(tool('render', { jsx: '<Vector d="M10 10 L30 30" style={{ width: 50, height: 50 }} />' }), tool('get_page_tree'))
add(tool('render', { jsx: '<Vector fillRule="invalid" />' }))
add(tool('render', { jsx: '<Vector d="M0 0 C 10 0 10 10 20 10" />' }), tool('render', { jsx: '<Vector d="M nope"/>' }), tool('render', { jsx: '<Vector paths={[{ windingRule: "EVENODD", data: "M0 0 L10 10 Z" }]}/>' }), tool('render', { jsx: '<Vector d="M0 0 L1 1" paths={[{ windingRule: "NONZERO", data: "M0 0 L1 1 Z" }]}/>' }), tool('get_page_tree'))
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('set_font', { id: '0:3', family: '' }), tool('set_font', { id: '0:3', style: '', variations: { wght: 500 } }), tool('get_node', { id: '0:3' }), tool('set_font_range', { id: '0:3', start: 0, end: 5, family: '' }), tool('set_font_range', { id: '0:3', start: 0, end: 5, color: '#ff0000', style: '' }), tool('get_node', { id: '0:3', include_text_runs: true }))
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('set_font_range', { id: '0:3', start: 0, end: 1, variations: { w: 1 }, font_features: { X: true } }), tool('set_font_range', { id: '0:3', start: 0, end: 1, font_features: { X: true } }))
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('set_font', { id: '0:3', variations: { 'ab😀': 1 } }), tool('set_font', { id: '0:3', variations: { '😀😀😀😀': 1 } }), tool('set_font_range', { id: '0:3', start: 0, end: 1, font_features: { 'aéa': true } }), tool('set_font_range', { id: '0:3', start: 0, end: 1, variations: { 'ab😀': 1 } }))
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('set_font_range', { id: '0:3', start: 0, end: 5, hyperlink: 'http:EXAMPLE.COM' }), tool('get_node', { id: '0:3', include_text_runs: true }), tool('set_font_range', { id: '0:3', start: 0, end: 5, hyperlink: 'http://ex:abc' }), tool('set_font_range', { id: '0:3', start: 0, end: 5, hyperlink: 'http://[invalid' }), tool('set_text_properties', { id: '0:3', hyperlink: 'EXAMPLE.com/path?q=1' }), tool('get_node', { id: '0:3', include_text_runs: true }))
add(node('TEXT', P, { name: 'Old', text: 'Old', autoRename: true }), tool('set_text', { id: '0:3', text: '\uFEFFHello\uFEFF' }), tool('get_node', { id: '0:3' }))
add(node('SHAPE_WITH_TEXT', P, { name: 'Old shape', autoRename: true }), node('TEXT', '0:3', { name: 'Body', text: 'Old' }), tool('set_text', { id: '0:4', text: 'New label' }), tool('get_node', { id: '0:3' }))
add(node('TEXT', P, { name: 'Fixed', text: 'Old', autoRename: false }), tool('set_text', { id: '0:3', text: 'New' }), tool('get_node', { id: '0:3' }))
add(node('TEXT', P, { name: 'Style', sharedStyleType: 'TEXT', fontFamily: 'Inter', fontWeight: 400, text: 'x', width: 20, height: 10 }), node('TEXT', P, { name: 'Run', text: 'xy', width: 20, height: 10, styleRuns: [{ start: 0, length: 1, style: { fontFamily: '' } }] }), tool('replace_fonts', { replacements: [{ from: { family: 'Inter', style: 'Regular' }, to: { family: 'Inter', style: 'Bold' } }] }), tool('get_node', { id: '0:3' }), tool('get_node', { id: '0:4', include_text_runs: true }))
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('set_font', { id: '0:3', family: 'sans-serif', style: 'Regular' }), tool('get_node', { id: '0:3' }), tool('get_font_status'), tool('list_fonts', { scope: 'document' }), tool('set_font', { id: '0:3', family: 'system-ui', style: 'Bold' }), tool('get_node', { id: '0:3' }), tool('list_available_fonts'))
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('set_font', { id: '0:3', family: 'Inter', style: 'Regular' }), tool('get_node', { id: '0:3' }), tool('set_font', { id: '0:4', variations: { wght: 500 } }), tool('get_node', { id: '0:4' }), tool('set_text_resize', { id: '0:3', mode: 'HEIGHT' }), tool('get_node', { id: '0:3' }), tool('set_font', { id: '0:3', size: 20 }), tool('get_node', { id: '0:3' }), tool('set_text', { id: '0:3', text: '' }), tool('set_font', { id: '0:3', variations: { wght: 500 } }), tool('get_node', { id: '0:3' }))
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('set_font', { id: '0:3', family: 'Noto Naskh Arabic', style: 'Regular', variations: { wght: 500 } }), tool('set_font', { id: '0:5', variations: { wght: 450 } }), tool('get_node', { id: '0:5' }), tool('set_font', { id: '0:7', family: 'Inter' }))
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('set_font_range', { id: '0:6', start: 2, end: 3, size: 10 }), tool('set_font_range', { id: '0:3', start: 0, end: 5, variations: { wght: 500 } }), tool('get_node', { id: '0:3', include_text_runs: true }), tool('set_font_range', { id: '0:3', start: 0, end: 5, font_features: { TNUM: true }, variations: { wght: 550 } }), tool('get_node', { id: '0:3', include_text_runs: true }), tool('set_font_range', { id: '0:3', start: 0, end: 5, color: 'rgba(255, 0, 0, 0.5)' }), tool('set_font_range', { id: '0:3', start: 0, end: 5, hyperlink: '' }), tool('get_node', { id: '0:3', include_text_runs: true }))
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('set_text_range_style', { id: '0:3', start: 0, end: 5, letter_spacing: -2, text_case: 'TITLE', text_decoration: 'STRIKETHROUGH' }), tool('get_node', { id: '0:3', include_text_runs: true }), tool('set_text_range_style', { id: '0:3', start: 0, end: 5, text_case: 'SMALL_CAPS' }), tool('set_text_range_style', { id: '0:3', start: 0, end: 5, line_height: -1 }), tool('set_text_range_style', { id: '0:3', start: 1, end: 3, line_height: 2 }), tool('set_text_range_style', { id: '0:3', start: 2, end: 2, line_height: 2 }), tool('set_text_range_style', { id: '0:3', start: 0, end: 5, text_case: 'ORIGINAL', text_decoration: 'NONE' }), tool('set_text_range_style', {}))
add(...FONT_WORLD, LOADER, LOAD_INTER, tool('set_text_resize', { id: '0:7', mode: 'NONE' }), tool('set_text_resize', { id: '0:3', mode: 'NONE' }), tool('get_node', { id: '0:3' }), tool('set_text_resize', {}), tool('set_text_resize', { id: '0:3', mode: 'HEIGHT', extra: 1 }))
add(tool('render', { jsx: '<Frame/>', parent_id: '0:2' }), tool('render', { jsx: '<Frame/>' }), tool('get_page_tree'))

// Lane E10R3: the branches the REVL review named, with their errors.
add(
  tool('list_available_fonts', { family: 'Inter' }),
  tool('list_available_fonts', { family: 'noto' }),
  tool('list_available_fonts', { family: 'NOT A REAL FAMILY' })
)
add(LOADER_FIRST, LOAD_INTER_FIRST, tool('render', { jsx: '<Icon name="lucide:heart"/>' }), tool('get_page_tree'))
add(tool('render', { jsx: '<Icon name="lucide:nope"/>' }))
add(tool('render', { jsx: '<Icon name="heart"/>' }))
add(LOADER_FIRST, LOAD_INTER_FIRST, tool('render', { jsx: '<Icon name="lucide:star"/>' }), tool('get_page_tree'))
add(LOADER_FIRST, LOAD_INTER_FIRST, tool('render', { jsx: '<Icon name="lucide:edit"/>' }), tool('get_page_tree'))
add(LOADER_FIRST, LOAD_INTER_FIRST, tool('render', { jsx: '<Icon name="material-symbols-outlined:home"/>' }), tool('get_page_tree'))
add(LOADER_FIRST, LOAD_INTER_FIRST, tool('render', { jsx: '<Icon name="lucide:unrecorded"/>' }))
add(LOADER_FIRST, LOAD_INTER_FIRST, tool('render', { jsx: '<Icon name="material-symbols-outlined:nope"/>' }))
add(LOADER_FIRST, LOAD_INTER_FIRST, tool('render', { jsx: '<Component name="C"><Icon name="lucide:heart" visible={property("show", false)}/></Component>' }), tool('get_page_tree'))
add(LOADER_FIRST, LOAD_INTER_FIRST, tool('render', { jsx: '<Icon name="lucide:heart" visible={false}/>' }), tool('get_page_tree'))
add(LOADER_FIRST, LOAD_INTER_FIRST, tool('render', { jsx: '<svg viewBox="0 0 10 10" visible={false}><rect width="5" height="5"/></svg>' }), tool('get_page_tree'))
add(LOADER_FIRST, LOAD_INTER_FIRST, tool('render', { jsx: '<svg viewBox="0 0 10 10"><path d="M0 0 L10 10" fill="notacolor"/></svg>' }), tool('get_page_tree'))
add(LOADER_FIRST, LOAD_INTER_FIRST, tool('render', { jsx: '<svg viewBox="0 0 24 24" w={16}><path d="M0 0 L10 10 Z" fill="currentColor"/></svg>' }), tool('get_page_tree'))
add(tool('render', { jsx: '<svg viewBox="0 0 10 10" size={20} body="<circle cx=\"5\" cy=\"5\" r=\"4\" fill=\"#ff0000\"/>" />' }), tool('get_page_tree'))
add(tool('render', { jsx: '<svg viewBox="0 0 10 10"><rect x="0" y="0" width="5" height="5"/></svg>' }), tool('get_page_tree'))
add(tool('render', { jsx: '<Frame w={null.foo}/>' }))
add(
  LOADER_FIRST,
  LOAD_INTER_FIRST,
  tool('render', { jsx: '<Component name="C"><Frame visible={property("show", true)} w={10} h={10}/></Component>' }),
  tool('get_page_tree')
)
add(
  LOADER_FIRST,
  LOAD_INTER_FIRST,
  tool('render', { jsx: '<Component name="A" w={10} h={10}/><Component name="C"><Instance of={property("icon", "A")}/></Component>' }),
  tool('get_page_tree')
)
add(
  LOADER_FIRST,
  LOAD_INTER_FIRST,
  tool('render', { jsx: '<Component name="C"><Text text={property("label")}/></Component>' })
)
add(
  LOADER_FIRST,
  LOAD_INTER_FIRST,
  tool('render', { jsx: '<Component name="C"><Text text={property("a", "x")}/><Text text={property("b", "y")}/><Frame visible={property("c", true)}/></Component>' }),
  tool('get_page_tree')
)
add(
  LOADER_FIRST,
  LOAD_INTER_FIRST,
  tool('render', { jsx: '<Component name="C"><Text text={{ name: "x", defaultValue: "y" }} /></Component>' }),
  tool('get_page_tree')
)
add(
  LOADER_FIRST,
  LOAD_INTER_FIRST,
  tool('render', { jsx: '<Frame custom={{ name: "x", defaultValue: "y" }} />' }),
  tool('get_page_tree')
)
add(
  tool('render', { jsx: '<ComponentSet name="Btn"><Component name="State=On" w={10} h={10}/><Component name="State=Off" w={10} h={10}/></ComponentSet>' }),
  tool('get_page_tree')
)
add(LOADER_FIRST, LOAD_INTER_FIRST, tool('render', { jsx: '<Frame style={{ opacity: "bad" }} />' }))
add(LOADER_FIRST, LOAD_INTER_FIRST, tool('render', { jsx: '<Frame name="Box" ref="notref" />' }))
add(
  LOADER_FIRST,
  LOAD_INTER_FIRST,
  tool('render', { jsx: '<Frame name="Dup" w={10} h={10}/><Frame name="Dup" w={10} h={10}/><Connector from="Dup" to="Missing"/>' }),
  tool('get_page_tree')
)
add(
  LOADER_FIRST,
  LOAD_INTER_FIRST,
  tool('render', { jsx: '<Component name="MySwitch" properties={{ label: { type: "TEXT", defaultValue: "On" } }}><Text text={property("label", "On")}/></Component><Switch.Root component="MySwitch" label="Off" />' }),
  tool('get_page_tree')
)
add(
  LOADER_FIRST,
  LOAD_INTER_FIRST,
  tool('render', { jsx: '<Component name="Old"><Text text={property("label", "Hi")}/></Component>' }),
  tool('render', { replace_id: '0:4', jsx: '<Frame name="R"><Instance of="Old" label="x"/></Frame>' })
)
add(
  node('TEXT', P, { name: 'Para', text: 'a\nb', width: 80, height: 14, textParagraphs: [{ listType: 'ORDERED', indentation: 1, paragraphSpacing: 12 }, { listType: 'NONE', indentation: 0 }] }),
  tool('set_text', { id: '0:3', text: 'x\ny' }),
  tool('get_node', { id: '0:3' })
)
add(
  node('STICKY', P, { name: 'Old', width: 100, height: 100, autoRename: true }),
  node('TEXT', '0:3', { name: 'Body', text: 'Old' }),
  node('TEXT', '0:3', { name: 'Author', text: 'Me' }),
  tool('set_text', { id: '0:4', text: 'New note' }),
  tool('get_node', { id: '0:3' })
)
add(
  node('CONNECTOR', P, { name: 'Old', width: 100, height: 0, autoRename: true }),
  node('VECTOR', '0:3', { width: 100, height: 0 }),
  node('RECTANGLE', '0:3', { width: 10, height: 10 }),
  node('TEXT', '0:3', { name: 'Label', text: 'Old' }),
  tool('set_text', { id: '0:6', text: 'New' }),
  tool('get_node', { id: '0:3' })
)
add(node('TEXT', P, { name: 'Old', text: 'Old', autoRename: true }), tool('set_text', { id: '0:3', text: '   ' }), tool('get_node', { id: '0:3' }))
add(
  node('TEXT', P, { name: 'Style', sharedStyleType: 'TEXT', internalOnly: true, fontFamily: 'Inter', fontWeight: 400, text: 'x', width: 20, height: 10 }),
  node('TEXT', P, { name: 'Label', fontFamily: 'Inter', fontWeight: 400, text: 'y', width: 20, height: 10 }),
  tool('replace_fonts', {
    replacements: [
      { from: { family: 'Inter', style: 'regular' }, to: { family: 'Inter', style: 'Bold' } },
      { from: { family: 'Noto Naskh Arabic', style: 'Regular' }, to: { family: 'Inter', style: 'Regular' } }
    ]
  }),
  tool('get_node', { id: '0:3' }),
  tool('get_node', { id: '0:4' })
)
add(
  ...FONT_WORLD,
  LOADER,
  LOAD_INTER,
  tool('set_font_range', { id: '0:3', start: 0, end: 5, color: '' }),
  tool('set_font_range', { id: '0:3', start: 0, end: 5, style: '' }),
  tool('set_font_range', { id: '0:3', start: 0, end: 5, color: 'red' }),
  tool('get_node', { id: '0:3', include_text_runs: true })
)
add(
  node('TEXT', P, { name: 'Missing', text: 'Hi', fontFamily: 'Nope', width: 40, height: 20 }),
  tool('set_text_properties', { id: '0:3', auto_resize: 'HEIGHT' })
)
add(
  node('TEXT', P, { name: 'Old', text: 'Old', autoRename: true }),
  tool('set_text', { id: '0:3', text: '\u0085Hello\u0085' }),
  tool('get_node', { id: '0:3' })
)
add(
  ...FONT_WORLD,
  LOADER,
  LOAD_INTER,
  tool('set_font_range', { id: '0:3', start: 0, end: 5, hyperlink: '\u0085example.com' }),
  tool('get_node', { id: '0:3', include_text_runs: true })
)

// Inputs a gate's held-out draw found, kept as it wrote them.
const found = readFileSync(join(import.meta.dirname, 'found-inputs.jsonl'), 'utf8').trimEnd()
const before = scripts.length

// The argument schema of every tool that no script above describes.
for (const name of [
  'batch_update', 'boolean_exclude', 'boolean_intersect', 'boolean_subtract', 'boolean_union',
  'clone_node', 'combine_as_variants', 'create_collection', 'create_component', 'create_instance',
  'create_page', 'create_shape', 'create_slice', 'create_variations', 'delete_collection',
  'delete_node', 'delete_variable', 'describe', 'detach_instance', 'find_nodes', 'flatten_nodes',
  'get_css', 'get_current_page', 'get_node', 'get_page_tree', 'get_reactions', 'get_selection',
  'get_variable', 'group_nodes', 'list_collections', 'list_pages', 'list_variations',
  'node_ancestors', 'node_bindings', 'node_bounds', 'node_children', 'node_move', 'node_resize',
  'node_to_component', 'node_tree', 'page_bounds', 'path_flip', 'path_get', 'pick_variation',
  'rename_node', 'reparent_node', 'rescale', 'select_nodes', 'set_blend', 'set_constraints',
  'set_effects', 'set_layout', 'set_layout_child', 'set_locked', 'set_minmax', 'set_opacity',
  'set_radius', 'set_rotation', 'set_stroke_align', 'set_visible', 'switch_page', 'sync_tokens',
  'token_drift', 'ungroup_node', 'update_node'
]) {
  add({ op: 'toolSchema', name })
}
// A file of `sync_tokens` and `token_drift` may carry other keys; a tool's own arguments may not.
const cssFile = { path: 'app.css', text: ':root { --space-pad: 8px }', name: 'app', size: 27 }
add(tool('token_drift', { files: [cssFile] }), tool('sync_tokens', { files: [cssFile] }))
add(
  tool('sync_tokens', { files: [{ path: 'app.css', tex0: ':root { --space-pad: 8px }' }] }),
  tool('sync_tokens', { files: [cssFile], extra: 1 })
)
// JSX that passes the transform and does not compile.
add(...['', ' ', '()', '1 = 2', 'return (', '<Frame></Frame>;'].map((jsx) => tool('render', { jsx })))

const lines = scripts.map((script) =>
  JSON.stringify({ fn: 'runEditorE10Script', args: [JSON.stringify(script)] })
)
lines.splice(before, 0, found)
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${lines.join('\n')}\n`)


