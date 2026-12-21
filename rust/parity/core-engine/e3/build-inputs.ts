/**
 * Writes `e3/inputs.jsonl` for the E3 driver (`../e3.ts`): one
 * `{"fn":"runEditorE3Script","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts (`HAND`, then `CLIPBOARD`), one or more per operation group, with every error path the driver and
 *    the editor reach (no editor, bad arguments, read-only, `TypeError`s of the editor);
 * 2. generated scripts (mulberry32, seed `SEED`): a page of frames, sections, groups, components,
 *    instances and shapes on two pages, then random E3 and E1 operations on random layers and
 *    pages, each script ending with the editor's state, view, events and the slice's state.
 *
 * No script restores a page snapshot after a variable changed (that restore is not ported), or
 * deletes a page with the graph operations. The output is a pure function of this file: two runs
 * write the same bytes.
 *
 * Usage: node --import=<tsx loader> --import=<?raw loader> --conditions=bun \
 *   rust/parity/core-engine/e3/build-inputs.ts
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

import { htmlToDesignDocument } from '../../../../packages/dom-css/src/import/html.ts'
import { createHeadlessCSSRuntime } from '../../../../packages/dom-css/src/runtime/headless/runtime.ts'
import { deflateSync } from 'fflate'
import { fromUint8Array } from 'js-base64'

import { buildPairdrawClipboardHTML } from '../../../../packages/core/src/clipboard/pairdraw.ts'
import { parseFigBuffer } from '../../../../packages/fig/src/archive.ts'
import { encodeFigmaClipboard } from '../../../../packages/fig/src/clipboard/encode.ts'
import { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import { setIdSession } from '../../../../packages/scene-graph/src/ids.ts'
import type { NodeChange } from '../../../../packages/kiwi/src/fig/codec.ts'

const SEED = 20261215
const GENERATED = 200
const GENERATED_LENGTH = 24

type Op = Record<string, unknown>

const P = '0:2'
const node = (type: string, parent: string, overrides: Op = {}): Op => ({ op: 'createNode', type, parent, overrides })
const frame = (x: number, y: number, w: number, h: number, extra: Op = {}): Op =>
  node('FRAME', P, { x, y, width: w, height: h, ...extra })
const rect = (parent: string, x: number, y: number, extra: Op = {}): Op =>
  node('RECTANGLE', parent, { x, y, width: 20, height: 10, ...extra })
const select = (...ids: string[]): Op => ({ op: 'select', ids })
const UNDO: Op = { op: 'undoAction' }
const REDO: Op = { op: 'redoAction' }
const END: Op[] = [
  { op: 'editorState' },
  { op: 'editorEvents' },
  { op: 'editorEventLog' },
  { op: 'e3Events' },
  { op: 'e3State' },
  { op: 'editorView' }
]
const START: Op[] = [{ op: 'editorCreate' }, { op: 'e3Watch' }]
const tree = (id: string): Op => ({ op: 'editorGetChildren', id })
const nodeOf = (id: string): Op => ({ op: 'editorGetNode', id })
const num = (value: number): unknown => {
  if (Number.isNaN(value)) return { $num: 'NaN' }
  if (value === Infinity) return { $num: 'Infinity' }
  if (value === -Infinity) return { $num: '-Infinity' }
  if (Object.is(value, -0)) return { $num: '-0' }
  return value
}

const HAND: Op[][] = [
  // no editor: every operation of the slice
  [
    { op: 'e3Watch' },
    { op: 'e3Events' },
    { op: 'deleteSelected' },
    select(), { op: 'deleteSelected' },
    { op: 'duplicateSelected' },
    { op: 'duplicateNode', id: '0:2', parentId: '0:2', x: 0, y: 0 },
    { op: 'addPage' },
    { op: 'deletePage', pageId: P },
    { op: 'movePage', pageId: P, index: 0 },
    { op: 'renamePage', pageId: P, name: 'x' },
    { op: 'switchPage', pageId: P },
    { op: 'switchToNextPage' },
    { op: 'switchToPreviousPage' },
    { op: 'setPageColor', r: 0, g: 0, b: 0, a: 1 },
    { op: 'clearPageViewports' },
    { op: 'pan', dx: 1, dy: 1 },
    { op: 'setZoomAroundPoint', level: 2, centerX: 0, centerY: 0 },
    { op: 'applyZoom', delta: 2, centerX: 0, centerY: 0 },
    { op: 'zoomToBounds', minX: 0, minY: 0, maxX: 1, maxY: 1 },
    { op: 'zoomToArea', minX: 0, minY: 0, maxX: 1, maxY: 1 },
    { op: 'centerOn', x: 0, y: 0 },
    { op: 'zoomToFit' },
    { op: 'zoomTo100' },
    { op: 'zoomToSelection' },
    { op: 'zoomToNextFrame' },
    { op: 'zoomToPreviousFrame' },
    { op: 'zoomToLevel', level: 1 },
    { op: 'revealNodes', ids: [] },
    { op: 'screenToCanvas', x: 0, y: 0 },
    { op: 'viewportCanvasCenter' },
    { op: 'figCompression' },
    { op: 'setFigCompression', value: 'fast' },
    { op: 'snapshotPage', as: 'a' },
    { op: 'restorePageFromSnapshot', name: 'a' },
    { op: 'e3State' }
  ],
  // argument errors, checked before the editor
  [
    select(1), { op: 'deleteSelected' },
    { op: 'duplicateNode', id: 1 },
    { op: 'duplicateNode', id: 'a', parentId: null },
    { op: 'duplicateNode', id: 'a', parentId: 'b', x: 'x' },
    { op: 'duplicateNode', id: 'a', parentId: 'b', x: 1 },
    { op: 'addPage', name: 3 },
    { op: 'addPage', name: null },
    { op: 'deletePage' },
    { op: 'movePage', pageId: P },
    { op: 'movePage', index: 1 },
    { op: 'renamePage', pageId: P },
    { op: 'switchPage' },
    { op: 'setPageColor', r: 0, g: 0, b: 0 },
    { op: 'setPageColor', r: 'x' },
    { op: 'pan', dx: 1 },
    { op: 'setZoomAroundPoint', delta: 2, centerX: 0, centerY: 0 },
    { op: 'applyZoom', level: 2, centerX: 0, centerY: 0 },
    { op: 'applyZoom', delta: 2, centerX: 0 },
    { op: 'zoomToBounds', minX: 0, minY: 0, maxX: 1 },
    { op: 'zoomToArea', minY: 0, maxX: 1, maxY: 1 },
    { op: 'centerOn', x: 0, y: 0, zoom: 'x' },
    { op: 'centerOn', y: 0 },
    { op: 'zoomToLevel' },
    { op: 'revealNodes', ids: [1] },
    { op: 'revealNodes', ids: [], margin: 'x' },
    { op: 'screenToCanvas', x: 1 },
    { op: 'setFigCompression', value: 'tiny' },
    { op: 'setFigCompression', value: 3 },
    { op: 'snapshotPage' },
    { op: 'snapshotPage', as: 'a', pageId: 2 },
    { op: 'restorePageFromSnapshot' },
    ...START,
    { op: 'duplicateNode', id: 'nope', parentId: P, x: 0, y: 0 },
    { op: 'restorePageFromSnapshot', name: 'missing' },
    { op: 'setFigCompression', value: 'tiny' },
    ...END
  ],
  // read-only: edits are refused, views and reads pass
  [
    ...START,
    rect(P, 0, 0),
    frame(100, 0, 50, 50),
    select('0:3'),
    { op: 'setReadOnly', readOnly: true },
    { op: 'deleteSelected' },
    select('0:3'), { op: 'deleteSelected' },
    { op: 'duplicateSelected' },
    { op: 'duplicateNode', id: '0:3', parentId: P, x: 0, y: 0 },
    { op: 'duplicateNode', id: 'nope', parentId: P, x: 0, y: 0 },
    { op: 'addPage' },
    { op: 'deletePage', pageId: P },
    { op: 'movePage', pageId: P, index: 0 },
    { op: 'renamePage', pageId: P, name: 'x' },
    { op: 'setPageColor', r: 0, g: 0, b: 0, a: 1 },
    { op: 'setFigCompression', value: 'smaller' },
    { op: 'snapshotPage', as: 'a' },
    { op: 'restorePageFromSnapshot', name: 'a' },
    { op: 'restorePageFromSnapshot', name: 'b' },
    { op: 'viewportCanvasCenter' },
    { op: 'figCompression' },
    { op: 'pan', dx: 3, dy: 4 },
    { op: 'zoomToFit' },
    { op: 'zoomToNextFrame' },
    { op: 'switchPage', pageId: P },
    { op: 'switchToNextPage' },
    { op: 'clearPageViewports' },
    { op: 'screenToCanvas', x: 10, y: 20 },
    ...END
  ],
  // delete: the selection, locked layers, missing ids, next selection, undo and redo
  [
    ...START,
    rect(P, 0, 0),
    rect(P, 30, 0, { locked: true }),
    rect(P, 60, 0),
    frame(100, 0, 50, 50),
    rect('0:6', 5, 5),
    { op: 'deleteSelected' },
    select('0:3', '0:4', '0:7'),
    { op: 'deleteSelected' },
    tree(P),
    tree('0:6'),
    UNDO,
    tree(P),
    tree('0:6'),
    REDO,
    tree(P),
    UNDO,
    select('nope', '0:4', '0:5', '0:5'), { op: 'deleteSelected' },
    tree(P),
    UNDO,
    REDO,
    UNDO,
    ...END
  ],
  // delete inside groups: the group shrinks, and an emptied group goes, in one step
  [
    ...START,
    rect(P, 0, 0),
    rect(P, 50, 40),
    rect(P, 200, 0),
    select('0:3', '0:4'),
    { op: 'groupSelected' },
    select('0:4'), { op: 'deleteSelected' },
    nodeOf('0:6'),
    tree(P),
    UNDO,
    nodeOf('0:6'),
    select('0:3', '0:4'), { op: 'deleteSelected' },
    tree(P),
    UNDO,
    tree(P),
    tree('0:6'),
    REDO,
    tree(P),
    ...END
  ],
  // delete takes attached connectors with it; deleting into a slice is refused
  [
    ...START,
    rect(P, 0, 0),
    rect(P, 100, 0),
    node('CONNECTOR', P, {
      connectorStart: { nodeId: '0:3', magnet: 'AUTO', position: { x: 0, y: 0 } },
      connectorEnd: { nodeId: '0:4', magnet: 'AUTO', position: { x: 0, y: 0 } }
    }),
    node('SLICE', P, { x: 0, y: 0, width: 50, height: 50 }),
    rect('0:6', 1, 1),
    select('0:3'), { op: 'deleteSelected' },
    tree(P),
    UNDO,
    tree(P),
    select('0:7'), { op: 'deleteSelected' },
    tree('0:6'),
    select('0:5', '0:4'), { op: 'deleteSelected' },
    tree(P),
    UNDO,
    tree(P),
    ...END
  ],
  // delete inside an instance hides the layer as an override; a slot's content deletes
  [
    ...START,
    node('COMPONENT', P, { x: 0, y: 0, width: 100, height: 100 }),
    rect('0:3', 10, 10),
    node('FRAME', '0:3', { x: 0, y: 0, width: 40, height: 40 }),
    { op: 'createSlotProperty', id: '0:5', propertyId: 'slot1' },
    { op: 'createInstance', componentId: '0:3', parent: P, overrides: { x: 200 } },
    tree('0:6'),
    select('0:7'), { op: 'deleteSelected' },
    nodeOf('0:7'),
    nodeOf('0:6'),
    select('0:7'), { op: 'deleteSelected' },
    UNDO,
    nodeOf('0:7'),
    nodeOf('0:6'),
    REDO,
    nodeOf('0:7'),
    rect('0:8', 1, 1),
    select('0:9'), { op: 'deleteSelected' },
    tree('0:8'),
    UNDO,
    tree('0:8'),
    ...END
  ],
  // delete inside an auto layout frame lays its parent out again
  [
    ...START,
    frame(0, 0, 100, 40, { layoutMode: 'HORIZONTAL', itemSpacing: 10, primaryAxisSizing: 'HUG' }),
    rect('0:3', 0, 0),
    rect('0:3', 0, 0),
    rect('0:3', 0, 0),
    select('0:5'), { op: 'deleteSelected' },
    nodeOf('0:3'),
    nodeOf('0:6'),
    UNDO,
    nodeOf('0:3'),
    nodeOf('0:6'),
    // no editorView: the driver counts a layout's graph events as renders (lane E2's note)
    ...END.filter((op) => op.op !== 'editorView')
  ],
  // duplicate: one top-level frame goes right of its neighbours; a rectangle stays in place
  [
    ...START,
    frame(0, 0, 100, 100),
    frame(140, 0, 100, 100),
    frame(280, 50, 30, 30),
    rect(P, 0, 300),
    select('0:3'),
    { op: 'duplicateSelected' },
    nodeOf('0:7'),
    tree(P),
    select('0:6'),
    { op: 'duplicateSelected' },
    tree(P),
    UNDO,
    UNDO,
    tree(P),
    REDO,
    tree(P),
    REDO,
    ...END
  ],
  // duplicate several: copies stack above the topmost original, nested picks are dropped
  [
    ...START,
    frame(0, 0, 100, 100),
    rect('0:3', 1, 1),
    rect('0:3', 2, 2),
    rect(P, 300, 0),
    rect(P, 400, 0),
    select('0:6', '0:3', '0:4', '0:7'),
    { op: 'duplicateSelected' },
    tree(P),
    select('0:4', '0:5'),
    { op: 'duplicateSelected' },
    tree('0:3'),
    UNDO,
    tree('0:3'),
    REDO,
    tree('0:3'),
    { op: 'duplicateSelected' },
    ...END
  ],
  // duplicate in a section and a frame; a main component duplicates as an instance
  [
    ...START,
    node('SECTION', P, { x: 0, y: 0, width: 500, height: 300 }),
    node('FRAME', '0:3', { x: 10, y: 10, width: 100, height: 100 }),
    node('FRAME', '0:4', { x: 5, y: 5, width: 20, height: 20 }),
    node('COMPONENT', P, { x: 600, y: 0, width: 50, height: 50, name: 'Button' }),
    node('COMPONENT_SET', P, { x: 800, y: 0, width: 100, height: 100 }),
    node('COMPONENT', '0:7', { x: 0, y: 0, width: 50, height: 50, name: 'Size=Small' }),
    select('0:4'),
    { op: 'duplicateSelected' },
    select('0:5'),
    { op: 'duplicateSelected' },
    select('0:6'),
    { op: 'duplicateSelected' },
    select('0:8'),
    { op: 'duplicateSelected' },
    tree(P),
    tree('0:3'),
    tree('0:4'),
    tree('0:7'),
    UNDO,
    UNDO,
    ...END
  ],
  // duplicate inside an instance is refused; inside a slice too; duplicateNode places a copy
  [
    ...START,
    node('COMPONENT', P, { x: 0, y: 0, width: 100, height: 100 }),
    rect('0:3', 10, 10),
    { op: 'createInstance', componentId: '0:3', parent: P, overrides: { x: 200 } },
    tree('0:5'),
    select('0:6'),
    { op: 'duplicateSelected' },
    node('SLICE', P, { x: 0, y: 300, width: 50, height: 50 }),
    rect('0:7', 1, 1),
    select('0:8'),
    { op: 'duplicateSelected' },
    { op: 'duplicateNode', id: '0:4', parentId: P, x: 40, y: 50 },
    { op: 'duplicateNode', id: '0:3', parentId: P, x: 400, y: 50 },
    { op: 'duplicateNode', id: '0:4', parentId: '0:5', x: 0, y: 0 },
    { op: 'duplicateNode', id: '0:4', parentId: 'nope', x: 0, y: 0 },
    { op: 'duplicateNode', id: '0:4', parentId: '0:7', x: 0, y: 0 },
    tree(P),
    ...END
  ],
  // pages: add, rename, move, switch, delete, with undo and redo
  [
    ...START,
    rect(P, 0, 0),
    select('0:3'),
    { op: 'pan', dx: 10, dy: 20 },
    { op: 'addPage' },
    { op: 'addPage', name: 'Second' },
    { op: 'editorGetPages' },
    { op: 'e3State' },
    { op: 'renamePage', pageId: '0:4', name: 'Renamed' },
    { op: 'renamePage', pageId: '0:4', name: 'Renamed' },
    { op: 'renamePage', pageId: 'nope', name: 'x' },
    { op: 'movePage', pageId: '0:5', index: 0 },
    { op: 'editorGetPages' },
    { op: 'movePage', pageId: '0:5', index: 0 },
    { op: 'movePage', pageId: 'nope', index: 0 },
    { op: 'movePage', pageId: P, index: 99 },
    { op: 'movePage', pageId: P, index: -5 },
    { op: 'movePage', pageId: P, index: num(-0) },
    { op: 'movePage', pageId: P, index: num(Infinity) },
    { op: 'editorGetPages' },
    { op: 'switchPage', pageId: P },
    { op: 'switchPage', pageId: P },
    { op: 'switchPage', pageId: '0:3' },
    { op: 'switchPage', pageId: '0:1' },
    { op: 'switchPage', pageId: 'nope' },
    { op: 'switchToNextPage' },
    { op: 'switchToNextPage' },
    { op: 'switchToNextPage' },
    { op: 'switchToPreviousPage' },
    { op: 'switchToPreviousPage' },
    { op: 'switchToPreviousPage' },
    { op: 'switchToPreviousPage' },
    UNDO,
    UNDO,
    UNDO,
    UNDO,
    { op: 'editorGetPages' },
    REDO,
    REDO,
    REDO,
    { op: 'editorGetPages' },
    ...END
  ],
  // moving a page to a place no page has
  [...START, { op: 'addPage' }, { op: 'movePage', pageId: P, index: num(NaN) }, { op: 'movePage', pageId: P, index: 0.5 }, ...END],
  // delete pages: the only page stays, a page not shown, the page shown, undo and redo
  [
    ...START,
    { op: 'deletePage', pageId: P },
    { op: 'deletePage', pageId: '0:1' },
    rect(P, 0, 0),
    { op: 'addPage', name: 'B' },
    rect('0:4', 5, 5),
    { op: 'addPage', name: 'C' },
    { op: 'switchPage', pageId: P },
    select('0:3'),
    { op: 'pan', dx: 7, dy: 8 },
    { op: 'deletePage', pageId: '0:6' },
    { op: 'editorState' },
    { op: 'deletePage', pageId: 'nope' },
    { op: 'deletePage', pageId: '0:3' },
    { op: 'deletePage', pageId: P },
    { op: 'editorGetPages' },
    { op: 'editorState' },
    UNDO,
    tree(P),
    { op: 'editorState' },
    UNDO,
    { op: 'editorGetPages' },
    REDO,
    REDO,
    { op: 'editorGetPages' },
    { op: 'switchPage', pageId: '0:4' },
    { op: 'deletePage', pageId: '0:4' },
    { op: 'editorState' },
    ...END
  ],
  // page viewports and colours
  [
    ...START,
    { op: 'e3State' },
    { op: 'setPageColor', r: 0.1, g: 0.2, b: 0.3, a: 0.5 },
    { op: 'e3State' },
    nodeOf(P),
    { op: 'pan', dx: 5, dy: 6 },
    { op: 'zoomToLevel', level: 2 },
    { op: 'addPage' },
    { op: 'e3State' },
    { op: 'editorView' },
    { op: 'pan', dx: -1, dy: -1 },
    { op: 'switchPage', pageId: P },
    { op: 'e3State' },
    { op: 'editorView' },
    { op: 'switchPage', pageId: '0:3' },
    { op: 'editorView' },
    { op: 'clearPageViewports' },
    { op: 'switchPage', pageId: P },
    { op: 'editorView' },
    { op: 'updateNode', id: P, changes: { name: 'Home' } },
    { op: 'setPageColor', r: 1, g: 1, b: 1, a: 1 },
    UNDO,
    ...END
  ],
  // the viewport actions
  [
    ...START,
    { op: 'zoomToFit' },
    { op: 'zoomToSelection' },
    rect(P, 100, 100),
    frame(500, 400, 200, 100),
    { op: 'zoomToFit' },
    { op: 'editorView' },
    { op: 'screenToCanvas', x: 400, y: 300 },
    { op: 'viewportCanvasCenter' },
    { op: 'pan', dx: 0, dy: 0 },
    { op: 'pan', dx: 3.5, dy: -2 },
    { op: 'setZoomAroundPoint', level: 4, centerX: 100, centerY: 50 },
    { op: 'setZoomAroundPoint', level: 1000, centerX: 0, centerY: 0 },
    { op: 'setZoomAroundPoint', level: 0, centerX: 0, centerY: 0 },
    { op: 'applyZoom', delta: 30, centerX: 10, centerY: 10 },
    { op: 'applyZoom', delta: -500, centerX: 10, centerY: 10 },
    { op: 'applyZoom', delta: 0, centerX: 10, centerY: 10 },
    { op: 'zoomToBounds', minX: 0, minY: 0, maxX: 10000, maxY: 50 },
    { op: 'zoomToBounds', minX: 0, minY: 0, maxX: 10, maxY: 10 },
    { op: 'zoomToArea', minX: 0, minY: 0, maxX: 0, maxY: 10 },
    { op: 'zoomToArea', minX: 0, minY: 0, maxX: num(NaN), maxY: 10 },
    { op: 'zoomToArea', minX: 10, minY: 20, maxX: 50, maxY: 30 },
    { op: 'zoomToArea', minX: 0, minY: 0, maxX: 0.001, maxY: 0.001 },
    { op: 'centerOn', x: 50, y: 50 },
    { op: 'centerOn', x: 50, y: 50, zoom: 3 },
    { op: 'centerOn', x: 1e308, y: 0, zoom: 256 },
    { op: 'zoomTo100' },
    { op: 'zoomToLevel', level: num(NaN) },
    { op: 'zoomToLevel', level: 0.5 },
    select('0:4'),
    { op: 'zoomToSelection' },
    { op: 'revealNodes', ids: [] },
    { op: 'revealNodes', ids: ['0:3'] },
    { op: 'pan', dx: 2000, dy: 0 },
    { op: 'revealNodes', ids: ['0:3'] },
    { op: 'revealNodes', ids: ['0:3', '0:4'], margin: 0 },
    { op: 'revealNodes', ids: ['0:4'], margin: 300 },
    { op: 'screenToCanvas', x: num(-0), y: 0 },
    ...END
  ],
  // frame navigation: visible top-level frames, sections' frames, left to right then top down
  [
    ...START,
    { op: 'zoomToNextFrame' },
    frame(300, 0, 50, 50),
    frame(0, 100, 50, 50),
    frame(0, 0, 50, 50),
    frame(100, 0, 50, 50, { visible: false }),
    node('SECTION', P, { x: 600, y: 0, width: 300, height: 300 }),
    node('FRAME', '0:7', { x: 10, y: 10, width: 40, height: 40 }),
    rect(P, 900, 0),
    rect('0:4', 1, 1),
    { op: 'zoomToNextFrame' },
    { op: 'editorState' },
    { op: 'zoomToNextFrame' },
    { op: 'zoomToNextFrame' },
    { op: 'zoomToNextFrame' },
    { op: 'zoomToNextFrame' },
    { op: 'editorState' },
    { op: 'clearSelection' },
    { op: 'zoomToPreviousFrame' },
    { op: 'editorState' },
    select('0:10'),
    { op: 'zoomToPreviousFrame' },
    { op: 'editorState' },
    select('0:9'),
    { op: 'zoomToNextFrame' },
    ...END
  ],
  // compression
  [
    ...START,
    { op: 'figCompression' },
    { op: 'setFigCompression', value: 'fast' },
    { op: 'setFigCompression', value: 'smaller' },
    { op: 'figCompression' },
    nodeOf('0:0'),
    { op: 'setFigCompression', value: 'smallest' },
    { op: 'setFigCompression', value: 'fast' },
    nodeOf('0:0'),
    UNDO,
    { op: 'figCompression' },
    UNDO,
    UNDO,
    { op: 'figCompression' },
    REDO,
    ...END
  ],
  // the page on screen deleted as a layer: the editor keeps its colour; undo brings it back
  [
    ...START,
    { op: 'setPageColor', r: 0.2, g: 0.3, b: 0.4, a: 1 },
    select(P),
    { op: 'deleteSelected' },
    { op: 'e3State' },
    tree('0:0'),
    UNDO,
    { op: 'e3State' },
    UNDO,
    { op: 'e3State' },
    REDO,
    REDO,
    { op: 'e3State' },
    ...END
  ],
  // page snapshots: restore the page on screen and another one
  [
    ...START,
    rect(P, 0, 0),
    frame(50, 0, 100, 100),
    rect('0:4', 5, 5),
    select('0:3'),
    { op: 'snapshotPage', as: 'a' },
    select('0:4'), { op: 'deleteSelected' },
    rect(P, 300, 300),
    { op: 'updateNode', id: '0:3', changes: { x: 99 } },
    { op: 'restorePageFromSnapshot', name: 'a' },
    tree(P),
    tree('0:4'),
    nodeOf('0:3'),
    { op: 'addPage' },
    rect('0:7', 1, 1),
    { op: 'snapshotPage', as: 'b', pageId: '0:7' },
    { op: 'snapshotPage', as: 'gone', pageId: 'nope' },
    { op: 'switchPage', pageId: P },
    select('0:3'),
    select('0:8'), { op: 'deleteSelected' },
    { op: 'restorePageFromSnapshot', name: 'b' },
    { op: 'restorePageFromSnapshot', name: 'gone' },
    tree('0:7'),
    { op: 'restorePageFromSnapshot', name: 'a' },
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

const BLACK = { r: 0, g: 0, b: 0, a: 1 }
const COPY = (as = 'c'): Op => ({ op: 'captureClipboardSnapshot', as })
const PASTE = (extra: Op = {}): Op => ({ op: 'pasteSnapshot', name: 'c', ...extra })

/** Copy and paste of Pairdraw snapshots (`captureClipboardSnapshot`, `pasteSnapshot`). */
const CLIPBOARD: Op[][] = [
  // no editor, argument errors, a missing snapshot, read-only
  [
    COPY(),
    PASTE(),
    { op: 'captureClipboardSnapshot' },
    { op: 'pasteSnapshot' },
    { op: 'pasteSnapshot', name: 'c', x: 'a' },
    { op: 'pasteSnapshot', name: 'c', x: 1, y: null },
    ...START,
    { op: 'captureClipboardSnapshot', as: 1 },
    { op: 'pasteSnapshot', name: 1 },
    PASTE(),
    rect(P, 0, 0),
    select('0:3'),
    { op: 'setReadOnly', readOnly: true },
    COPY(),
    PASTE(),
    { op: 'pasteSnapshot', name: 'z' },
    { op: 'setReadOnly', readOnly: false },
    PASTE(),
    tree(P),
    ...END
  ],
  // paste onto the page: in place, undo and redo; nothing copied pastes nothing; at the cursor
  [
    ...START,
    rect(P, 10, 20),
    node('ELLIPSE', P, { x: 100, y: 40, width: 30, height: 30, rotation: 30 }),
    select('0:3', '0:4'),
    COPY(),
    PASTE(),
    tree(P),
    nodeOf('0:5'),
    nodeOf('0:6'),
    UNDO,
    tree(P),
    REDO,
    tree(P),
    select(),
    COPY('none'),
    { op: 'pasteSnapshot', name: 'none' },
    PASTE({ x: 400, y: 300 }),
    nodeOf('0:7'),
    nodeOf('0:8'),
    PASTE({ x: 5 }),
    tree(P),
    ...END
  ],
  // a frame's layer comes back into its frame; out of view it goes onto the page, centred
  [
    ...START,
    frame(0, 0, 200, 200),
    rect('0:3', 20, 30),
    select('0:4'),
    COPY(),
    select(),
    PASTE(),
    tree('0:3'),
    nodeOf('0:5'),
    { op: 'pan', dx: -2000, dy: -2000 },
    select(),
    PASTE(),
    tree(P),
    nodeOf('0:6'),
    UNDO,
    tree(P),
    ...END
  ],
  // into another frame: kept at its offset in the frame's box, or moved inside when outside
  [
    ...START,
    frame(0, 0, 200, 200),
    rect('0:3', 150, 170),
    frame(300, 0, 100, 100, { rotation: 20 }),
    frame(600, 0, 50, 50),
    select('0:4'),
    COPY(),
    select('0:5'),
    PASTE(),
    tree('0:5'),
    nodeOf('0:7'),
    select('0:6'),
    PASTE(),
    nodeOf('0:8'),
    frame(0, 400, 30, 30),
    rect(P, 900, 900, { width: 100, height: 100 }),
    select('0:10'),
    COPY(),
    select('0:9'),
    PASTE(),
    nodeOf('0:11'),
    rect(P, 0, 900, { width: 10, height: 10 }),
    select('0:12'),
    COPY(),
    select('0:9'),
    PASTE(),
    nodeOf('0:13'),
    select('0:4', '0:10'),
    COPY(),
    select('0:6'),
    PASTE(),
    tree('0:6'),
    rect('0:3', 150, 170, { width: 100, height: 100 }),
    select('0:16'),
    COPY(),
    select('0:9'),
    PASTE(),
    nodeOf('0:17'),
    ...END
  ],
  // an instance brings its main component when the main is gone; a variant brings its set
  [
    ...START,
    node('COMPONENT', P, { x: 0, y: 0, width: 50, height: 50 }),
    rect('0:3', 5, 5),
    { op: 'createInstance', componentId: '0:3', parent: P, overrides: { x: 100 } },
    select('0:5'),
    COPY(),
    PASTE(),
    tree(P),
    nodeOf('0:8'),
    select('0:3'),
    { op: 'deleteSelected' },
    tree(P),
    select('0:5'),
    PASTE(),
    tree(P),
    { op: 'editorState' },
    UNDO,
    tree(P),
    REDO,
    tree(P),
    node('COMPONENT_SET', P, { x: 0, y: 300, width: 200, height: 100 }),
    node('COMPONENT', '0:17', { x: 0, y: 0, width: 50, height: 50 }),
    node('COMPONENT', '0:17', { x: 60, y: 0, width: 50, height: 50 }),
    select('0:18', '0:19'),
    COPY(),
    select(),
    PASTE(),
    tree(P),
    ...END
  ],
  // an instance pasted into its own main lands over the main; a paste into an instance goes
  // into its slot or beside the instance
  [
    ...START,
    node('COMPONENT', P, { x: 0, y: 0, width: 100, height: 100 }),
    rect('0:3', 10, 10),
    node('FRAME', '0:3', { x: 0, y: 50, width: 40, height: 40 }),
    { op: 'createSlotProperty', id: '0:5', propertyId: 'slot1' },
    { op: 'createInstance', componentId: '0:3', parent: P, overrides: { x: 200 } },
    select('0:6'),
    COPY(),
    select('0:3'),
    PASTE(),
    tree('0:3'),
    tree(P),
    rect(P, 500, 0),
    select('0:12'),
    COPY('r'),
    tree('0:6'),
    select('0:7'),
    { op: 'pasteSnapshot', name: 'r' },
    tree('0:6'),
    tree(P),
    select('0:8'),
    { op: 'pasteSnapshot', name: 'r' },
    tree('0:8'),
    ...END
  ],
  // paste to replace the selection, and replace inside an instance
  [
    ...START,
    frame(0, 0, 200, 200),
    rect('0:3', 20, 20),
    rect('0:3', 100, 100),
    node('ELLIPSE', P, { x: 400, y: 0, width: 30, height: 30 }),
    select('0:6'),
    COPY(),
    select('0:4'),
    PASTE({ replaceSelection: true }),
    tree('0:3'),
    nodeOf('0:7'),
    UNDO,
    tree('0:3'),
    REDO,
    tree('0:3'),
    { op: 'editorState' },
    select('0:5', '0:3'),
    PASTE({ replaceSelection: true }),
    tree(P),
    node('COMPONENT', P, { x: 0, y: 400, width: 100, height: 100 }),
    rect('0:11', 10, 10),
    { op: 'createInstance', componentId: '0:11', parent: P, overrides: { x: 300, y: 400 } },
    tree('0:13'),
    select('0:14'),
    PASTE({ replaceInInstance: true }),
    tree('0:13'),
    tree(P),
    { op: 'editorState' },
    UNDO,
    tree('0:13'),
    { op: 'pasteSnapshot', name: 'c', replaceSelection: 'yes' },
    { op: 'pasteSnapshot', name: 'c', replaceInInstance: 1 },
    ...END
  ],
  // a locked layer is not replaced: the paste goes in as usual
  [
    ...START,
    rect(P, 0, 0, { locked: true }),
    rect(P, 50, 0),
    select('0:4'),
    COPY(),
    select('0:3'),
    PASTE({ replaceSelection: true }),
    tree(P),
    select('0:3', '0:4'),
    PASTE({ replaceSelection: true, replaceInInstance: true }),
    tree(P),
    ...END
  ],
  // bindings other than paints, styles, text, image fills: a same-document paste copies the
  // layers as they are; pattern fills whose source layer is missing are reported
  [
    ...START,
    { op: 'createCollection', name: 'C' },
    { op: 'createVariable', name: 'w', type: 'FLOAT', collectionId: '0:3', value: 30 },
    rect(P, 0, 0, { boundVariables: { width: '0:5' }, fillStyleId: 'S:fill' }),
    node('TEXT', P, { x: 100, y: 0, text: 'Hello' }),
    rect(P, 300, 0, { fills: [{ type: 'PATTERN', sourceNodeId: '0:6', color: BLACK, opacity: 1, visible: true }] }),
    rect(P, 400, 0, {
      fills: [
        { type: 'PATTERN', sourceNodeId: 'gone', color: BLACK, opacity: 1, visible: true },
        { type: 'PATTERN', sourceNodeId: 'gone2', color: BLACK, opacity: 1, visible: true }
      ]
    }),
    rect(P, 200, 0, { fills: [{ type: 'IMAGE', imageHash: 'abc', imageScaleMode: 'FILL', color: BLACK, opacity: 1, visible: true }] }),
    select('0:6', '0:7', '0:8', '0:9', '0:10'),
    COPY(),
    PASTE(),
    tree(P),
    nodeOf('0:11'),
    nodeOf('0:12'),
    { op: 'e3Events' },
    select('0:9'),
    COPY('p'),
    { op: 'pasteSnapshot', name: 'p' },
    { op: 'e3Events' },
    UNDO,
    UNDO,
    tree(P),
    ...END
  ],
  // bound paints (lane SG): a copy carries the colours its bindings last applied
  // (captureAppliedBoundPaints, snapshot.ts:113), and the paste counts them as applied, refreshing
  // only bindings whose variable gives another colour now (keepPastedBoundPaints, clipboard.ts:454).
  // A hand-edited bound paint keeps its edit; a layer built with its binding (nothing applied) counts
  // its own paint as applied; a bound child inside a copied frame; a strokes binding.
  [
    ...START,
    { op: 'createCollection', name: 'C' },
    { op: 'createVariable', name: 'c', type: 'COLOR', collectionId: '0:3', value: { r: 1, g: 0, b: 0, a: 1 } },
    rect(P, 0, 0, { fills: [{ type: 'SOLID', color: { r: 0.5, g: 0.5, b: 0.5, a: 1 }, opacity: 1, visible: true }] }),
    rect(P, 100, 0, { boundVariables: { 'fills/0/color': '0:5' }, fills: [{ type: 'SOLID', color: { r: 0, g: 0, b: 1, a: 1 }, opacity: 0.5, visible: true }] }),
    frame(200, 0, 100, 100),
    rect('0:8', 10, 10, { strokes: [{ type: 'SOLID', color: BLACK, opacity: 1, visible: true, weight: 2, align: 'CENTER' }] }),
    { op: 'bindVariable', nodeId: '0:6', field: 'fills/0/color', variableId: '0:5' },
    { op: 'bindVariable', nodeId: '0:9', field: 'strokes/0/color', variableId: '0:5' },
    nodeOf('0:6'),
    { op: 'updateNode', id: '0:6', changes: { fills: [{ type: 'SOLID', color: { r: 0, g: 1, b: 0, a: 1 }, opacity: 1, visible: true }] } },
    { op: 'paintColorApplied', id: '0:6', field: 'fills/0/color' },
    { op: 'paintColorApplied', id: '0:7', field: 'fills/0/color' },
    select('0:6', '0:7', '0:8'),
    COPY(),
    PASTE(),
    tree(P),
    nodeOf('0:10'),
    nodeOf('0:11'),
    nodeOf('0:13'),
    { op: 'paintColorApplied', id: '0:10', field: 'fills/0/color' },
    { op: 'paintColorApplied', id: '0:11', field: 'fills/0/color' },
    { op: 'paintColorApplied', id: '0:13', field: 'strokes/0/color' },
    { op: 'updateVariable', id: '0:5', mutator: 'setValue', modeId: '0:4', value: { r: 0, g: 0, b: 0.5, a: 0.25 } },
    PASTE(),
    nodeOf('0:14'),
    nodeOf('0:15'),
    nodeOf('0:17'),
    { op: 'refreshBoundPaints', id: '0:6' },
    nodeOf('0:6'),
    UNDO,
    tree(P),
    REDO,
    tree(P),
    { op: 'e3Events' },
    ...END
  ],
  [
    ...START,
    { op: 'createCollection', name: 'C' },
    { op: 'createMode', collectionId: '0:3', name: 'Dark' },
    { op: 'createVariable', name: 'c', type: 'COLOR', collectionId: '0:3', value: { r: 1, g: 1, b: 0, a: 1 } },
    { op: 'updateVariable', id: '0:6', mutator: 'setValue', modeId: '0:5', value: { r: 0, g: 0.5, b: 1, a: 1 } },
    rect(P, 0, 0, { fills: [{ type: 'SOLID', color: BLACK, opacity: 1, visible: true }] }),
    { op: 'bindVariable', nodeId: '0:7', field: 'fills/0/color', variableId: '0:6' },
    { op: 'bindVariable', nodeId: '0:7', field: 'fills/3/color', variableId: '0:6' },
    select('0:7'),
    COPY(),
    { op: 'setActiveMode', collectionId: '0:3', modeId: '0:5' },
    PASTE(),
    nodeOf('0:8'),
    { op: 'paintColorApplied', id: '0:8', field: 'fills/0/color' },
    { op: 'setActiveMode', collectionId: '0:3', modeId: '0:4' },
    PASTE({ x: 300, y: 300 }),
    nodeOf('0:9'),
    ...END
  ],
  // a slice is no paste target: the paste goes to its parent
  [
    ...START,
    frame(0, 0, 300, 300),
    node('SLICE', '0:3', { x: 10, y: 10, width: 50, height: 50 }),
    rect(P, 400, 0),
    select('0:5'),
    COPY(),
    select('0:4'),
    PASTE(),
    tree('0:3'),
    tree('0:4'),
    ...END
  ]
]

