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
import { writeFileSync } from 'node:fs'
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

const lines = scripts.map((script) =>
  JSON.stringify({ fn: 'runEditorE10Script', args: [JSON.stringify(script)] })
)
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${lines.join('\n')}\n`)
