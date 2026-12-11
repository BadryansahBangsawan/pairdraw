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

const lines = scripts.map((script) =>
  JSON.stringify({ fn: 'runEditorE10Script', args: [JSON.stringify(script)] })
)
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${lines.join('\n')}\n`)