function generated(seed: number): Op[][] {
  const random = mulberry32(seed)
  const pick = <T>(list: readonly T[]): T => list[Math.floor(random() * list.length)]
  const int = (n: number) => Math.floor(random() * n)
  const scripts: Op[][] = []
  for (let n = 0; n < GENERATED; n++) {
    const ops: Op[] = [...START]
    // ids: 0:3 .. ; the second page comes from an addPage later
    const ids: string[] = []
    let next = 3
    const make = (op: Op) => {
      ops.push(op)
      ids.push(`0:${next++}`)
    }
    const layers = 3 + int(6)
    for (let i = 0; i < layers; i++) {
      const parent = ids.length > 0 && random() < 0.4 ? pick(ids) : P
      const type = pick(['FRAME', 'RECTANGLE', 'GROUP', 'SECTION', 'COMPONENT', 'ELLIPSE', 'FRAME', 'TEXT'])
      make(
        node(type, parent, {
          x: int(400),
          y: int(300),
          width: 10 + int(120),
          height: 10 + int(120),
          ...(random() < 0.15 ? { locked: true } : {}),
          ...(random() < 0.1 ? { visible: false } : {}),
          ...(random() < 0.1 ? { rotation: pick([15, 90, -30]) } : {}),
          ...(type === 'TEXT' ? { text: pick(['Hi', 'Hello world']) } : {})
        })
      )
    }
    const pages = [P]
    const extraPages = 1 + int(2)
    for (let i = 0; i < extraPages; i++) {
      ops.push({ op: 'addPage', ...(random() < 0.5 ? { name: `P${i}` } : {}) })
      pages.push(`0:${next++}`)
      if (random() < 0.5) ops.push(rect(pages[pages.length - 1], int(100), int(100)))
      if (ops[ops.length - 1].op === 'createNode') ids.push(`0:${next++}`)
    }
    ops.push({ op: 'switchPage', pageId: P })
    const all = () => [...ids, 'nope']
    let snapshot = false
    let copied = false
    for (let i = 0; i < GENERATED_LENGTH; i++) {
      const r = random()
      if (r < 0.14) ops.push(select(...Array.from({ length: 1 + int(3) }, () => pick(ids))))
      else if (r < 0.22) ops.push({ op: 'deleteSelected' })
      else if (r < 0.28) ops.push(select(...Array.from({ length: 1 + int(3) }, () => pick(all()))), { op: 'deleteSelected' })
      else if (r < 0.38) {
        ops.push({ op: 'duplicateSelected' })
      } else if (r < 0.44) ops.push(UNDO)
      else if (r < 0.48) ops.push(REDO)
      else if (r < 0.52) ops.push({ op: 'addPage' })
      else if (r < 0.56) ops.push({ op: 'switchPage', pageId: pick(pages) })
      else if (r < 0.58) ops.push({ op: pick(['switchToNextPage', 'switchToPreviousPage']) })
      else if (r < 0.6) ops.push({ op: 'deletePage', pageId: pick(pages) })
      else if (r < 0.62) ops.push({ op: 'movePage', pageId: pick(pages), index: int(4) })
      else if (r < 0.64) ops.push({ op: 'renamePage', pageId: pick(pages), name: pick(['A', 'B', 'Page 1']) })
      else if (r < 0.68) ops.push({ op: 'pan', dx: int(200) - 100, dy: int(200) - 100 })
      else if (r < 0.71) ops.push({ op: 'zoomToLevel', level: pick([0.5, 1, 2, 8]) })
      else if (r < 0.74) ops.push({ op: pick(['zoomToFit', 'zoomToSelection', 'zoomTo100', 'zoomToNextFrame', 'zoomToPreviousFrame']) })
      else if (r < 0.76) ops.push({ op: 'revealNodes', ids: [pick(ids)] })
      else if (r < 0.78) ops.push({ op: 'setPageColor', r: random(), g: 0.5, b: 0, a: 1 })
      else if (r < 0.8) ops.push({ op: 'setFigCompression', value: pick(['fast', 'smaller', 'smallest']) })
      else if (r < 0.83) ops.push({ op: pick(['groupSelected', 'frameSelection', 'ungroupSelected']) })
      else if (r < 0.86) ops.push({ op: 'toggleNodeLock', id: pick(ids) })
      else if (r < 0.88) ops.push({ op: 'moveToPage', pageId: pick(pages) })
      else if (r < 0.9 || (r < 0.92 && !snapshot)) {
        ops.push({ op: 'snapshotPage', as: 's' })
        snapshot = true
      }
      else if (r < 0.92) ops.push({ op: 'restorePageFromSnapshot', name: 's' })
      else if (r < 0.935) {
        if (!copied || random() < 0.4) {
          ops.push(COPY())
          copied = true
        } else ops.push(PASTE(random() < 0.3 ? { x: int(400), y: int(300) } : {}))
      } else if (r < 0.96) ops.push(rect(pick([P, ...ids]), int(300), int(300)))
      else ops.push({ op: 'applyZoom', delta: int(100) - 50, centerX: int(800), centerY: int(600) })
    }
    // a copy and paste in the state the random operations left
    if (random() < 0.7) {
      ops.push(select(...Array.from({ length: 1 + int(3) }, () => pick(ids))), COPY())
      const target = random()
      if (target < 0.3) ops.push(select())
      else if (target < 0.8) ops.push(select(pick(ids)))
      ops.push(
        PASTE({
          ...(random() < 0.25 ? { x: int(400), y: int(300) } : {}),
          ...(random() < 0.2 ? { replaceSelection: true } : {}),
          ...(random() < 0.15 ? { replaceInInstance: true } : {})
        })
      )
      if (random() < 0.4) ops.push(pick([UNDO, PASTE()]))
    }
    ops.push(tree(P), ...pages.slice(1).map(tree), ...END)
    scripts.push(ops)
  }
  return scripts
}

// ── page backgrounds (`getPageBackgrounds`/`getPageColor`, `figma-api/page-backgrounds.ts`) ──
// The page's saved paints go through `convertFills`, as the app's do: a bound colour converts to
// the default colour, a paint whose `type` is not a string throws, and no paints falls back to
// the saved `backgroundColor`.
const pageBackground = (raw: Op, extra: Op[] = []): Op[] => [
  ...START,
  {
    op: 'updateNode',
    id: P,
    changes: {
      source: {
        format: null,
        id: null,
        orderKey: null,
        editedFields: [],
        fig: { rawNodeFields: raw }
      }
    }
  },
  ...extra,
  { op: 'e3State' },
  ...END
]
const pageBacks: Op[][] = [
  pageBackground({
    backgroundPaints: [
      { type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 0.5, visible: true },
      { type: 'SOLID', colorVar: { type: 'VARIABLE_ALIAS', id: 'VariableID:1:2' }, opacity: 1, visible: true },
      { type: 'SOLID', color: { r: 0, g: 0, b: 1, a: 1 }, opacity: 1, visible: true }
    ]
  }),
  pageBackground({
    backgroundPaints: [
      { type: 'SOLID', colorVar: { type: 'VARIABLE_ALIAS', id: 'VariableID:1:2' }, opacity: 1, visible: true }
    ]
  }),
  pageBackground({ backgroundPaints: [{ type: 7, opacity: 1, visible: true }] }),
  pageBackground({ backgroundColor: { r: 0, g: 1, b: 0, a: 1 } }),
  pageBackground({ backgroundPaints: 'x', backgroundColor: { r: 0, g: 0, b: 1, a: 1 } }),
  pageBackground({
    backgroundPaints: [
      { type: 'GRADIENT_LINEAR', color: { r: 1, g: 1, b: 1, a: 1 }, opacity: 1, visible: true },
      { type: 'SOLID', color: { r: 0.25, g: 0.5, b: 0.75, a: 0.5 }, opacity: 0.8, visible: true }
    ]
  })
]

// ── pastes of a styled DOM and of plain text (`pasteStyledDocument`, `pastePlainText`) ──
// The styled DOM is built here with the headless runtime, as a host styles a paste before the
// editor places it; the driver op takes the document as data.
const STYLED_HTML: Array<[string, Op]> = [
  ['<div style="width: 200px; height: 100px; background: #f00">box</div>', {}],
  ['<div style="width: 200px; height: 100px; background: #f00">box</div>', { x: 40, y: 60 }],
  ['<div style="width: 20px; height: 10px">box</div>', { name: 'Named layer' }],
  ['<p>Hello <b>world</b></p>', { x: 10, y: 20 }],
  ['<div style="display: flex; gap: 4px"><span>a</span><span>b</span></div>', {}],
  ['<img src="data:image/png;base64,AAAA" width="4" height="4">', {}],
  ['<div>one</div><div>two</div>', { name: 'Ignored for many roots' }],
  ['<ul><li>a</li><li>b</li></ul>', {}],
  ['<input value="x">', {}],
  ['', {}]
]
const styledPastes: Op[][] = []
for (const [html, options] of STYLED_HTML) {
  const styled = await htmlToDesignDocument(html, { runtime: createHeadlessCSSRuntime() })
  styledPastes.push([
    ...START,
    { op: 'pasteStyledHTML', styled, ...options },
    tree(P),
    { op: 'editorState' },
    ...END
  ])
}
// Placed into a selected frame, then undone and redone: the paste is one undo step.
styledPastes.push([
  ...START,
  frame(0, 0, 300, 200),
  select('0:3'),
  { op: 'pasteStyledHTML', styled: await htmlToDesignDocument('<div style="width: 20px; height: 10px">in</div>', { runtime: createHeadlessCSSRuntime() }) },
  tree('0:3'),
  { op: 'editorState' },
  UNDO,
  tree('0:3'),
  { op: 'editorState' },
  REDO,
  tree('0:3'),
  ...END
])
styledPastes.push([...START, { op: 'pasteStyledHTML', styled: 3 }])
styledPastes.push([
  ...START,
  { op: 'pasteStyledHTML', styled: { type: 'document', children: [] } },
  tree(P),
  ...END
])

const PLAIN = [
  'Hello',
  '  First line\nSecond line\n',
  'a\r\nb\rc',
  '',
  '   ',
  'x'.repeat(80),
  '…',
  '\n',
  '\nNamed after the second line'
]
const plainPastes: Op[][] = PLAIN.map((content, index) => [
  ...START,
  ...(index % 3 === 0 ? [] : index % 3 === 1 ? [select(P)] : [frame(0, 0, 100, 100), select('0:3')]),
  { op: 'pastePlainText', text: content, ...(index % 2 === 0 ? { cx: 30, cy: 40 } : {}) },
  tree(P),
  { op: 'editorState' },
  UNDO,
  ...END
])
// The held-out script lane E3b's gate failed on (seed 134493707): a styled paste placed at a
// cursor, then a readout and two unknown ops that stop the script. The text layer's size must be
// the one the paste had when the script stopped.
styledPastes.push([
  ...START,
  {
    op: 'pasteStyledHTML',
    styled: {
      type: 'document',
      children: [
        {
          type: 'element',
          tagName: 'div',
          attrs: { style: 'width: 200px; height: 100px; background: #f00' },
          children: [{ type: 'text', text: 'box' }],
          inlineStyle: { width: '200px', height: '100px', background: '#f00' },
          computedStyle: {
            width: '200px',
            height: '100px',
            background: '#f00',
            'background-color': '#f00'
          }
        }
      ]
    },
    x: 40,
    y: 60
  },
  { op: 'editorGetChildren', id: P },
  { op: 'editorState' },
  { op: '日本語' },
  { op: 'héllo wörld' },
  { op: 'editorEventLog' },
  { op: 'e3Events' },
  { op: 'e3State' },
  { op: 'editorView' }
])
plainPastes.push([...START, { op: 'pastePlainText', text: 5 }])

// ── pastes of Figma's clipboard payload (`pasteFromHTML`'s Figma half) ──
// Real payloads: the repo's `.fig` fixtures read with the TS archive parser, then encoded with
// the same `encodeFigmaClipboard` the copy path writes. The paste op runs last (its parse awaits
// the decompressor), so its result carries the readout after the paste.
const FIG_FIXTURES = ['circle-text', 'design-system', 'gold-preview', 'slots', 'variable-override-precedence']

interface FixtureChanges {
  nodeChanges: NodeChange[]
  blobs: Uint8Array[]
}

function fixtureChanges(name: string): FixtureChanges {
  const data = Uint8Array.from(readFileSync(join(import.meta.dirname, '../../fixtures', `${name}.fig`)))
  const parsed = parseFigBuffer(data.buffer)
  return { nodeChanges: parsed.nodeChanges, blobs: parsed.blobs }
}

function clipboardHTML(
  changes: NodeChange[],
  blobs: Uint8Array[],
  assetType: 'UNKNOWN' | 'STYLE_PROPERTIES' = 'UNKNOWN'
): string {
  return encodeFigmaClipboard(changes, blobs, 7, assetType)
}

/** The payload as Figma writes it, with any base64 payloads: unchecked by the encoder. */
function rawFigmaHTML(meta: string, buffer: string): string {
  return `<meta charset='utf-8'><span data-metadata="<!--(figmeta)${meta}(/figmeta)-->"></span><span data-buffer="<!--(figma)${buffer}(/figma)-->"></span>`
}

const paste = (html: string, extra: Op = {}): Op[] => [...START, { op: 'pasteFromHTML', html, ...extra }]

const figPastes: Op[][] = []
for (const name of FIG_FIXTURES) {
  const { nodeChanges, blobs } = fixtureChanges(name)
  figPastes.push(paste(clipboardHTML(nodeChanges, blobs)))
  figPastes.push(paste(clipboardHTML(nodeChanges, blobs), { then: 'undo' }))
  figPastes.push(paste(clipboardHTML(nodeChanges, blobs), { then: 'redo' }))
  figPastes.push(paste(clipboardHTML(nodeChanges, blobs), { x: 120, y: 80 }))
  figPastes.push(
    [...START, frame(0, 0, 600, 400), select('0:3'), { op: 'pasteFromHTML', html: clipboardHTML(nodeChanges, blobs) }]
  )
  figPastes.push(paste(clipboardHTML(nodeChanges, blobs, 'STYLE_PROPERTIES')))
}
// The layers alone, without their document and page records: every parent is missing, so the
// fragment gets its own Clipboard page.
{
  const { nodeChanges, blobs } = fixtureChanges('design-system')
  const layers = nodeChanges.filter((change) => change.type !== 'DOCUMENT' && change.type !== 'CANVAS')
  figPastes.push(paste(clipboardHTML(layers, blobs)))
  const empty = encodeFigmaClipboard([], [], 7)
  figPastes.push(paste(empty))
}
// The parse's branches and errors, and the normalizer's.
const b64 = (text: string) => Buffer.from(text).toString('base64')
const DOC = { type: 'DOCUMENT', guid: { sessionID: 1, localID: 0 } }
const PAGE = {
  type: 'CANVAS',
  guid: { sessionID: 1, localID: 1 },
  name: 'Page 1',
  parentIndex: { guid: { sessionID: 1, localID: 0 }, position: '!' }
}
const position = { position: '!' } as const
const frameChange = (localID: number, parent: number, extra: Op = {}): NodeChange =>
  ({
    type: 'FRAME',
    guid: { sessionID: 1, localID },
    parentIndex: { guid: { sessionID: 1, localID: parent }, ...position },
    size: { x: 100, y: 80 },
    transform: { m00: 1, m01: 0, m02: 10, m10: 0, m11: 1, m12: 20 },
    name: `Frame ${localID}`,
    ...extra
  }) as NodeChange

figPastes.push([...START, { op: 'pasteFromHTML', html: '<div>not a clipboard payload</div>' }])
figPastes.push([...START, { op: 'pasteFromHTML', html: '<span>(figmeta)abc(/figmeta)</span>' }])
figPastes.push([...START, { op: 'pasteFromHTML', html: rawFigmaHTML('!!', '!!') }])
figPastes.push([...START, { op: 'pasteFromHTML', html: rawFigmaHTML(b64('not json'), b64('x')) }])
figPastes.push([
  ...START,
  { op: 'pasteFromHTML', html: rawFigmaHTML(b64('{"fileKey":1,"pasteID":0,"dataType":"scene"}'), b64('x')) }
])
figPastes.push([
  ...START,
  {
    op: 'pasteFromHTML',
    html: rawFigmaHTML(b64('{"fileKey":"k","pasteID":0,"dataType":"scene"}'), b64('not a fig-kiwi container'))
  }
])
figPastes.push([
  ...START,
  {
    op: 'pasteFromHTML',
    html: rawFigmaHTML(b64('{"fileKey":"k","pasteID":0,"dataType":"scene"}'), b64('fig-kiwi'))
  }
])
figPastes.push([...START, { op: 'pasteFromHTML', html: rawFigmaHTML(b64('{}'), b64('fig-kiwi')) }])
figPastes.push([
  ...START,
  { op: 'pasteFromHTML', html: clipboardHTML([DOC, PAGE, frameChange(2, 1)], []) }
])
figPastes.push([
  ...START,
  {
    op: 'pasteFromHTML',
    html: clipboardHTML([DOC, PAGE, frameChange(2, 1)], [], 'STYLE_PROPERTIES')
  }
])
figPastes.push([
  ...START,
  {
    op: 'pasteFromHTML',
    html: clipboardHTML([DOC, PAGE, frameChange(2, 1), frameChange(2, 1)], [])
  }
])
figPastes.push([
  ...START,
  {
    op: 'pasteFromHTML',
    html: clipboardHTML([DOC, PAGE, { type: 'FRAME', parentIndex: { guid: { sessionID: 1, localID: 1 }, position: '!' } } as NodeChange], [])
  }
])
figPastes.push([...START, { op: 'pasteFromHTML', html: clipboardHTML([DOC, DOC, PAGE], []) }])
figPastes.push([
  ...START,
  {
    op: 'pasteFromHTML',
    html: clipboardHTML(
      [
        DOC,
        PAGE,
        frameChange(2, 1, {
          type: 'INSTANCE',
          symbolData: { symbolID: { sessionID: 9, localID: 9 } }
        })
      ],
      []
    )
  }
])
figPastes.push([
  ...START,
  {
    op: 'pasteFromHTML',
    html: clipboardHTML(
      [
        DOC,
        PAGE,
        { ...frameChange(3, 2), guid: { sessionID: 1, localID: 3 } },
        frameChange(2, 1, {
          type: 'INSTANCE',
          symbolData: { symbolID: { sessionID: 9, localID: 9 } }
        })
      ],
      []
    )
  }
])
// A slot owner is what the paste would claim; the editor here has none, so this only proves the
// layers land where the target points.
figPastes.push([
  ...START,
  frame(0, 0, 300, 200),
  frame(10, 10, 100, 100),
  select('0:4'),
  { op: 'pasteFromHTML', html: clipboardHTML([DOC, PAGE, frameChange(2, 1)], []) }
])
// ── pastes of Pairdraw's own clipboard payload (`pasteFromHTML`'s Pairdraw half) ──
// Real payloads: a graph built here with the app's own writer (`buildPairdrawClipboardHTML`),
// copied from a frame, a text layer and a vector. Hand payloads reach the parse and restore
// branches (legacy strokes and overrides, malformed fields, geometry blobs, text pictures,
// images) and every refusal.
setIdSession(2)
const deck = new SceneGraph()
const deckPage = deck.getPages()[0].id
const deckFrame = deck.createNode('FRAME', deckPage, {
  x: 10,
  y: 20,
  width: 300,
  height: 200,
  name: 'Deck',
  fills: [{ type: 'SOLID', color: { r: 1, g: 1, b: 1, a: 1 }, opacity: 1, visible: true }],
  strokes: [{ type: 'SOLID', align: 'CENTER', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, weight: 1 }]
})
const deckText = deck.createNode('TEXT', deckFrame.id, {
  x: 12,
  y: 16,
  width: 120,
  height: 40,
  name: 'Title',
  text: 'Hello'
})
const deckVector = deck.createNode('VECTOR', deckFrame.id, {
  x: 30,
  y: 80,
  width: 40,
  height: 40,
  name: 'Arrow',
  fillGeometry: [
    {
      windingRule: 'NONZERO',
      commandsBlob: Uint8Array.from([1, 0, 0, 0, 0, 2, 0, 192, 23, 68])
    }
  ]
})
deck.images.set('pairdraw-image', Uint8Array.from([137, 80, 78, 71]))
const deckImage = deck.createNode('RECTANGLE', deckPage, {
  x: 400,
  y: 20,
  width: 60,
  height: 40,
  name: 'Photo',
  fills: [
    { type: 'IMAGE', color: { r: 0, g: 0, b: 0, a: 0 }, opacity: 1, visible: true, imageHash: 'pairdraw-image' }
  ]
})
const deckPicture = (): Uint8Array | null => Uint8Array.from([9, 8, 7])
const pairdrawPaste = (html: string, extra: Op = {}): Op[] => [
  ...START,
  { op: 'pasteFromHTML', html, ...extra }
]
const PAIR = [
  buildPairdrawClipboardHTML([deckFrame], deck, deckPicture),
  buildPairdrawClipboardHTML([deckText], deck),
  buildPairdrawClipboardHTML([deckImage], deck),
  buildPairdrawClipboardHTML([deckFrame, deckImage], deck)
]
const pairdrawPastes: Op[][] = []
for (const html of PAIR) {
  pairdrawPastes.push(pairdrawPaste(html))
  pairdrawPastes.push(pairdrawPaste(html, { then: 'undo' }))
  pairdrawPastes.push(pairdrawPaste(html, { then: 'redo' }))
}
pairdrawPastes.push(pairdrawPaste(PAIR[0], { x: 120, y: 80 }))
pairdrawPastes.push([
  ...START,
  frame(0, 0, 600, 400),
  select('0:3'),
  { op: 'pasteFromHTML', html: PAIR[0] }
])
pairdrawPastes.push([
  ...START,
  frame(0, 0, 300, 200),
  frame(10, 10, 100, 100),
  select('0:4'),
  { op: 'pasteFromHTML', html: PAIR[0], replaceSelection: true }
])
pairdrawPastes.push([
  ...START,
  frame(0, 0, 300, 200),
  select('0:3'),
  { op: 'pasteFromHTML', html: PAIR[3], replaceSelection: true, then: 'undo' }
])
// The hand payloads: deflated like the writer, or raw, or neither.
const deflated = (data: unknown): string =>
  `<!--(pairdraw)${fromUint8Array(deflateSync(new TextEncoder().encode(JSON.stringify(data))))}(/pairdraw)-->`
const rawPairdraw = (text: string): string =>
  `<!--(pairdraw)${fromUint8Array(new TextEncoder().encode(text))}(/pairdraw)-->`
const handNode = (extra: Op = {}): Op => ({
  id: '9:1',
  type: 'FRAME',
  x: 5,
  y: 6,
  width: 50,
  height: 40,
  name: 'Hand',
  childIds: [],
  parentId: null,
  ...extra
})
const handPayload = (nodes: Op[], images: Op = {}): Op => ({ format: 'pairdraw/v1', nodes, images })
pairdrawPastes.push(pairdrawPaste(deflated(handPayload([handNode()]))))
pairdrawPastes.push(pairdrawPaste(rawPairdraw(JSON.stringify(handPayload([handNode({ x: undefined, y: undefined })])))))
pairdrawPastes.push(pairdrawPaste(deflated(handPayload([handNode({ children: [handNode({ id: '9:2', type: 'TEXT', text: 'Hi' })] })]))))
pairdrawPastes.push(
  pairdrawPaste(
    deflated(
      handPayload([
        handNode({
          strokes: [{ align: 'CENTER', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true, weight: 1 }],
          fills: [{ type: 'NOPE' }],
          effects: 7,
          source: { format: 'nope' },
          name: 'Malformed fields'
        })
      ])
    )
  )
)
pairdrawPastes.push(
  pairdrawPaste(
    deflated(
      handPayload([
        handNode({
          type: 'VECTOR',
          fillGeometry: [{ windingRule: 'NONZERO', commandsBlob: { 0: 3, 1: 200, 2: 7 } }],
          strokeGeometry: []
        })
      ])
    )
  )
)
pairdrawPastes.push(
  pairdrawPaste(
    deflated(handPayload([handNode({ type: 'TEXT', text: 'Pic', textPicture: 'AQID' })]))
  )
)
pairdrawPastes.push(
  pairdrawPaste(
    deflated(
      handPayload(
        [handNode({ fills: [{ type: 'IMAGE', color: { r: 0, g: 0, b: 0, a: 0 }, opacity: 1, visible: true, imageHash: 'i1' }] })],
        { i1: 'iVBORw0KGgo=' }
      )
    )
  )
)
pairdrawPastes.push(
  pairdrawPaste(
    deflated(
      handPayload([
        handNode({
          type: 'INSTANCE',
          componentId: null,
          instanceOverrides: {
            self: [['name', { defined: true, value: 'Own name' }]],
            descendants: [['9:2', [['text', { defined: true, value: 'Child' }]]]]
          },
          overrides: { '9:2:name': 'Legacy wins only without state' },
          children: [handNode({ id: '9:2', type: 'TEXT', text: 'Child' })]
        })
      ])
    )
  )
)
// A record key no node field names: TS keeps it on the created node, and the driver's canonical
// node check throws `canonical: unknown key` when it encodes the node; the typed Rust graph drops
// the key, so its paste refuses it at the same place (ADR-029).
pairdrawPastes.push(
  pairdrawPaste(
    deflated(handPayload([handNode({ connectorCurveBandles: [] })]))
  )
)
pairdrawPastes.push(
  pairdrawPaste(
    deflated(
      handPayload([
        handNode({ type: 'INSTANCE', overrides: { name: 'Own', '9:2:name': 'Child', bare: true } })
      ])
    )
  )
)
pairdrawPastes.push(pairdrawPaste('<!--(pairdraw)!!!(/pairdraw)-->'))
pairdrawPastes.push(pairdrawPaste(rawPairdraw('not json')))
pairdrawPastes.push(pairdrawPaste(deflated({ format: 'pairdraw/v2', nodes: [] })))
pairdrawPastes.push(pairdrawPaste(deflated({ format: 'pairdraw/v1', nodes: 'x' })))
pairdrawPastes.push(pairdrawPaste(deflated(handPayload([handNode({ type: 'NOPE' })]))))
pairdrawPastes.push(pairdrawPaste(deflated(handPayload([handNode({ children: [{ id: '9:2' }] })]))))
pairdrawPastes.push(pairdrawPaste(deflated(handPayload([handNode({ x: 'ten' })]))))
pairdrawPastes.push(pairdrawPaste(deflated(handPayload([handNode()], { i1: 5 }))))
pairdrawPastes.push(pairdrawPaste(deflated(handPayload([handNode({ type: 'TEXT', textPicture: '!!' })]))))

// A Figma paste that replaces the selection: one undo step whose redo/undo is the transfer
// operation (`replaceTargetsWithCreated` with the paste's `operation`).
const replacement = () =>
  clipboardHTML([DOC, PAGE, frameChange(2, 1, { x: 30, y: 40 })], [])
for (const extra of [{}, { then: 'undo' }, { then: 'redo' }] as Op[]) {
  figPastes.push([
    ...START,
    frame(0, 0, 300, 200),
    frame(10, 10, 100, 100),
    select('0:4'),
    { op: 'pasteFromHTML', html: replacement(), replaceSelection: true, ...extra }
  ])
}
figPastes.push([
  ...START,
  frame(0, 0, 300, 200),
  select('0:3'),
  { op: 'pasteFromHTML', html: replacement(), replaceSelection: true, replaceInInstance: true }
])
// A Figma payload whose layer has an IMAGE fill this document has no bytes for: the paste ends
// with the host's image hydration, which with no resolver reports the missing hashes.
figPastes.push([
  ...START,
  {
    op: 'pasteFromHTML',
    html: clipboardHTML(
      [
        DOC,
        PAGE,
        {
          ...frameChange(2, 1),
          type: 'RECTANGLE',
          fillPaints: [
            { type: 'IMAGE', image: { hash: Uint8Array.from([1, 2, 3, 4]) }, visible: true, opacity: 1 }
          ]
        } as NodeChange
      ],
      []
    )
  }
])
figPastes.push([...START, { op: 'pasteFromHTML', html: 5 }])
figPastes.push([...START, { op: 'pasteFromHTML', html: clipboardHTML([DOC, PAGE], []), then: 'later' }])

// A page snapshot restores the document's variables too (`restorePageFromSnapshot`, page.ts:61):
// the variables it saved come back and a layer on another page that binds one takes its value.
const pageVars: Op[][] = [
  [
    ...START,
    {
      op: 'addCollection',
      collection: {
        id: 'c1',
        name: 'Theme',
        modes: [{ modeId: 'm1', name: 'Default' }],
        defaultModeId: 'm1',
        variableIds: []
      }
    },
    {
      op: 'addVariable',
      variable: {
        id: 'v1',
        name: 'Ink',
        type: 'COLOR',
        collectionId: 'c1',
        valuesByMode: { m1: { r: 1, g: 0, b: 0, a: 1 } },
        description: '',
        hiddenFromPublishing: false
      }
    },
    frame(0, 0, 100, 100),
    {
      op: 'updateNode',
      id: '0:3',
      changes: { fills: [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }] }
    },
    { op: 'bindVariable', nodeId: '0:3', field: 'fills/0/color', variableId: 'v1' },
    { op: 'snapshotPage', as: 's' },
    {
      op: 'addVariable',
      variable: {
        id: 'v1',
        name: 'Ink',
        type: 'COLOR',
        collectionId: 'c1',
        valuesByMode: { m1: { r: 0, g: 1, b: 0, a: 1 } },
        description: '',
        hiddenFromPublishing: false
      }
    },
    nodeOf('0:3'),
    { op: 'restorePageFromSnapshot', name: 's' },
    nodeOf('0:3'),
    { op: 'getActiveModeId', collectionId: 'c1' },
    { op: 'getVariablesForCollection', collectionId: 'c1' },
    ...END
  ]
]

// Wheel and pinch navigation (`wheel.ts`, `gesture.ts`, `setupWheelPanZoom`): wheelPanDelta,
// isWheelZoom, createWheelSteps (mac, windows, other; pan, pinch, wheel zoom, notch acceleration
// and caps), applying events to the editor viewport, and the WebKit gesture formula.
const WHEELS: Op[][] = [
  // wheelPanDelta, isWheelZoom and their argument errors
  [
    { op: 'wheelPanDelta', deltaX: 0, deltaY: 10 },
    { op: 'wheelPanDelta', deltaX: 0, deltaY: -10, shiftKey: true },
    { op: 'wheelPanDelta', deltaX: 5, deltaY: 0, shiftKey: true },
    { op: 'wheelPanDelta', deltaX: 5, deltaY: 5, shiftKey: true },
    { op: 'wheelPanDelta', deltaX: 7, deltaY: 5, shiftKey: true },
    { op: 'wheelPanDelta', deltaX: -3, deltaY: 7, deltaMode: 1 },
    { op: 'wheelPanDelta', deltaX: 1, deltaY: -2, deltaMode: 2 },
    { op: 'wheelPanDelta', deltaX: 1, deltaY: 2, deltaMode: 3 },
    { op: 'wheelPanDelta', deltaX: 1, deltaY: 2, deltaMode: num(NaN) },
    { op: 'wheelPanDelta', deltaX: num(NaN), deltaY: 1 },
    { op: 'wheelPanDelta', deltaX: 0, deltaY: num(Infinity) },
    { op: 'wheelPanDelta', deltaX: num(-0), deltaY: 0, shiftKey: true },
    { op: 'wheelPanDelta', deltaX: num(-0), deltaY: num(-0) },
    { op: 'isWheelZoom' },
    { op: 'isWheelZoom', ctrlKey: true },
    { op: 'isWheelZoom', metaKey: true },
    { op: 'isWheelZoom', ctrlKey: false, metaKey: true },
    { op: 'isWheelZoom', ctrlKey: true, metaKey: true },
    { op: 'wheelPanDelta', deltaX: 0 },
    { op: 'wheelPanDelta', deltaX: 'x', deltaY: 0 },
    { op: 'wheelPanDelta', deltaX: 0, deltaY: 0, deltaMode: 'x' },
    { op: 'wheelPanDelta', deltaX: 0, deltaY: 0, shiftKey: 1 },
    { op: 'isWheelZoom', ctrlKey: 1 },
    { op: 'wheelSteps' },
    { op: 'wheelSteps', platform: 'linux', events: [] },
    { op: 'wheelSteps', platform: 'mac' },
    { op: 'wheelSteps', platform: 'mac', events: {} },
    { op: 'wheelSteps', platform: 'mac', zoomSpeed: 'x', events: [] },
    { op: 'wheelSteps', platform: 'mac', wheelZooms: 1, events: [] },
    { op: 'wheelSteps', platform: 'mac', invert: 'x', events: [] },
    { op: 'wheelSteps', platform: 'mac', events: [1] },
    { op: 'wheelSteps', platform: 'mac', events: [{}] },
    { op: 'wheelSteps', platform: 'mac', events: [{ deltaX: 0, deltaY: 0, ctrlKey: 1 }] },
    { op: 'wheelSteps', platform: 'mac', events: [{ deltaX: 0, deltaY: 0, wheelDeltaX: 'x' }] },
    { op: 'wheelApply', platform: 'mac', events: [{ deltaX: 0, deltaY: 0 }] },
    { op: 'gestureZoom', scale: 1, centerX: 0, centerY: 0 },
    { op: 'gestureZoom', startZoom: 1, scale: 'x', centerX: 0, centerY: 0 },
    { op: 'gestureZoom', startZoom: 1, scale: 1, centerX: 0 },
    { op: 'gestureZoom', startZoom: 1, scale: 1, centerX: 0, centerY: 0 },
    { op: 'wheelApply', platform: 'mac', events: [{ deltaX: 0, deltaY: 0, centerX: 0, centerY: 0 }] }
  ],
  // createWheelSteps on mac: pan, shift, delta modes, caps, pinch, wheel zoom, options
  [
    ...START,
    {
      op: 'wheelSteps',
      platform: 'mac',
      events: [
        { deltaX: 0, deltaY: 10 },
        { deltaX: 0, deltaY: -10 },
        { deltaX: 10, deltaY: 0 },
        { deltaX: 30, deltaY: 40 },
        { deltaX: 300, deltaY: 400 },
        { deltaX: 5, deltaY: 5, shiftKey: true },
        { deltaX: 0, deltaY: 5, shiftKey: true },
        { deltaX: 0, deltaY: 0 },
        { deltaX: num(-0), deltaY: num(-0) },
        { deltaX: num(NaN), deltaY: 10 },
        { deltaX: 0, deltaY: num(Infinity) },
        { deltaX: 0, deltaY: num(-Infinity) },
        { deltaX: 0, deltaY: 1.5, deltaMode: 1 },
        { deltaX: 0, deltaY: 1, deltaMode: 2 },
        { deltaX: 0, deltaY: -3, deltaMode: 1, shiftKey: true },
        { deltaX: 200, deltaY: -150, shiftKey: true },
        { deltaX: 3, deltaY: 4, deltaMode: 1 },
        { deltaX: 0, deltaY: 0, ctrlKey: true, deltaMode: 2 }
      ]
    },
    {
      op: 'wheelSteps',
      platform: 'mac',
      events: [
        { deltaX: 0, deltaY: -100, ctrlKey: true },
        { deltaX: 0, deltaY: -50.5, ctrlKey: true },
        { deltaX: 0, deltaY: 50, ctrlKey: true },
        { deltaX: 0, deltaY: 0, ctrlKey: true },
        { deltaX: 0, deltaY: -1, ctrlKey: true },
        { deltaX: 0, deltaY: 1e6, ctrlKey: true },
        { deltaX: 0, deltaY: -1e6, ctrlKey: true },
        { deltaX: 0, deltaY: -10, metaKey: true },
        { deltaX: 0, deltaY: -10.5, metaKey: true },
        { deltaX: 0, deltaY: 120, ctrlKey: true },
        { deltaX: 0, deltaY: 120, ctrlKey: true, deltaMode: 1 },
        { deltaX: 0, deltaY: 3, ctrlKey: true, deltaMode: 1 },
        { deltaX: 3, deltaY: 0, ctrlKey: true, deltaMode: 1 },
        { deltaX: 0, deltaY: -120, metaKey: true },
        { deltaX: 0, deltaY: -120, metaKey: true, deltaMode: 1 },
        { deltaX: 0, deltaY: num(NaN), ctrlKey: true },
        { deltaX: 0, deltaY: num(Infinity), ctrlKey: true }
      ]
    },
    {
      op: 'wheelSteps',
      platform: 'mac',
      zoomSpeed: 0.5,
      events: [
        { deltaX: 0, deltaY: -100, ctrlKey: true },
        { deltaX: 0, deltaY: 40, metaKey: true },
        { deltaX: 0, deltaY: 20, wheelZooms: true },
        { deltaX: 0, deltaY: 20 }
      ]
    },
    {
      op: 'wheelSteps',
      platform: 'mac',
      zoomSpeed: 2,
      invert: true,
      events: [
        { deltaX: 0, deltaY: -100, ctrlKey: true },
        { deltaX: 0, deltaY: -100, ctrlKey: true, deltaMode: 1 },
        { deltaX: 0, deltaY: 120, ctrlKey: true, wheelDeltaX: 0, wheelDeltaY: 120 },
        { deltaX: 0, deltaY: -10, metaKey: true },
        { deltaX: 0, deltaY: -10, metaKey: true, deltaMode: 1 }
      ]
    },
    {
      op: 'wheelSteps',
      platform: 'mac',
      wheelZooms: true,
      events: [
        { deltaX: 0, deltaY: 10 },
        { deltaX: 0, deltaY: -10 },
        { deltaX: 0, deltaY: 10, shiftKey: true },
        { deltaX: 12, deltaY: 10 },
        { deltaX: 10, deltaY: 10 },
        { deltaX: -10, deltaY: -5 },
        { deltaX: 0, deltaY: 10, ctrlKey: true },
        { deltaX: 0, deltaY: 10, metaKey: true }
      ]
    },
    {
      op: 'wheelSteps',
      platform: 'mac',
      wheelZooms: true,
      invert: true,
      events: [
        { deltaX: 0, deltaY: 10 },
        { deltaX: 0, deltaY: 10, shiftKey: true },
        { deltaX: 12, deltaY: 10 },
        { deltaX: 0, deltaY: -10, ctrlKey: true },
        { deltaX: 0, deltaY: 120, ctrlKey: true },
        { deltaX: 0, deltaY: -10, metaKey: true }
      ]
    },
    // other platforms: no Windows notches; Ctrl+wheel integer delta counts as a mouse turn
    {
      op: 'wheelSteps',
      platform: 'other',
      invert: true,
      events: [
        { deltaX: 0, deltaY: 120, ctrlKey: true },
        { deltaX: 0, deltaY: 23.5, ctrlKey: true },
        { deltaX: 0, deltaY: -10, metaKey: true },
        { deltaX: 0, deltaY: 60, ctrlKey: true, deltaMode: 1 }
      ]
    },
    ...END
  ],
  // createWheelSteps on Windows: legacy and integer notches, acceleration, caps, zoom
  [
    ...START,
    {
      op: 'wheelSteps',
      platform: 'windows',
      events: [
        { deltaX: 0, deltaY: 120, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 0 },
        { deltaX: 0, deltaY: 120, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 16 },
        { deltaX: 0, deltaY: 120, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 32 },
        { deltaX: 0, deltaY: 120, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 48 },
        { deltaX: 0, deltaY: 120, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 64 },
        { deltaX: 0, deltaY: 120, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 130 },
        { deltaX: 0, deltaY: 120, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 180 },
        { deltaX: 0, deltaY: 120, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 229 },
        { deltaX: 0, deltaY: -120, wheelDeltaX: 0, wheelDeltaY: -120, timeStamp: 240 },
        { deltaX: 0, deltaY: 240, wheelDeltaX: 0, wheelDeltaY: 240, timeStamp: 250 },
        { deltaX: 120, deltaY: 0, wheelDeltaX: 120, wheelDeltaY: 0, timeStamp: 300 },
        { deltaX: 0, deltaY: 120, wheelDeltaX: 0, wheelDeltaY: 0, timeStamp: 400 },
        { deltaX: 0, deltaY: 120.5, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 500 },
        { deltaX: 0, deltaY: 120.5, timeStamp: 510 },
        { deltaX: 0, deltaY: 130, wheelDeltaX: 0, wheelDeltaY: 130, timeStamp: 600 },
        { deltaX: 3, deltaY: 0, deltaMode: 1, timeStamp: 700 },
        { deltaX: 0, deltaY: 2.5, deltaMode: 1, timeStamp: 800 },
        { deltaX: 0, deltaY: 99, timeStamp: 900 },
        { deltaX: 0, deltaY: 98, timeStamp: 1000 },
        { deltaX: 0, deltaY: -120, wheelDeltaX: 0, wheelDeltaY: -120, timeStamp: num(-0) },
        { deltaX: 0, deltaY: 120, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: num(NaN) },
        { deltaX: 0, deltaY: 120, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: num(Infinity) },
        { deltaX: 0, deltaY: num(-0), wheelDeltaX: 0, wheelDeltaY: num(-0) }
      ]
    },
    {
      op: 'wheelSteps',
      platform: 'windows',
      zoomSpeed: 0.5,
      invert: true,
      events: [
        { deltaX: 0, deltaY: 120, ctrlKey: true, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 0 },
        { deltaX: 0, deltaY: 120, ctrlKey: true, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 16 },
        { deltaX: 0, deltaY: 120, ctrlKey: true, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 32 },
        { deltaX: 0, deltaY: 120, ctrlKey: true, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 48 },
        { deltaX: 0, deltaY: 120, metaKey: true, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 64 },
        { deltaX: 0, deltaY: 240, wheelDeltaX: 0, wheelDeltaY: 240, timeStamp: 80 },
        { deltaX: 0, deltaY: 120, ctrlKey: true, deltaMode: 1, timeStamp: 96 }
      ]
    },
    {
      op: 'wheelSteps',
      platform: 'windows',
      events: [
        { deltaX: 0, deltaY: 120, ctrlKey: true, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 0 },
        { deltaX: 0, deltaY: 120, ctrlKey: true, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 16 },
        { deltaX: 0, deltaY: 120, metaKey: true, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 32 },
        { deltaX: 0, deltaY: 120, deltaMode: 1, timeStamp: 48 }
      ]
    },
    ...END
  ],
  // wheelApply: pan and zoom about each event's pointer on the editor viewport
  [
    ...START,
    { op: 'setZoomAroundPoint', level: 1.5, centerX: 400, centerY: 300 },
    { op: 'pan', dx: 20, dy: 30 },
    {
      op: 'wheelApply',
      platform: 'mac',
      events: [
        { deltaX: 0, deltaY: 10, centerX: 100, centerY: 50 },
        { deltaX: 0, deltaY: -100, ctrlKey: true, centerX: 300, centerY: 200 },
        { deltaX: 0, deltaY: 5, shiftKey: true, centerX: 10, centerY: 10 },
        { deltaX: 0, deltaY: -20, metaKey: true, centerX: 800, centerY: 600 },
        { deltaX: 100, deltaY: 0, centerX: 0, centerY: 0 },
        { deltaX: 0, deltaY: 1e6, ctrlKey: true, centerX: num(-0), centerY: 0 }
      ]
    },
    { op: 'editorView' },
    {
      op: 'wheelApply',
      platform: 'windows',
      zoomSpeed: 2,
      wheelZooms: true,
      invert: true,
      events: [
        { deltaX: 0, deltaY: 120, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 0, centerX: 400, centerY: 300 },
        { deltaX: 0, deltaY: 120, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 16, centerX: 400, centerY: 300 },
        { deltaX: 0, deltaY: 120, ctrlKey: true, wheelDeltaX: 0, wheelDeltaY: 120, timeStamp: 32, centerX: 200, centerY: 150 },
        { deltaX: 0, deltaY: -120, shiftKey: true, wheelDeltaX: 0, wheelDeltaY: -120, timeStamp: 48, centerX: 500, centerY: 400 }
      ]
    },
    { op: 'editorView' },
    {
      op: 'wheelApply',
      platform: 'other',
      events: [{ deltaX: 0, deltaY: num(NaN), centerX: 100, centerY: 50 }]
    },
    { op: 'editorView' },
    ...END
  ],
  // gestureZoom: the WebKit pinch formula and setZoomAroundPoint
  [
    ...START,
    { op: 'gestureZoom', startZoom: 1, scale: 1.25, centerX: 400, centerY: 300 },
    { op: 'editorView' },
    { op: 'gestureZoom', startZoom: 1, scale: 1.5, centerX: 400, centerY: 300 },
    { op: 'editorView' },
    { op: 'zoomTo100' },
    { op: 'pan', dx: 20, dy: 30 },
    { op: 'setZoomAroundPoint', level: 1.5, centerX: 400, centerY: 260 },
    { op: 'gestureZoom', startZoom: 1.5, scale: 1.25, centerX: 400, centerY: 260 },
    { op: 'editorView' },
    { op: 'zoomTo100' },
    { op: 'setZoomAroundPoint', level: 1.5, centerX: 400, centerY: 260 },
    { op: 'gestureZoom', startZoom: 1.5, scale: 1.25, zoomSpeed: 0.5, centerX: 400, centerY: 260 },
    { op: 'editorView' },
    { op: 'zoomTo100' },
    { op: 'gestureZoom', startZoom: 1, scale: 0.8, zoomSpeed: 2, centerX: 0, centerY: 0 },
    { op: 'editorView' },
    { op: 'gestureZoom', startZoom: 1, scale: 1, centerX: 0, centerY: 0 },
    { op: 'gestureZoom', startZoom: 0, scale: 1.25, centerX: 100, centerY: 100 },
    { op: 'editorView' },
    { op: 'gestureZoom', startZoom: 1, scale: 0, centerX: 100, centerY: 100 },
    { op: 'editorView' },
    { op: 'gestureZoom', startZoom: 1, scale: 1e10, centerX: 50, centerY: 50 },
    { op: 'editorView' },
    { op: 'gestureZoom', startZoom: 1, scale: 1e-10, centerX: 50, centerY: 50 },
    { op: 'editorView' },
    { op: 'gestureZoom', startZoom: 1, scale: num(NaN), centerX: 100, centerY: 100 },
    { op: 'gestureZoom', startZoom: 1, scale: -1, centerX: 100, centerY: 100 },
    { op: 'gestureZoom', startZoom: num(NaN), scale: 1.2, centerX: 100, centerY: 100 },
    { op: 'gestureZoom', startZoom: 1, scale: num(Infinity), centerX: 100, centerY: 100 },
    { op: 'gestureZoom', startZoom: 1, scale: 1.2, zoomSpeed: num(NaN), centerX: 100, centerY: 100 },
    { op: 'gestureZoom', startZoom: 1, scale: 1.2, centerX: num(-0), centerY: 0 },
    { op: 'zoomTo100' },
    { op: 'gestureZoom', startZoom: 1, scale: 1.2, zoomSpeed: -1, centerX: num(Infinity), centerY: num(-0) },
    ...END
  ]
]

// ── the interface theme on editor creation (`createEditor`, create.ts:234-240) and `addPage`
// (pages.ts:397): a first page with no stored background takes `PAGE_DEFAULT_BACKGROUNDS[theme]`,
// one that stores a background keeps it, and every added page follows the editor's theme.
const storedBackground = (raw: Op): Op => ({
  op: 'updateNode',
  id: P,
  changes: {
    source: {
      drawio: null,
      editedFields: [],
      fig: {
        componentPropAssignments: [],
        derivedSymbolData: [],
        derivedSymbolDataLayoutVersion: null,
        layout: null,
        rawNodeFields: raw,
        rawSize: null,
        rawTransform: null,
        symbolOverrides: [],
        uniformScaleFactor: null
      },
      format: null,
      id: null,
      orderKey: null
    }
  }
})
const themed = (theme: unknown, before: Op[] = []): Op[] => [
  ...before,
  { op: 'editorCreate', theme },
  { op: 'e3Watch' },
  nodeOf(P),
  { op: 'e3State' },
  { op: 'addPage' },
  { op: 'editorGetPages', includeInternal: false },
  { op: 'e3State' },
  UNDO,
  { op: 'e3State' },
  REDO,
  { op: 'e3State' },
  { op: 'addPage', name: 'Second' },
  { op: 'e3State' },
  ...END
]
const THEMED: Op[][] = [
  themed('dark'),
  themed('light'),
  themed('dark', [storedBackground({ backgroundColor: { r: 0, g: 1, b: 0, a: 1 } })]),
  themed('light', [
    storedBackground({
      backgroundPaints: [
        { type: 'SOLID', color: { r: 0.2, g: 0.3, b: 0.4, a: 1 }, opacity: 1, visible: true }
      ]
    })
  ]),
  themed('dark', [storedBackground({ backgroundPaints: [] })]),
  themed('dark', [storedBackground({ other: 1 })]),
  // `addPage` with no theme takes the light background.
  [...START, { op: 'addPage' }, { op: 'e3State' }, ...END],
  [{ op: 'editorCreate', theme: 'blue' }, { op: 'e3State' }],
  [{ op: 'editorCreate', theme: 1 }, { op: 'e3State' }],
  [{ op: 'editorCreate', theme: null }, { op: 'e3State' }],
  [{ op: 'editorCreate', theme: 'dark' }, { op: 'editorCreate', theme: 'dark' }]
]

// Canvas input geometry the native canvas input ports (`transformZoneAt`, `pressesTinyLayer`,
// `calculateResizeRect`, `isPastDragThreshold`): every handle and corner, small and tiny boxes,
// zoom, the aspect lock and the argument errors.
const zonePoints = [
  [100, 100], [99, 99], [96, 96], [90, 90], [85, 85], [150, 100], [150, 97], [150, 92],
  [200, 150], [204, 154], [212, 162], [220, 170], [100, 175], [97, 175], [150, 175],
  [150, 250], [150, 254], [203, 250], [100, 250], [300, 300], [150, 200], [130, 120]
]
const tinyPoints = [[10, 10], [12, 12], [5, 10], [3, 3], [10, 20], [10, 30], [30, 10], [13, 13], [-1, 10]]
const handles = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w']
const CANVAS_INPUT: Op[][] = [
  zonePoints.map(([x, y]) => ({ op: 'transformZoneAt', x, y, rx: 100, ry: 100, rw: 100, rh: 150, zoom: 1 })),
  zonePoints.map(([x, y]) => ({ op: 'transformZoneAt', x, y, rx: 100, ry: 100, rw: 100, rh: 150, zoom: 2 })),
  zonePoints.map(([x, y]) => ({ op: 'transformZoneAt', x: x / 4, y: y / 4, rx: 25, ry: 25, rw: 20, rh: 15, zoom: 1 })),
  tinyPoints.map(([x, y]) => ({ op: 'transformZoneAt', x, y, rx: 8, ry: 8, rw: 4, rh: 4, zoom: 1 })),
  tinyPoints.map(([x, y]) => ({ op: 'pressesTinyLayer', x, y, rx: 8, ry: 8, rw: 4, rh: 4, zoom: 1 })),
  tinyPoints.map(([x, y]) => ({ op: 'pressesTinyLayer', x, y, rx: 8, ry: 8, rw: 4, rh: 4, zoom: 4 })),
  tinyPoints.map(([x, y]) => ({ op: 'pressesTinyLayer', x, y, rx: 0, ry: 0, rw: 40, rh: 40, zoom: 1 })),
  [
    { op: 'transformZoneAt', x: 0, y: 0, rx: 0, ry: 0, rw: 0, rh: 0, zoom: 1 },
    { op: 'transformZoneAt', x: 0, y: 0, rx: 0, ry: 0, rw: 0, rh: 100, zoom: 1 },
    { op: 'transformZoneAt', x: 0, y: 50, rx: 0, ry: 0, rw: 0, rh: 100, zoom: 1 },
    { op: 'transformZoneAt', x: 1, y: 1, rx: 0, ry: 0, rw: 100, rh: 100, zoom: num(NaN) },
    { op: 'transformZoneAt', x: 1, y: 1, rx: 0, ry: 0, rw: -50, rh: 100, zoom: 1 },
    { op: 'transformZoneAt', x: 1, y: 1, rx: 0, ry: 0, rw: 100 },
    { op: 'pressesTinyLayer', x: 'a', y: 1, rx: 0, ry: 0, rw: 1, rh: 1, zoom: 1 }
  ],
  ...[null, 1.5, 0.5].map((aspect) =>
    handles.flatMap((handle) =>
      [[10, 5], [-30, -20], [-250, 40], [0, 0], [120, -400]].map(([dx, dy]) => ({
        op: 'calculateResizeRect',
        handle,
        x: 10,
        y: 20,
        width: 200,
        height: 100,
        dx,
        dy,
        ...(aspect === null ? {} : { aspect })
      }))
    )
  ),
  [
    { op: 'calculateResizeRect', handle: 'se', x: 0, y: 0, width: 0, height: 0, dx: 5, dy: 5, aspect: 1 },
    { op: 'calculateResizeRect', handle: 'nw', x: 0, y: 0, width: 10, height: 10, dx: 10, dy: 10 },
    { op: 'calculateResizeRect', handle: 'e', x: 0, y: 0, width: 10, height: 10, dx: num(NaN), dy: 0 },
    { op: 'calculateResizeRect', handle: 'x', x: 0, y: 0, width: 10, height: 10, dx: 1, dy: 1 },
    { op: 'calculateResizeRect', handle: 'se', x: 0, y: 0, width: 10, height: 10, dx: 1 }
  ],
  [
    { op: 'isPastDragThreshold', startX: 0, startY: 0, x: 2, y: 2 },
    { op: 'isPastDragThreshold', startX: 0, startY: 0, x: 3, y: 0 },
    { op: 'isPastDragThreshold', startX: 0, startY: 0, x: 2.9, y: 0 },
    { op: 'isPastDragThreshold', startX: 10, startY: 10, x: 8, y: 12.3 },
    { op: 'isPastDragThreshold', startX: 0, startY: 0, x: num(NaN), y: 0 },
    { op: 'isPastDragThreshold', startX: 0, startY: 0, x: -3, y: 0 },
    { op: 'isPastDragThreshold', startX: 0, startY: 0, x: 1 }
  ]
]

// Sticky note and zoom tools (`shared/input/sticky/draw.ts`, `canvas/zoom/input.ts`), driven
// through the canvas input's pointer lifecycle (`canvasPress`, `canvasMove`, `canvasRelease`,
// `canvasCancel`, `canvasDrag`): press/move/release/cancel, modifiers, click vs drag, parent
// frames, rotated frames, the zoom threshold, Alt and the marquee.
const canvasEvent = (cx: number, cy: number, extra: Op = {}): Op => ({
  cx,
  cy,
  sx: cx,
  sy: cy,
  ...extra
})
const canvasPress = (pointer: Op): Op => ({ op: 'canvasPress', ...pointer })
const canvasMoveTo = (pointer: Op): Op => ({ op: 'canvasMove', ...pointer })
const CANVAS_TOOLS: Op[][] = [
  // Sticky click: default size at the click, its body ready to type.
  [
    { op: 'editorCreate' },
    { op: 'setTool', tool: 'STICKY' },
    canvasPress(canvasEvent(100.4, 120.6)),
    { op: 'canvasDrag' },
    { op: 'canvasRelease' },
    { op: 'canvasTextEditing' },
    { op: 'canvasDrag' },
    { op: 'editorGetChildren', id: P },
    nodeOf('0:3'),
    nodeOf('0:4'),
    nodeOf('0:5')
  ],
  // Sticky drag right and down scales the note from the press corner.
  [
    { op: 'editorCreate' },
    { op: 'setTool', tool: 'STICKY' },
    canvasPress(canvasEvent(100, 100)),
    canvasMoveTo(canvasEvent(400, 260)),
    { op: 'canvasDrag' },
    nodeOf('0:3'),
    { op: 'canvasRelease' },
    { op: 'canvasTextEditing' },
    { op: 'editorGetChildren', id: P },
    nodeOf('0:3'),
    nodeOf('0:4'),
    nodeOf('0:5')
  ],
  // Sticky drag toward the top-left moves the corner inward.
  [
    { op: 'editorCreate' },
    { op: 'setTool', tool: 'STICKY' },
    canvasPress(canvasEvent(400, 400)),
    canvasMoveTo(canvasEvent(250, 220)),
    { op: 'canvasRelease' },
    { op: 'editorGetChildren', id: P },
    nodeOf('0:3')
  ],
  // A drag shorter than two pixels is a click: the note keeps its default size.
  [
    { op: 'editorCreate' },
    { op: 'setTool', tool: 'STICKY' },
    canvasPress(canvasEvent(300, 300)),
    canvasMoveTo(canvasEvent(301, 300.4)),
    { op: 'canvasRelease' },
    { op: 'editorGetChildren', id: P },
    nodeOf('0:3')
  ],
  // Cancel drops the note and its undo batch.
  [
    { op: 'editorCreate' },
    { op: 'setTool', tool: 'STICKY' },
    canvasPress(canvasEvent(200, 200)),
    canvasMoveTo(canvasEvent(350, 350)),
    { op: 'canvasDrag' },
    { op: 'canvasCancel' },
    { op: 'canvasDrag' },
    { op: 'canvasTextEditing' },
    { op: 'editorGetChildren', id: P },
    nodeOf('0:3')
  ],
  // A note pressed inside a frame lands in it.
  [
    { op: 'editorCreate' },
    frame(50, 50, 300, 200),
    { op: 'setTool', tool: 'STICKY' },
    canvasPress(canvasEvent(120.6, 110.4)),
    canvasMoveTo(canvasEvent(220, 210)),
    { op: 'canvasRelease' },
    { op: 'editorGetChildren', id: '0:3' }
  ],
  // The press maps into a rotated frame through its world matrix.
  [
    { op: 'editorCreate' },
    node('FRAME', P, { x: 100, y: 100, width: 200, height: 100, rotation: 90 }),
    { op: 'setTool', tool: 'STICKY' },
    canvasPress(canvasEvent(200, 150)),
    canvasMoveTo(canvasEvent(230, 180)),
    { op: 'canvasRelease' },
    { op: 'editorGetChildren', id: '0:3' }
  ],
  // Right-click while STICKY is active starts the note too (`pressCanvasTool` sends every
  // non-middle button to the active tool and STICKY has no button check).
  [
    { op: 'editorCreate' },
    { op: 'setTool', tool: 'STICKY' },
    canvasPress(canvasEvent(100, 100, { button: 2 })),
    { op: 'canvasDrag' },
    { op: 'canvasRelease' },
    { op: 'editorGetChildren', id: P },
    nodeOf('0:3')
  ],
  // Zoom click zooms in about the pointer; Alt zooms out.
  [
    { op: 'editorCreate' },
    { op: 'setTool', tool: 'ZOOM' },
    canvasPress(canvasEvent(200, 150)),
    { op: 'canvasDrag' },
    { op: 'canvasRelease' },
    { op: 'editorView' },
    canvasPress(canvasEvent(120, 80, { alt: true })),
    { op: 'canvasDrag' },
    { op: 'canvasRelease' },
    { op: 'editorView' }
  ],
  // Zoom drag frames an area and shows the marquee until release.
  [
    { op: 'editorCreate' },
    { op: 'setTool', tool: 'ZOOM' },
    canvasPress(canvasEvent(100, 100)),
    canvasMoveTo(canvasEvent(110, 110)),
    { op: 'canvasDrag' },
    canvasMoveTo(canvasEvent(300, 200)),
    { op: 'canvasDrag' },
    { op: 'editorView' },
    { op: 'canvasRelease' },
    { op: 'editorView' }
  ],
  // A move under the drag threshold (screen pixels) leaves the marquee clear.
  [
    { op: 'editorCreate' },
    { op: 'setTool', tool: 'ZOOM' },
    canvasPress(canvasEvent(100, 100)),
    canvasMoveTo(canvasEvent(102, 100)),
    { op: 'canvasDrag' },
    { op: 'editorView' },
    { op: 'canvasRelease' },
    { op: 'editorView' }
  ],
  // Alt held on the last move stays for the click release; a framed area wins over Alt.
  [
    { op: 'editorCreate' },
    { op: 'setTool', tool: 'ZOOM' },
    canvasPress(canvasEvent(200, 150)),
    canvasMoveTo(canvasEvent(200, 150, { alt: true })),
    { op: 'canvasRelease' },
    { op: 'editorView' },
    canvasPress(canvasEvent(50, 50)),
    canvasMoveTo(canvasEvent(250, 150, { alt: true })),
    { op: 'canvasRelease' },
    { op: 'editorView' }
  ],
  // Cancel clears the marquee and leaves the view where it was.
  [
    { op: 'editorCreate' },
    { op: 'setTool', tool: 'ZOOM' },
    canvasPress(canvasEvent(100, 100)),
    canvasMoveTo(canvasEvent(300, 200)),
    { op: 'canvasDrag' },
    { op: 'editorView' },
    { op: 'canvasCancel' },
    { op: 'canvasDrag' },
    { op: 'editorView' }
  ],
  // A non-left zoom press starts nothing.
  [
    { op: 'editorCreate' },
    { op: 'setTool', tool: 'ZOOM' },
    canvasPress(canvasEvent(100, 100, { button: 2 })),
    { op: 'canvasDrag' },
    { op: 'canvasRelease' }
  ],
  // Argument errors of the pointer ops.
  [{ op: 'canvasPress' }],
  [{ op: 'editorCreate' }, { op: 'canvasPress', cx: 1, cy: 2, sx: 3, sy: 4, button: 'x' }],
  [{ op: 'editorCreate' }, { op: 'canvasPress', cx: 1, cy: 2, sx: 3, sy: 4, shift: 1 }],
  [{ op: 'editorCreate' }, { op: 'canvasMove', cx: 1 }],
  [{ op: 'canvasDrag' }]
]

// Viewport glide math (`packages/vue/src/canvas/viewport/tween.ts`): the easing curve and the
// interpolation the zoom tool's commit animates with.
const CANVAS_TWEEN: Op[][] = [
  ...[-1, -0.0, 0, 0.25, 0.5, 0.75, 1, 2, 0.1, 0.9].map((t) => [
    { op: 'easeViewport', t: Object.is(t, -0) ? num(t) : t }
  ]),
  [{ op: 'easeViewport', t: num(NaN) }],
  [{ op: 'easeViewport' }],
  [
    { op: 'interpolateViewport', fromPanX: 0, fromPanY: 0, fromZoom: 1, toPanX: 100, toPanY: 50, toZoom: 1, t: 0.5 },
    { op: 'interpolateViewport', fromPanX: 0, fromPanY: 0, fromZoom: 1, toPanX: 100, toPanY: 50, toZoom: 2, t: 0.25 },
    { op: 'interpolateViewport', fromPanX: 10, fromPanY: 20, fromZoom: 2, toPanX: -30, toPanY: 70, toZoom: 0.5, t: 0.75 },
    { op: 'interpolateViewport', fromPanX: 0, fromPanY: 0, fromZoom: 1, toPanX: 10, toPanY: 20, toZoom: 2, t: 0 },
    { op: 'interpolateViewport', fromPanX: 0, fromPanY: 0, fromZoom: 1, toPanX: 10, toPanY: 20, toZoom: 2, t: 1 },
    { op: 'interpolateViewport', fromPanX: 0, fromPanY: 0, fromZoom: 1, toPanX: 10, toPanY: 20, toZoom: 2, t: -0.5 },
    { op: 'interpolateViewport', fromPanX: 0, fromPanY: 0, fromZoom: 1, toPanX: 10, toPanY: 20, toZoom: 2, t: 1.5 },
    { op: 'interpolateViewport', fromPanX: 0, fromPanY: 0, fromZoom: 0, toPanX: 0, toPanY: 0, toZoom: 0, t: 0.5 },
    { op: 'interpolateViewport', fromPanX: 0, fromPanY: 0, fromZoom: 1, toPanX: 10, toPanY: 20, toZoom: 2, t: num(NaN) },
    { op: 'interpolateViewport', fromPanX: 0, fromPanY: 0, fromZoom: 1, toPanX: num(NaN), toPanY: 20, toZoom: 2, t: 0.5 },
    { op: 'interpolateViewport', fromPanX: 0, fromPanY: 0, fromZoom: 1, toPanX: 10, toPanY: 20, toZoom: 2, t: 0.5 },
    { op: 'interpolateViewport', fromPanX: 5, fromPanY: 5, fromZoom: 3, toPanX: -15, toPanY: 0, toZoom: 1, t: 0.3333333333333333 }
  ],
  [{ op: 'interpolateViewport', fromPanX: 0, fromPanY: 0, fromZoom: 1, toPanX: 10, toPanY: 20, toZoom: 2 }]
]

// ── Paste properties (`clipboard/paste/properties.ts`) ───────────────────────────────────────
// The paste ops are async in TS and the driver defers them, so each script puts its paste op
// last; the paste's `then` option runs undo/redo inside the deferred task.
const propsSnapshotOp = (name: string, extra: Op = {}): Op => ({
  op: 'pastePropertiesSnapshot',
  name,
  ...extra
})
const propsHTMLOp = (html: string, extra: Op = {}): Op => ({
  op: 'pastePropertiesFromHTML',
  html,
  ...extra
})
const textNode = (parent: string, x: number, y: number, value: string, extra: Op = {}): Op =>
  node('TEXT', parent, { x, y, width: 60, height: 14, text: value, ...extra })
const LOOK_FILL = { type: 'SOLID', color: { r: 0.2, g: 0.4, b: 0.6, a: 1 }, opacity: 1, visible: true }
const OTHER_FILL = { type: 'SOLID', color: { r: 0.9, g: 0.1, b: 0.1, a: 1 }, opacity: 0.5, visible: true }
const LOOK_STROKE = {
  type: 'SOLID',
  align: 'CENTER',
  color: { r: 0, g: 0, b: 0, a: 1 },
  opacity: 1,
  visible: true,
  weight: 3
}
const LOOK_EFFECT = {
  type: 'DROP_SHADOW',
  color: { r: 0, g: 0, b: 0, a: 0.25 },
  offset: { x: 0, y: 4 },
  radius: 8,
  spread: 1,
  visible: true
}
const STYLE_SOURCE = (id: string): Op => ({
  drawio: null,
  editedFields: [],
  fig: {
    componentPropAssignments: [],
    derivedSymbolData: [],
    derivedSymbolDataLayoutVersion: null,
    layout: null,
    rawNodeFields: {},
    rawSize: null,
    rawTransform: null,
    symbolOverrides: [],
    uniformScaleFactor: null
  },
  format: null,
  id,
  orderKey: null
})
const LOOK_GRIDS = [
  {
    pattern: 'COLUMNS',
    sectionSize: 10,
    visible: true,
    color: { r: 1, g: 0, b: 0, a: 0.1 },
    alignment: 'STRETCH',
    gutterSize: 4,
    count: 3,
    offset: 0
  }
]
setIdSession(2)
const lookDeck = new SceneGraph()
const lookPage = lookDeck.getPages()[0].id
const lookFrameSrc = lookDeck.createNode('FRAME', lookPage, {
  x: 5,
  y: 6,
  width: 120,
  height: 70,
  name: 'Look',
  fills: [LOOK_FILL],
  strokes: [LOOK_STROKE],
  effects: [LOOK_EFFECT],
  opacity: 0.75,
  blendMode: 'OVERLAY',
  strokeWeight: 4,
  strokeAlign: 'OUTSIDE',
  strokeCap: 'ROUND',
  dashPattern: [4, 2],
  independentStrokeWeights: true,
  cornerRadius: 9,
  topLeftRadius: 12,
  bottomRightRadius: 3,
  independentCorners: true,
  cornerSmoothing: 0.4,
  layoutMode: 'VERTICAL',
  itemSpacing: 6,
  paddingTop: 5,
  primaryAxisAlign: 'CENTER',
  counterAxisSizing: 'HUG',
  itemReverseZIndex: true,
  layoutGrids: LOOK_GRIDS,
  fillStyleId: '0:3',
  strokeStyleId: 'S:missing',
  effectStyleId: null,
  gridStyleId: '0:3',
  boundVariables: { opacity: '0:6', layoutMode: 'gone', width: '0:6' }
})
const lookTextSrc = lookDeck.createNode('TEXT', lookPage, {
  x: 200,
  y: 6,
  width: 100,
  height: 30,
  name: 'LookText',
  text: 'Hello',
  fontSize: 18,
  fontFamily: 'Inter',
  fontWeight: 600,
  textAlignHorizontal: 'CENTER',
  fills: [OTHER_FILL],
  styleRuns: [
    {
      start: 0,
      length: 2,
      style: {
        fontSize: 22,
        fills: [LOOK_FILL],
        fillStyleId: '0:3',
        boundVariables: { fontSize: '0:5' },
        variableBindingScales: { fontSize: 2 }
      }
    }
  ],
  textStyleId: '0:3',
  boundVariables: { fontFamily: '0:5', fills: 'gone' }
})
const lookFrameHTML = buildPairdrawClipboardHTML([lookFrameSrc], lookDeck)
const lookTextHTML = buildPairdrawClipboardHTML([lookTextSrc], lookDeck)
const lookManyHTML = buildPairdrawClipboardHTML([lookFrameSrc, lookTextSrc], lookDeck)
const lookImageHTML = deflated(
  handPayload(
    [
      handNode({
        name: 'Pic',
        fills: [
          {
            type: 'IMAGE',
            color: { r: 0, g: 0, b: 0, a: 0 },
            opacity: 1,
            visible: true,
            imageHash: 'i1'
          }
        ],
        cornerRadius: 5,
        strokeWeight: 2
      })
    ],
    { i1: 'iVBORw0KGgo=' }
  )
)
const lookSectionHTML = deflated(
  handPayload([handNode({ type: 'SECTION', name: 'Section', fills: [LOOK_FILL] })])
)
const lookTwoHTML = deflated(handPayload([handNode(), handNode({ id: '9:2', name: 'Two' })]))

const PROPERTY_PASTES: Op[][] = [
  // Snapshot: a rich frame's look onto a rectangle, a text, a frame, a locked layer and a
  // section (which takes none).
  [
    ...START,
    frame(0, 0, 200, 100, {
      name: 'Source',
      fills: [LOOK_FILL],
      strokes: [LOOK_STROKE],
      effects: [LOOK_EFFECT],
      opacity: 0.5,
      blendMode: 'MULTIPLY',
      strokeWeight: 3,
      strokeAlign: 'INSIDE',
      strokeCap: 'ROUND',
      dashPattern: [2, 3],
      independentStrokeWeights: true,
      cornerRadius: 12,
      topLeftRadius: 3,
      independentCorners: true,
      cornerSmoothing: 0.2,
      layoutMode: 'VERTICAL',
      itemSpacing: 5,
      paddingTop: 7,
      primaryAxisAlign: 'CENTER',
      itemReverseZIndex: true,
      layoutGrids: LOOK_GRIDS,
      fillStyleId: 'S:fill',
      strokeStyleId: 'S:stroke',
      effectStyleId: 'S:effect',
      gridStyleId: 'S:grid',
      boundVariables: { opacity: 'v-op', width: 'v-w' }
    }),
    rect(P, 300, 0, { name: 'R' }),
    textNode(P, 300, 100, 'T', { name: 'T' }),
    frame(400, 0, 80, 80, { name: 'F', layoutMode: 'NONE' }),
    rect(P, 500, 0, { name: 'Locked', locked: true }),
    node('SECTION', P, { x: 0, y: 200, width: 100, height: 60, name: 'Sec' }),
    select('0:3'),
    COPY('look'),
    select('0:4', '0:5', '0:6', '0:7', '0:8'),
    propsSnapshotOp('look')
  ],
  // Snapshot: a text's look onto another text: mixed style-run fields stay, the rest replace
  // the target's runs and bindings.
  [
    ...START,
    node('TEXT', P, {
      x: 0,
      y: 0,
      width: 120,
      height: 40,
      name: 'SrcT',
      text: 'Hello world',
      fontSize: 16,
      fontFamily: 'Inter',
      textAlignHorizontal: 'CENTER',
      styleRuns: [
        {
          start: 0,
          length: 5,
          style: {
            fontSize: 20,
            fills: [LOOK_FILL],
            fillStyleId: 'S:run',
            boundVariables: { fontSize: 'v-f', fontFamily: 'v-ff' },
            variableBindingScales: { fontSize: 2 }
          }
        }
      ],
      fillStyleId: 'S:src',
      textStyleId: 'S:srcT',
      boundVariables: { fontFamily: 'v-ff', fills: 'v-fill' }
    }),
    node('TEXT', P, {
      x: 200,
      y: 0,
      width: 120,
      height: 40,
      name: 'DstT',
      text: 'Target',
      fontSize: 10,
      fontFamily: 'Roboto',
      styleRuns: [
        {
          start: 0,
          length: 6,
          style: {
            fills: [OTHER_FILL],
            fillStyleId: 'S:dst',
            fontFamily: 'Mono',
            fontWeight: 500,
            textStyleId: 'S:dstT',
            boundVariables: { fontWeight: 'v-w', fontFamily: 'v-ff' },
            variableBindingScales: { fontWeight: 3, fontFamily: 2 }
          }
        }
      ],
      textStyleId: 'S:dstT',
      boundVariables: { fontWeight: 'v-w', textCase: 'v-case' }
    }),
    select('0:3'),
    COPY('look'),
    select('0:4'),
    propsSnapshotOp('look')
  ],
  // Snapshot: a frame onto a frame takes auto layout and grids, onto a rectangle it does not;
  // bindings keep the target's fields not replaced and bring the source's replaced ones.
  [
    ...START,
    rect(P, 0, 0),
    { op: 'createCollection', name: 'C' },
    { op: 'createVariable', name: 'w', type: 'FLOAT', collectionId: '0:4', value: 30 },
    frame(0, 100, 80, 60, {
      name: 'LayoutSrc',
      layoutMode: 'HORIZONTAL',
      itemSpacing: 8,
      paddingLeft: 3,
      layoutGrids: LOOK_GRIDS,
      itemReverseZIndex: true,
      gridStyleId: 'S:grid',
      boundVariables: { opacity: '0:6', layoutMode: '0:6' }
    }),
    frame(200, 100, 80, 60, { name: 'FrameDst', layoutMode: 'NONE' }),
    rect(P, 400, 0, {
      name: 'BoundDst',
      boundVariables: { width: '0:6', cornerRadius: '0:6', opacity: '0:6', 'fills/0/color': '0:6' }
    }),
    select('0:7'),
    COPY('look'),
    select('0:8', '0:9'),
    propsSnapshotOp('look')
  ],
  // Snapshot: image paint bytes named by the snapshot (already in this graph), onto a target.
  [
    ...START,
    rect(P, 0, 0, {
      name: 'PicSrc',
      fills: [
        { type: 'IMAGE', imageHash: 'pic1', imageScaleMode: 'FILL', color: BLACK, opacity: 1, visible: true }
      ]
    }),
    rect(P, 100, 0, { name: 'PicDst' }),
    select('0:3'),
    COPY('look'),
    select('0:4'),
    propsSnapshotOp('look')
  ],
  // Snapshot: no targets, a section source (no pastable look), two copied layers, a missing
  // snapshot, argument errors, no editor.
  [
    COPY(),
    propsSnapshotOp('look'),
    ...START,
    node('SECTION', P, { x: 0, y: 0, width: 60, height: 40, name: 'Sec' }),
    rect(P, 100, 0),
    select('0:3'),
    COPY('sec'),
    select('0:4'),
    propsSnapshotOp('sec'),
    select(),
    propsSnapshotOp('sec'),
    select('0:3', '0:4'),
    COPY('two'),
    select('0:4'),
    propsSnapshotOp('two'),
    propsSnapshotOp('missing'),
    { op: 'pastePropertiesSnapshot' },
    { op: 'pastePropertiesSnapshot', name: 1 },
    { op: 'pastePropertiesSnapshot', name: 'sec', then: 'later' }
  ],
  // Snapshot: `then` undo restores the targets; redo with an emptied redo stack changes nothing.
  [
    ...START,
    frame(0, 0, 100, 50, { name: 'Src', fills: [LOOK_FILL], cornerRadius: 8 }),
    rect(P, 200, 0, { name: 'Dst', fills: [OTHER_FILL] }),
    select('0:3'),
    COPY('look'),
    select('0:4'),
    propsSnapshotOp('look', { then: 'undo' })
  ],
  [
    ...START,
    frame(0, 0, 100, 50, { name: 'Src', fills: [LOOK_FILL], cornerRadius: 8 }),
    rect(P, 200, 0, { name: 'Dst' }),
    select('0:3'),
    COPY('look'),
    select('0:4'),
    { op: 'duplicateNode', id: '0:4', parentId: P, x: 300, y: 0 },
    UNDO,
    propsSnapshotOp('look', { then: 'redo' })
  ],
  // HTML Pairdraw: a frame's look onto a rectangle, a text and a frame, with links that resolve
  // (0:3 is a layer here) and links and variables that drop; a collection variable survives.
  [
    ...START,
    rect(P, 0, 0, { name: 'Existing' }),
    { op: 'createCollection', name: 'C' },
    { op: 'createVariable', name: 'w', type: 'FLOAT', collectionId: '0:4', value: 12 },
    rect(P, 100, 0, { name: 'R' }),
    textNode(P, 100, 100, 'T', { name: 'T' }),
    frame(300, 0, 80, 80, { name: 'F' }),
    select('0:7', '0:8', '0:9'),
    propsHTMLOp(lookFrameHTML)
  ],
  // HTML Pairdraw: a text's look onto a text, style runs and bindings included.
  [
    ...START,
    { op: 'createCollection', name: 'C' },
    { op: 'createVariable', name: 'v', type: 'FLOAT', collectionId: '0:3', value: 2 },
    node('TEXT', P, {
      x: 0,
      y: 0,
      width: 120,
      height: 40,
      name: 'DstT',
      text: 'Target',
      fontSize: 10,
      fontFamily: 'Roboto',
      styleRuns: [
        {
          start: 0,
          length: 6,
          style: {
            fills: [OTHER_FILL],
            fillStyleId: 'S:dst',
            fontFamily: 'Mono',
            fontWeight: 500,
            boundVariables: { fontWeight: 'v-w', fontFamily: '0:5' },
            variableBindingScales: { fontWeight: 3, fontFamily: 2 }
          }
        }
      ],
      boundVariables: { fontWeight: 'v-w', opacity: '0:5' }
    }),
    select('0:6'),
    propsHTMLOp(lookTextHTML)
  ],
  // HTML Pairdraw: an image paint copies its payload bytes into the document; a section source
  // and a two-layer payload paste nothing; malformed payloads paste nothing.
  [
    ...START,
    rect(P, 0, 0, { name: 'Target' }),
    select('0:3'),
    propsHTMLOp(lookImageHTML)
  ],
  [...START, rect(P, 0, 0), select('0:3'), propsHTMLOp(lookSectionHTML)],
  [...START, rect(P, 0, 0), select('0:3'), propsHTMLOp(lookManyHTML)],
  [...START, rect(P, 0, 0), select('0:3'), propsHTMLOp(lookTwoHTML)],
  // A multi-root Pairdraw payload is refused without trying a Figma payload beside it; an
  // unrecognized Pairdraw marker falls through to the Figma payload.
  [
    ...START,
    rect(P, 0, 0),
    select('0:3'),
    propsHTMLOp(lookManyHTML + clipboardHTML([DOC, PAGE, frameChange(2, 1, { cornerRadius: 3 })], []))
  ],
  [
    ...START,
    rect(P, 0, 0),
    select('0:3'),
    propsHTMLOp('<!--(pairdraw)!!!(/pairdraw)-->' + clipboardHTML([DOC, PAGE, frameChange(2, 1, { cornerRadius: 3 })], []))
  ],
  [...START, rect(P, 0, 0), select('0:3'), propsHTMLOp('<!--(pairdraw)!!!(/pairdraw)-->')],
  [...START, rect(P, 0, 0), select('0:3'), propsHTMLOp(rawPairdraw('not json'))],
  [
    ...START,
    rect(P, 0, 0),
    select('0:3'),
    propsHTMLOp(deflated({ format: 'pairdraw/v2', nodes: [] }))
  ],
  [
    ...START,
    rect(P, 0, 0),
    select('0:3'),
    propsHTMLOp(deflated(handPayload([handNode({ type: 'NOPE' })])))
  ],
  // HTML Figma: a frame's and a text's look onto targets, a STYLE_PROPERTIES payload (properties
  // paste it), a multi-root fragment (nothing), invalid base64 (a TypeError), and invalid
  // containers (nothing).
  [
    ...START,
    rect(P, 0, 0, { name: 'R' }),
    textNode(P, 100, 0, 'T', { name: 'T' }),
    frame(200, 0, 80, 80, { name: 'F' }),
    select('0:3', '0:4', '0:5'),
    propsHTMLOp(
      clipboardHTML(
        [
          DOC,
          PAGE,
          frameChange(2, 1, {
            cornerRadius: 7,
            strokeWeight: 2,
            strokeAlign: 'INSIDE',
            opacity: 0.4,
            fillPaints: [
              {
                type: 'SOLID',
                color: { r: 0.1, g: 0.8, b: 0.3, a: 1 },
                opacity: 1,
                visible: true
              }
            ],
            strokePaints: [
              {
                type: 'SOLID',
                color: { r: 0.9, g: 0.2, b: 0.1, a: 1 },
                opacity: 1,
                visible: true
              }
            ]
          })
        ],
        []
      )
    )
  ],
  [
    ...START,
    textNode(P, 0, 0, 'Target'),
    select('0:3'),
    propsHTMLOp(
      clipboardHTML(
        [
          DOC,
          PAGE,
          frameChange(2, 1, {
            type: 'TEXT',
            name: 'FigText',
            fontSize: 19,
            fontName: { family: 'Inter', style: 'Bold', postscript: '' },
            textData: {
              characters: 'Hi',
              lines: [
                {
                  lineType: 'PLAIN',
                  styleId: 0,
                  indentationLevel: 0,
                  sourceDirectionality: 'AUTO',
                  listStartOffset: 0,
                  isFirstLineOfList: false
                }
              ]
            },
            textAlignHorizontal: 'CENTER',
            textAlignVertical: 'CENTER',
            fillPaints: [
              {
                type: 'SOLID',
                color: { r: 0.3, g: 0.1, b: 0.8, a: 1 },
                opacity: 1,
                visible: true
              }
            ]
          })
        ],
        []
      )
    )
  ],
  [
    ...START,
    rect(P, 0, 0),
    select('0:3'),
    propsHTMLOp(clipboardHTML([DOC, PAGE, frameChange(2, 1, { cornerRadius: 4 })], [], 'STYLE_PROPERTIES'))
  ],
  [
    ...START,
    rect(P, 0, 0),
    select('0:3'),
    propsHTMLOp(clipboardHTML([DOC, PAGE, frameChange(2, 1), frameChange(3, 1)], []))
  ],
  [...START, rect(P, 0, 0), select('0:3'), propsHTMLOp(rawFigmaHTML('!!', '!!'))],
  [
    ...START,
    rect(P, 0, 0),
    select('0:3'),
    propsHTMLOp(rawFigmaHTML(b64('not json'), b64('x')))
  ],
  [
    ...START,
    rect(P, 0, 0),
    select('0:3'),
    propsHTMLOp(rawFigmaHTML(b64('{"fileKey":"k","pasteID":0,"dataType":"scene"}'), b64('fig-kiwi')))
  ],
  // HTML: argument errors, no editor, no targets (invalid HTML is not read), undo after a paste.
  [
    { op: 'pastePropertiesFromHTML', html: lookFrameHTML },
    ...START,
    { op: 'pastePropertiesFromHTML' },
    { op: 'pastePropertiesFromHTML', html: 5 },
    { op: 'pastePropertiesFromHTML', html: lookFrameHTML, then: 'later' },
    propsHTMLOp(rawFigmaHTML('!!', '!!')),
    ...END
  ],
  [
    ...START,
    frame(0, 0, 100, 50, { name: 'Src', fills: [LOOK_FILL], cornerRadius: 8 }),
    rect(P, 200, 0, { name: 'Dst', fills: [OTHER_FILL] }),
    select('0:4'),
    propsHTMLOp(lookFrameHTML, { then: 'undo' })
  ],
  [
    ...START,
    frame(0, 0, 100, 50, { name: 'Src', fills: [LOOK_FILL], cornerRadius: 8 }),
    rect(P, 200, 0, { name: 'Dst' }),
    select('0:4'),
    propsHTMLOp(lookFrameHTML)
  ],
  // Cross-document snapshot: existing style and collection match by name, the variable is
  // reused, the source takes the existing style's fills and its binding resolves.
  [
    ...START,
    node('RECTANGLE', P, {
      name: 'Style Fill',
      sharedStyleType: 'FILL',
      source: STYLE_SOURCE('S:fill'),
      fills: [LOOK_FILL]
    }),
    { op: 'createCollection', name: 'Brand' },
    { op: 'createVariable', name: 'w', type: 'FLOAT', collectionId: '0:4', value: 12 },
    node('RECTANGLE', P, {
      x: 0,
      y: 0,
      width: 20,
      height: 10,
      name: 'ForeignSrc',
      fills: [OTHER_FILL],
      fillStyleId: 'S:fill',
      opacity: 0.5,
      boundVariables: { opacity: '0:6' }
    }),
    rect(P, 100, 0, { name: 'Dst' }),
    select('0:7'),
    { op: 'captureClipboardSnapshot', as: 'look', foreign: true },
    select('0:8'),
    propsSnapshotOp('look')
  ],
  // Cross-document snapshot of a text: its node and run style links match existing styles, its
  // bound variable merges into the existing collection.
  [
    ...START,
    node('RECTANGLE', P, {
      name: 'Style Fill',
      sharedStyleType: 'FILL',
      source: STYLE_SOURCE('S:fill'),
      fills: [LOOK_FILL]
    }),
    node('TEXT', P, {
      name: 'Style Text',
      sharedStyleType: 'TEXT',
      source: STYLE_SOURCE('S:text'),
      fontFamily: 'Georgia',
      fontWeight: 700,
      italic: true,
      fontSize: 22
    }),
    { op: 'createCollection', name: 'Brand' },
    { op: 'createVariable', name: 'w', type: 'FLOAT', collectionId: '0:5', value: 12 },
    node('TEXT', P, {
      x: 0,
      y: 0,
      width: 120,
      height: 40,
      name: 'ForeignText',
      text: 'Hello',
      fontSize: 16,
      fontFamily: 'Inter',
      fills: [OTHER_FILL],
      fillStyleId: 'S:fill',
      styleRuns: [
        {
          start: 0,
          length: 5,
          style: {
            textStyleId: 'S:text',
            fontSize: 18,
            boundVariables: { fontSize: '0:7' },
            variableBindingScales: { fontSize: 2 }
          }
        }
      ],
      boundVariables: { fontFamily: '0:7' }
    }),
    node('TEXT', P, {
      x: 200,
      y: 0,
      width: 120,
      height: 40,
      name: 'DstText',
      text: 'Target',
      fontSize: 10,
      fontFamily: 'Roboto',
      styleRuns: [
        {
          start: 0,
          length: 6,
          style: {
            fills: [OTHER_FILL],
            fillStyleId: 'S:other',
            fontWeight: 500,
            textStyleId: 'S:otherT'
          }
        }
      ]
    }),
    select('0:8'),
    { op: 'captureClipboardSnapshot', as: 'look', foreign: true },
    select('0:9'),
    propsSnapshotOp('look')
  ],
  // Cross-document snapshot after its collection is removed: the existing style still matches,
  // and the collection, mode and variable are added with fresh ids and their bindings remapped.
  [
    ...START,
    node('RECTANGLE', P, {
      name: 'Style Fill',
      sharedStyleType: 'FILL',
      source: STYLE_SOURCE('S:fill'),
      fills: [LOOK_FILL]
    }),
    { op: 'createCollection', name: 'Brand' },
    { op: 'createVariable', name: 'w', type: 'FLOAT', collectionId: '0:4', value: 12 },
    node('RECTANGLE', P, {
      x: 0,
      y: 0,
      width: 20,
      height: 10,
      name: 'ForeignSrc',
      fills: [OTHER_FILL],
      fillStyleId: 'S:fill',
      opacity: 0.5,
      boundVariables: { opacity: '0:6' }
    }),
    rect(P, 100, 0, { name: 'Dst' }),
    select('0:7'),
    { op: 'captureClipboardSnapshot', as: 'look', foreign: true },
    { op: 'removeCollection', id: '0:4' },
    select('0:8'),
    propsSnapshotOp('look')
  ],
  // Cross-document snapshot into a collection that exists by name with a different variable of
  // the same name and type mismatch: the copied variable joins numbered as "w 2".
  [
    ...START,
    node('RECTANGLE', P, {
      name: 'Style Fill',
      sharedStyleType: 'FILL',
      source: STYLE_SOURCE('S:fill'),
      fills: [LOOK_FILL]
    }),
    { op: 'createCollection', name: 'Brand' },
    { op: 'createVariable', name: 'w', type: 'STRING', collectionId: '0:4', value: 'x' },
    { op: 'createVariable', name: 'w', type: 'FLOAT', collectionId: '0:4', value: 12 },
    node('RECTANGLE', P, {
      x: 0,
      y: 0,
      width: 20,
      height: 10,
      name: 'ForeignSrc',
      fills: [OTHER_FILL],
      fillStyleId: 'S:fill',
      opacity: 0.5,
      boundVariables: { opacity: '0:7' }
    }),
    rect(P, 100, 0, { name: 'Dst' }),
    select('0:8'),
    { op: 'captureClipboardSnapshot', as: 'look', foreign: true },
    select('0:9'),
    propsSnapshotOp('look')
  ]
]

const lines = [...HAND, ...CLIPBOARD, ...styledPastes, ...plainPastes, ...pageBacks, ...pageVars, ...figPastes, ...pairdrawPastes, ...WHEELS, ...THEMED, ...CANVAS_INPUT, ...generated(SEED), ...PROPERTY_PASTES, ...CANVAS_TOOLS, ...CANVAS_TWEEN].map((ops) =>
  JSON.stringify({ fn: 'runEditorE3Script', args: [JSON.stringify(ops)] })
)
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${lines.join('\n')}\n`)
