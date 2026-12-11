/**
 * Writes `e1b/inputs.jsonl` for the E1b driver (`../e1b.ts`): one
 * `{"fn":"runEditorE1bScript","args":[script]}` per line, in this order:
 *
 * 1. hand-written scripts, one or more per operation group, with every error path the driver and
 *    the editor reach;
 * 2. generated scripts (mulberry32, seed `SEED`): a page of frames, sections, groups and shapes,
 *    then random editor operations on random layers, each script ending with the editor's view,
 *    state and events.
 *
 * No script lays out an auto-layout parent (slice E2), binds a layer's visibility to a component
 * property (slice E4), or converts colours to another colour space. No scope operation runs after
 * `editorCreate` except the one hand-written case that checks a render under a layout scope. The
 * output is a pure function of this file: two runs write the same bytes.
 *
 * Usage: node --import=<tsx loader> --import=<?raw loader> --conditions=bun \
 *   rust/parity/core-engine/e1b/build-inputs.ts
 */
import { writeFileSync } from 'node:fs'
import { join } from 'node:path'

const SEED = 20261212
const GENERATED = 160
const GENERATED_LENGTH = 30

type Op = Record<string, unknown>

const P = '0:2'
const node = (type: string, parent: string, overrides: Op = {}): Op => ({ op: 'createNode', type, parent, overrides })
const frame = (x: number, y: number, w: number, h: number, extra: Op = {}): Op =>
  node('FRAME', P, { x, y, width: w, height: h, ...extra })
const rect = (parent: string, x: number, y: number, extra: Op = {}): Op =>
  node('RECTANGLE', parent, { x, y, width: 20, height: 10, ...extra })
const END: Op[] = [{ op: 'editorView' }, { op: 'editorEventLog' }, { op: 'editorState' }, { op: 'editorEvents' }]
const readOnly = {
  librarySource: {
    identity: { libraryId: 'lib', assetKey: 'k', revisionId: 'r' },
    readOnly: true,
    sourceNodeId: null
  }
}
const imageFill = (hash: string): Op => ({
  type: 'IMAGE',
  color: { r: 1, g: 1, b: 1, a: 1 },
  opacity: 1,
  visible: true,
  imageHash: hash,
  imageScaleMode: 'FILL'
})
const solid = { type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }
const shaderData = (shaders: Op[]): Op[] =>
  shaders.map((shader) => ({ pluginId: 'pairdraw', key: 'shader', value: JSON.stringify(shader) }))
const preset = (image: string, type = 'Swirl'): Op => ({
  image,
  preset: { components: [{ type, props: { speed: 2, colorA: '#ff0000' } }] }
})

const HAND: Op[][] = [
  // no editor, and every operation's argument errors
  [{ op: 'editorView' }, { op: 'setTool', tool: 'PEN' }, { op: 'maskSelected' }, { op: 'editorEventLog' }],
  [
    { op: 'editorCreate' },
    { op: 'setTool' },
    { op: 'setTool', tool: 'MAGIC' },
    { op: 'setTool', tool: 3 },
    { op: 'setMeasurementMode', mode: 'all' },
    { op: 'setReadOnly' },
    { op: 'setReadOnly', readOnly: 'yes' },
    { op: 'setReadOnly', readOnly: true, comments: 'x' },
    { op: 'setDocumentKind', kind: 'slides' },
    { op: 'setDocumentColorSpace', colorSpace: 'rec2020' },
    { op: 'setDocumentColorSpace', colorSpace: 'srgb', mode: 'blend' },
    { op: 'updateEnabledLibraries', set: 'x' },
    { op: 'updateEnabledLibraries', set: [1] },
    { op: 'updateEnabledLibraries', set: [[]] },
    { op: 'updateEnabledLibraries', set: [null] },
    { op: 'updateEnabledLibraries', set: [{ libraryId: 'a', revisionId: 'r' }] },
    { op: 'updateEnabledLibraries', set: [{ libraryId: 1, revisionId: 'r', enabled: true }] },
    { op: 'updateEnabledLibraries', delete: 'x' },
    { op: 'setNavigationPhase', phase: 'fly' },
    { op: 'setNavigationPhase', phase: 'pan', inputAt: 'now' },
    { op: 'selectAtPoint', x: 1 },
    { op: 'selectAtPoint', y: 1 },
    { op: 'hitTestAtPoint', x: 1, y: 2, deep: 'x' },
    { op: 'hitTestAtPoint', x: 1, y: 2, deep: true },
    { op: 'hitTestAtPoint', x: 1 },
    { op: 'setMarquee', x: 1, y: 2, width: 3 },
    { op: 'setMarquee', x: 'a' },
    { op: 'setLayoutInsertIndicator', parentId: P, index: 0, x: 0, y: 0, length: 1, direction: 'UP' },
    { op: 'setLayoutInsertIndicator', parentId: 3 },
    { op: 'setLayoutInsertIndicator', parentId: P, index: 'x' },
    { op: 'setAutoLayoutHover', nodeId: P, kind: 'margin' },
    { op: 'setAutoLayoutHover', nodeId: P, kind: 'frame', axis: 'z' },
    { op: 'setAutoLayoutHover', nodeId: P, kind: 'frame', index: 'x' },
    { op: 'setAutoLayoutHover', nodeId: P, kind: 'frame', side: 'middle' },
    { op: 'setAutoLayoutHover', nodeId: 4 },
    { op: 'setTransforming' },
    { op: 'setTransforming', transforming: 1 },
    { op: 'setHoveredNode', id: 5 },
    { op: 'setDropTarget', id: [] },
    { op: 'presentSlide' },
    { op: 'setPresentationScale', scale: 'half' },
    { op: 'scrollPresentation', dx: 1 },
    { op: 'startPresentation', slideId: 2 },
    { op: 'startShaderMode', nodeId: 5 },
    { op: 'startShaderMode', image: false },
    { op: 'setNodeVisibility', id: P },
    { op: 'setNodeVisibility', visible: true },
    { op: 'toggleNodeVisibility' },
    { op: 'moveToPage' },
    { op: 'moveToPage', pageId: 1 },
    { op: 'setViewport', panX: 1, panY: 2 },
    { op: 'enterContainerOf' },
    { op: 'editorGetNode' },
    { op: 'editorGetChildren', id: 1 },
    { op: 'editorGetPages', includeInternal: 'x' },
    ...END
  ],
  // render requests and navigation
  [
    { op: 'editorCreate' },
    { op: 'requestRender' },
    { op: 'requestRefresh' },
    { op: 'requestRepaint' },
    { op: 'textSelectionChanged' },
    { op: 'editorView' },
    { op: 'setNavigationPhase', phase: 'pan', inputAt: 100 },
    { op: 'setNavigationPhase', phase: 'pan', inputAt: 100 },
    { op: 'setNavigationPhase', phase: 'zoom', inputAt: 0 },
    { op: 'setNavigationPhase', phase: 'momentum' },
    { op: 'setNavigationPhase', phase: 'settling', inputAt: 250.5 },
    { op: 'setNavigationPhase', phase: 'idle' },
    { op: 'setNavigationPhase', phase: 'zoom', inputAt: -3 },
    { op: 'setNavigationPhase', phase: 'idle', inputAt: 1e21 },
    ...END
  ],
  // graph events ask for renders, also under a layout scope
  [
    { op: 'editorCreate' },
    rect(P, 0, 0),
    { op: 'updateNode', id: '0:3', changes: { x: 5 } },
    { op: 'editorView' },
    { op: 'withLayoutMutations', ops: [{ op: 'updateNode', id: '0:3', changes: { x: 6 } }] },
    { op: 'editorView' },
    { op: 'deleteNode', id: '0:3' },
    ...END
  ],
  // overlays
  [
    { op: 'editorCreate' },
    rect(P, 0, 0),
    { op: 'setMarquee', x: 1, y: 2, width: 3, height: 4 },
    { op: 'setMarquee' },
    { op: 'setMarquee', x: -1.5, y: 0, width: 0, height: 1e-7 },
    { op: 'setHoveredNode', id: '0:3' },
    { op: 'setHoveredNode', id: '0:3' },
    { op: 'setCodeFocusNode', id: 'missing' },
    { op: 'setRenamingLabel', id: '0:3' },
    { op: 'setDropTarget', id: '0:3' },
    { op: 'setDropTarget', id: null },
    { op: 'setDropTarget' },
    { op: 'setTransforming', transforming: true },
    { op: 'setTransforming', transforming: true },
    { op: 'setMeasurementMode', mode: 'deep' },
    { op: 'setMeasurementMode', mode: 'deep' },
    { op: 'setLayoutInsertIndicator', parentId: P, index: 1, x: 2, y: 3, length: 40, direction: 'VERTICAL' },
    { op: 'setLayoutInsertIndicator', parentId: P, index: 1, x: 2, y: 3, length: 40, direction: 'VERTICAL' },
    { op: 'setAutoLayoutHover', nodeId: '0:3', kind: 'padding', side: 'left', index: 2, axis: 'counter' },
    { op: 'setAutoLayoutHover', nodeId: '0:3', kind: 'padding', side: 'left', index: 2, axis: 'counter' },
    { op: 'setAutoLayoutHover', nodeId: '0:3', kind: 'padding', side: 'left', index: 3 },
    { op: 'setAutoLayoutHover', nodeId: '0:3', kind: 'frame' },
    { op: 'setLayoutSpacingPreview', id: '0:3' },
    { op: 'editorView' },
    { op: 'setAutoLayoutHover' },
    { op: 'setAutoLayoutHover' },
    { op: 'setLayoutInsertIndicator' },
    { op: 'setLayoutInsertIndicator' },
    { op: 'select', ids: ['0:3'] },
    { op: 'setLayoutSpacingPreview', id: '0:3' },
    { op: 'setMeasurementMode', mode: 'shallow' },
    { op: 'editorView' },
    { op: 'select', ids: ['missing'] },
    { op: 'editorView' },
    { op: 'select', ids: ['0:3'] },
    { op: 'setLayoutSpacingPreview', id: '0:3' },
    { op: 'setTool', tool: 'RECTANGLE' },
    ...END
  ],
  // tools and document kinds
  [
    { op: 'editorCreate' },
    { op: 'setTool', tool: 'FRAME' },
    { op: 'setTool', tool: 'FRAME' },
    { op: 'setTool', tool: 'STICKY' },
    { op: 'setTool', tool: 'PEN' },
    { op: 'setDocumentKind', kind: 'board' },
    { op: 'editorView' },
    { op: 'setTool', tool: 'PEN' },
    { op: 'setTool', tool: 'CONNECTOR' },
    { op: 'setDocumentKind', kind: 'board' },
    { op: 'setDocumentKind', kind: 'design' },
    { op: 'setTool', tool: 'EYEDROPPER' },
    { op: 'setTool', tool: 'SCALE' },
    { op: 'setTool', tool: 'SELECT' },
    ...END
  ],
  // read-only
  [
    { op: 'editorCreate' },
    rect(P, 0, 0),
    rect(P, 30, 0),
    { op: 'setTool', tool: 'PEN' },
    { op: 'select', ids: ['0:3', '0:4'] },
    { op: 'setReadOnly', readOnly: false },
    { op: 'setReadOnly', readOnly: true },
    { op: 'editorView' },
    { op: 'setReadOnly', readOnly: true },
    { op: 'groupSelected' },
    { op: 'maskSelected' },
    { op: 'toggleVisibility' },
    { op: 'setNodeVisibility', id: '0:3', visible: false },
    { op: 'setNodeVisibility', id: '0:3' },
    { op: 'moveToPage', pageId: P },
    { op: 'undoAction' },
    { op: 'renameNode', id: '0:3', name: 'x' },
    { op: 'setDocumentKind', kind: 'board' },
    { op: 'setDocumentColorSpace', colorSpace: 'display-p3' },
    { op: 'updateEnabledLibraries', set: [] },
    { op: 'setTool', tool: 'COMMENT' },
    { op: 'setTool', tool: 'HAND' },
    { op: 'selectAll' },
    { op: 'selectParent' },
    { op: 'setHoveredNode', id: '0:3' },
    { op: 'startPlay' },
    { op: 'editorView' },
    { op: 'setReadOnly', readOnly: true, comments: true },
    { op: 'setTool', tool: 'COMMENT' },
    { op: 'editorView' },
    { op: 'setReadOnly', readOnly: true, comments: false },
    { op: 'setReadOnly', readOnly: false, comments: true },
    { op: 'groupSelected' },
    ...END
  ],
  [
    { op: 'editorCreate' },
    { op: 'setDocumentKind', kind: 'board' },
    { op: 'setTool', tool: 'STICKY' },
    { op: 'setReadOnly', readOnly: true, comments: true },
    { op: 'setReadOnly', readOnly: false },
    { op: 'setTool', tool: 'PENCIL' },
    { op: 'setDocumentKind', kind: 'design' },
    { op: 'setTool', tool: 'PENCIL' },
    { op: 'setReadOnly', readOnly: true },
    ...END
  ],
  // document settings
  [
    { op: 'editorCreate' },
    { op: 'refreshDocumentSettings' },
    { op: 'setDocumentColorSpace', colorSpace: 'display-p3' },
    { op: 'setDocumentColorSpace', colorSpace: 'display-p3', mode: 'convert' },
    { op: 'setDocumentColorSpace', colorSpace: 'srgb', mode: 'assign' },
    { op: 'setDocumentColorSpace', colorSpace: 'srgb' },
    { op: 'updateEnabledLibraries', set: [{ libraryId: 'b', revisionId: 'r1', enabled: true }] },
    { op: 'updateEnabledLibraries', set: [{ libraryId: 'b', revisionId: 'r1', enabled: true }] },
    {
      op: 'updateEnabledLibraries',
      set: [
        { libraryId: 'a', revisionId: 'r2', enabled: false, extra: 1 },
        { libraryId: 'b', revisionId: 'r1', enabled: true }
      ]
    },
    { op: 'editorView' },
    { op: 'updateEnabledLibraries', delete: ['b'], set: [{ libraryId: 'b', revisionId: 'r1', enabled: true }] },
    { op: 'updateEnabledLibraries', delete: ['a', 'missing'] },
    { op: 'updateEnabledLibraries', delete: ['missing'] },
    { op: 'updateEnabledLibraries', set: [{ libraryId: 'b', revisionId: 'r3', enabled: true }] },
    { op: 'refreshDocumentSettings' },
    ...END
  ],
  // the preview
  [
    { op: 'editorCreate' },
    { op: 'stopPlay' },
    { op: 'resetPlay' },
    { op: 'leaveCanvasView' },
    { op: 'setViewport', panX: 30, panY: -20, zoom: 2 },
    { op: 'setHoveredNode', id: P },
    { op: 'startPlay' },
    { op: 'startPlay' },
    { op: 'resetPlay' },
    { op: 'resetPlay' },
    { op: 'setViewport', panX: 0, panY: 0, zoom: 1 },
    { op: 'editorView' },
    { op: 'togglePlay' },
    { op: 'togglePlay' },
    { op: 'setViewport', panX: 5, panY: 5, zoom: 0.01 },
    { op: 'leaveCanvasView' },
    { op: 'leaveCanvasView' },
    { op: 'startPlay' },
    { op: 'setViewport', panX: 1, panY: 1, zoom: 1000 },
    { op: 'stopPlay' },
    ...END
  ],
  // presentations
  [
    { op: 'editorCreate' },
    { op: 'getSlides' },
    { op: 'startPresentation' },
    { op: 'getPresentation' },
    { op: 'presentNextSlide' },
    { op: 'presentSlide', slideId: P },
    frame(0, 0, 400, 300),
    node('SECTION', P, { x: 500, y: 0, width: 900, height: 900 }),
    node('FRAME', '0:4', { x: 10, y: 10, width: 1600, height: 1200 }),
    node('COMPONENT', '0:4', { x: 20, y: 600, width: 200, height: 100 }),
    frame(0, 1000, 100, 100, { visible: false }),
    rect(P, 0, 2000),
    node('GROUP', P, {}),
    node('INSTANCE', P, { x: 3000, y: 0, width: 50, height: 50 }),
    rect('0:3', 5, 5),
    { op: 'getSlides' },
    { op: 'select', ids: ['0:11'] },
    { op: 'setViewport', panX: 10, panY: 20, zoom: 0.5 },
    { op: 'startPresentation' },
    { op: 'getPresentation' },
    { op: 'editorView' },
    { op: 'presentPreviousSlide' },
    { op: 'presentNextSlide' },
    { op: 'getPresentation' },
    { op: 'setPresentationScale', scale: 'actual' },
    { op: 'setPresentationScale', scale: 'actual' },
    { op: 'getPresentation' },
    { op: 'scrollPresentation', dx: 300, dy: 200 },
    { op: 'scrollPresentation', dx: 0.1, dy: 0.1 },
    { op: 'scrollPresentation', dx: 5000, dy: -5000 },
    { op: 'fitPresentation' },
    { op: 'editorView' },
    { op: 'presentNextSlide' },
    { op: 'presentNextSlide' },
    { op: 'presentNextSlide' },
    { op: 'scrollPresentation', dx: 10, dy: 10 },
    { op: 'setPresentationScale', scale: 'fit' },
    { op: 'fitPresentation' },
    { op: 'presentSlide', slideId: '0:7' },
    { op: 'presentSlide', slideId: '0:3' },
    { op: 'startPresentation', slideId: '0:6' },
    { op: 'startPresentation', slideId: 'missing' },
    { op: 'getPresentation' },
    { op: 'deleteNode', id: '0:3' },
    { op: 'getPresentation' },
    { op: 'presentNextSlide' },
    { op: 'getPresentation' },
    { op: 'togglePresentation' },
    { op: 'togglePresentation' },
    { op: 'startPlay' },
    { op: 'startPresentation' },
    { op: 'leaveCanvasView' },
    { op: 'stopPresentation' },
    { op: 'setPresentationScale', scale: 'actual' },
    { op: 'scrollPresentation', dx: 1, dy: 1 },
    { op: 'fitPresentation' },
    ...END
  ],
  [
    { op: 'editorCreate' },
    frame(0, 0, 0, 0),
    frame(10, 10, 300, 300),
    { op: 'startPresentation' },
    { op: 'getPresentation' },
    { op: 'presentNextSlide' },
    { op: 'setPresentationScale', scale: 'actual' },
    { op: 'presentPreviousSlide' },
    { op: 'scrollPresentation', dx: 100, dy: 100 },
    { op: 'addPage', name: 'Two' },
    { op: 'presentSlide', slideId: '0:4' },
    ...END
  ],
  // Shader Mode
  [
    { op: 'editorCreate' },
    { op: 'canStartShaderMode' },
    { op: 'startShaderMode' },
    { op: 'getShaderMode' },
    { op: 'toggleShaderMode' },
    rect(P, 0, 0, {
      name: 'Shaded',
      fills: [solid, imageFill('img1'), imageFill('img2')],
      strokes: [{ ...imageFill('img3'), align: 'CENTER', weight: 1 }],
      pluginData: shaderData([
        preset('img1'),
        { image: 'img2', source: 'void main() {}' },
        preset('img3', 'Glow'),
        preset('img9')
      ])
    }),
    rect(P, 40, 0, { fills: [imageFill('img4')] }),
    rect(P, 80, 0, {
      strokes: [{ ...imageFill('img5'), align: 'CENTER', weight: 1 }],
      pluginData: shaderData([{ image: 'img5', preset: { components: [] } }, preset('img5', 'Late')])
    }),
    { op: 'select', ids: ['0:4', '0:3'] },
    { op: 'canStartShaderMode' },
    { op: 'startShaderMode', image: 'img2' },
    { op: 'startShaderMode', image: 'img3' },
    { op: 'getShaderMode' },
    { op: 'editorView' },
    { op: 'startShaderMode', nodeId: '0:3' },
    { op: 'getShaderMode' },
    { op: 'startShaderMode', nodeId: '0:5' },
    { op: 'startShaderMode', nodeId: 'missing' },
    { op: 'startShaderMode', nodeId: '', image: 'img1' },
    { op: 'getShaderMode' },
    { op: 'toggleShaderMode' },
    { op: 'getShaderMode' },
    { op: 'toggleShaderMode' },
    { op: 'updateNode', id: '0:3', changes: { fills: [solid] } },
    { op: 'getShaderMode' },
    { op: 'leaveCanvasView' },
    { op: 'stopShaderMode' },
    { op: 'select', ids: ['0:4'] },
    { op: 'canStartShaderMode' },
    { op: 'toggleShaderMode' },
    ...END
  ],
  // tree navigation
  [
    { op: 'editorCreate' },
    { op: 'selectChildren' },
    { op: 'selectParent' },
    { op: 'selectNextSibling' },
    frame(0, 0, 200, 200),
    node('GROUP', '0:3', {}),
    rect('0:4', 0, 0),
    rect('0:4', 30, 0),
    rect('0:3', 60, 60),
    node('STICKY', P, { x: 400, y: 0, width: 100, height: 100 }),
    node('TEXT', '0:8', { text: 'note' }),
    frame(600, 0, 50, 50),
    { op: 'select', ids: ['0:3'] },
    { op: 'selectChildren' },
    { op: 'getSelectedNodes' },
    { op: 'selectChildren' },
    { op: 'getSelectedNodes' },
    { op: 'selectNextSibling' },
    { op: 'selectNextSibling' },
    { op: 'selectPreviousSibling' },
    { op: 'getSelectedNode' },
    { op: 'selectParent' },
    { op: 'getSelectedNodes' },
    { op: 'selectParent' },
    { op: 'selectParent' },
    { op: 'getSelectedNodes' },
    { op: 'select', ids: ['0:8', '0:7', '0:10'] },
    { op: 'selectChildren' },
    { op: 'getSelectedNodes' },
    { op: 'select', ids: ['0:9'] },
    { op: 'selectNextSibling' },
    { op: 'selectParent' },
    { op: 'getSelectedNodes' },
    { op: 'select', ids: ['0:10', '0:5', '0:3'] },
    { op: 'selectPreviousSibling' },
    { op: 'getSelectedNodes' },
    { op: 'selectChildren' },
    ...END
  ],
  // containers
  [
    { op: 'editorCreate' },
    frame(0, 0, 200, 200),
    node('GROUP', '0:3', {}),
    rect('0:4', 0, 0),
    node('SECTION', P, { x: 300, y: 0, width: 200, height: 200 }),
    rect('0:6', 310, 10),
    { op: 'enterContainerOf', id: '0:5' },
    { op: 'editorState' },
    { op: 'exitContainer' },
    { op: 'editorState' },
    { op: 'exitContainer' },
    { op: 'editorState' },
    { op: 'exitContainer' },
    { op: 'enterContainerOf', id: '0:4' },
    { op: 'editorState' },
    { op: 'enterContainerOf', id: '0:7' },
    { op: 'editorState' },
    { op: 'enterContainerOf', id: '0:3' },
    { op: 'editorState' },
    { op: 'enterContainerOf', id: 'missing' },
    { op: 'enterContainerOf', id: '0:5' },
    { op: 'exitContainers' },
    { op: 'editorState' },
    { op: 'enterContainerOf', id: '0:5' },
    { op: 'deleteNode', id: '0:4' },
    { op: 'validateEnteredContainer' },
    { op: 'editorState' },
    { op: 'enterContainer', id: '0:3' },
    { op: 'validateEnteredContainer' },
    { op: 'editorState' },
    ...END
  ],
  // selecting at a point
  [
    { op: 'editorCreate' },
    frame(0, 0, 200, 200),
    rect('0:3', 10, 10),
    node('SECTION', P, { x: 300, y: 0, width: 200, height: 200 }),
    frame(320, 20, 50, 50),
    frame(1000, 1000, 100, 100, { rotation: 45 }),
    { op: 'selectAtPoint', x: 100, y: 100 },
    { op: 'getSelectedNodes' },
    { op: 'selectAtPoint', x: 100, y: 100 },
    { op: 'selectAtPoint', x: 330, y: 30 },
    { op: 'getSelectedNodes' },
    { op: 'selectAtPoint', x: 450, y: 150 },
    { op: 'getSelectedNodes' },
    { op: 'selectAtPoint', x: -10, y: -10 },
    { op: 'getSelectedNodes' },
    { op: 'selectAtPoint', x: 1050, y: 1050 },
    { op: 'getSelectedNodes' },
    { op: 'enterContainer', id: '0:5' },
    { op: 'selectAtPoint', x: 330, y: 30 },
    { op: 'getSelectedNodes' },
    { op: 'selectAtPoint', x: 100, y: 100 },
    { op: 'getSelectedNodes' },
    { op: 'hitTestAtPoint', x: 15, y: 15 },
    ...END
  ],
  // masks
  [
    { op: 'editorCreate' },
    { op: 'maskSelected' },
    rect(P, 0, 0),
    rect(P, 10, 10),
    rect(P, 20, 20),
    frame(100, 0, 50, 50),
    rect('0:6', 0, 0),
    { op: 'select', ids: ['0:3'] },
    { op: 'maskSelected' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'maskSelected' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'select', ids: ['0:5', '0:4'] },
    { op: 'maskSelected' },
    { op: 'editorGetNode', id: '0:8' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'editorState' },
    { op: 'undoAction' },
    { op: 'editorState' },
    { op: 'redoAction' },
    { op: 'select', ids: ['0:8', '0:7'] },
    { op: 'maskSelected' },
    { op: 'select', ids: ['0:3', '0:8'] },
    { op: 'maskSelected' },
    { op: 'editorGetChildren', id: P },
    { op: 'select', ids: ['0:4', '0:5'] },
    { op: 'maskSelected' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    ...END
  ],
  // visibility
  [
    { op: 'editorCreate' },
    rect(P, 0, 0),
    rect(P, 100, 100),
    { op: 'select', ids: ['0:3', '0:4'] },
    { op: 'groupSelected' },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'setNodeVisibility', id: '0:4', visible: false },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'setNodeVisibility', id: '0:4', visible: false },
    { op: 'toggleNodeVisibility', id: '0:4' },
    { op: 'toggleNodeVisibility', id: 'missing' },
    { op: 'setNodeVisibility', id: 'missing', visible: true },
    { op: 'undoAction' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'redoAction' },
    { op: 'select', ids: ['0:3', 'missing', '0:4'] },
    { op: 'toggleVisibility' },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'clearSelection' },
    { op: 'toggleVisibility' },
    { op: 'setNodeVisibility', id: P, visible: false },
    ...END
  ],
  [
    { op: 'editorCreate' },
    node('COMPONENT', P, { width: 100, height: 100 }),
    rect('0:3', 0, 0),
    rect('0:3', 50, 50),
    { op: 'createInstance', componentId: '0:3', parent: P },
    { op: 'editorGetChildren', id: '0:6' },
    { op: 'setNodeVisibility', id: '0:7', visible: false },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'toggleNodeVisibility', id: '0:8' },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'setNodeVisibility', id: '0:6', visible: false },
    { op: 'editorGetNode', id: '0:6' },
    { op: 'undoAction' },
    node('FRAME', P, readOnly),
    rect('0:9', 0, 0),
    { op: 'setNodeVisibility', id: '0:10', visible: false },
    { op: 'toggleNodeVisibility', id: '0:9' },
    { op: 'select', ids: ['0:7', '0:10'] },
    { op: 'toggleVisibility' },
    ...END
  ],
  // moving to another page
  [
    { op: 'editorCreate' },
    { op: 'addPage', name: 'Two' },
    rect(P, 0, 0, { rotation: 30 }),
    rect(P, 100, 100),
    rect(P, 200, 0),
    { op: 'select', ids: ['0:5', '0:6'] },
    { op: 'groupSelected' },
    { op: 'select', ids: ['0:6', '0:4', 'missing', '0:7'] },
    { op: 'moveToPage', pageId: '0:5' },
    { op: 'moveToPage', pageId: 'missing' },
    { op: 'moveToPage', pageId: '0:3' },
    { op: 'editorState' },
    { op: 'editorGetChildren', id: '0:3' },
    { op: 'editorGetChildren', id: P },
    { op: 'editorGetNode', id: '0:7' },
    { op: 'undoAction' },
    { op: 'editorState' },
    { op: 'editorGetChildren', id: P },
    { op: 'editorGetNode', id: '0:7' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'redoAction' },
    { op: 'editorGetChildren', id: P },
    { op: 'undoAction' },
    { op: 'select', ids: ['0:4'] },
    { op: 'moveToPage', pageId: P },
    { op: 'select', ids: ['0:5', '0:6'] },
    { op: 'moveToPage', pageId: '0:3' },
    { op: 'editorGetNode', id: '0:7' },
    { op: 'editorGetChildren', id: P },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:7' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'redoAction' },
    { op: 'editorGetPages' },
    { op: 'editorGetPages', includeInternal: true },
    ...END
  ],
  // interaction commits that need no layout
  [
    { op: 'editorCreate' },
    { op: 'commitMove', originals: 'x' },
    { op: 'commitMove', originals: [{ id: P, x: 1 }] },
    { op: 'commitMove', originals: [[P, 1, 2]] },
    { op: 'commitMove', originals: [null] },
    { op: 'commitRotation', id: P },
    { op: 'commitRotation', rotation: 3 },
    rect(P, 0, 0, { rotation: 10 }),
    rect(P, 50, 50),
    node('FRAME', P, readOnly),
    { op: 'updateNode', id: '0:3', changes: { x: 30, y: 40 } },
    { op: 'updateNode', id: '0:4', changes: { x: 70 } },
    {
      op: 'commitMove',
      originals: [
        { id: '0:3', x: 0, y: 0 },
        { id: 'missing', x: 9, y: 9 },
        { id: '0:4', x: 50, y: 50 },
        { id: '0:3', x: -1, y: -2 }
      ]
    },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'redoAction' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'commitMove' },
    { op: 'commitMove', originals: [{ id: '0:5', x: 0, y: 0 }] },
    { op: 'updateNode', id: '0:3', changes: { rotation: 45 } },
    { op: 'commitRotation', id: '0:3', rotation: 10 },
    { op: 'commitRotation', id: 'missing', rotation: 10 },
    { op: 'commitRotation', id: '0:5', rotation: 10 },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'redoAction' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'setReadOnly', readOnly: true },
    { op: 'commitRotation', id: '0:3', rotation: 1 },
    { op: 'commitMove', originals: 3 },
    ...END
  ],
  [
    { op: 'editorCreate' },
    { op: 'addPage', name: 'Two' },
    node('FRAME', P, readOnly),
    rect('0:4', 0, 0),
    { op: 'select', ids: ['0:5'] },
    { op: 'moveToPage', pageId: '0:3' },
    { op: 'select', ids: ['0:4'] },
    { op: 'moveToPage', pageId: '0:3' },
    { op: 'editorGetChildren', id: '0:3' },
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

const TOOLS = ['SELECT', 'FRAME', 'PEN', 'PENCIL', 'STICKY', 'HAND', 'COMMENT', 'ZOOM', 'TEXT', 'CONNECTOR']

function generated(seed: number): Op[][] {
  const random = mulberry32(seed)
  const pick = <T>(list: readonly T[]): T => list[Math.floor(random() * list.length)]
  const coord = () => Math.round(random() * 400 - 100)
  const scripts: Op[][] = []
  for (let n = 0; n < GENERATED; n++) {
    let next = 2
    const ids: string[] = []
    const containers: string[] = [P]
    const pages: string[] = [P]
    const ops: Op[] = []
    if (random() < 0.3) {
      ops.push({ op: 'addPage', name: 'Page' })
      pages.push(`0:${++next}`)
    }
    ops.push({ op: 'editorCreate' })
    const make = (type: string, parent: string) => {
      ops.push(
        node(type, parent, {
          x: coord(),
          y: coord(),
          width: 1 + Math.round(random() * 120),
          height: 1 + Math.round(random() * 120),
          ...(random() < 0.15 ? { rotation: Math.round(random() * 360) } : {}),
          ...(random() < 0.1 ? { visible: false } : {}),
          ...(random() < 0.1 ? { locked: true } : {}),
          ...(random() < 0.1 ? { isMask: true } : {}),
          ...(random() < 0.15 ? { fills: [imageFill('g1')], pluginData: shaderData([preset('g1')]) } : {})
        })
      )
      const id = `0:${++next}`
      ids.push(id)
      if (type !== 'RECTANGLE' && type !== 'ELLIPSE') containers.push(id)
    }
    const count = 3 + Math.floor(random() * 7)
    for (let i = 0; i < count; i++)
      make(pick(['RECTANGLE', 'ELLIPSE', 'FRAME', 'FRAME', 'GROUP', 'SECTION']), pick(containers))
    const anyId = () => (random() < 0.08 ? 'missing' : pick([...ids, ...containers]))
    const some = () => Array.from({ length: Math.floor(random() * 4) }, anyId)
    for (let i = 0; i < GENERATED_LENGTH; i++) {
      const r = random()
      if (r < 0.12) ops.push({ op: 'select', ids: some(), ...(random() < 0.3 ? { additive: true } : {}) })
      else if (r < 0.2)
        ops.push({ op: pick(['selectChildren', 'selectParent', 'selectNextSibling', 'selectPreviousSibling']) })
      else if (r < 0.24) ops.push({ op: 'selectAtPoint', x: coord(), y: coord() })
      else if (r < 0.28) ops.push({ op: pick(['enterContainerOf', 'enterContainer']), id: anyId() })
      else if (r < 0.31) ops.push({ op: pick(['exitContainer', 'exitContainers', 'validateEnteredContainer']) })
      else if (r < 0.36) ops.push({ op: 'maskSelected' })
      else if (r < 0.42)
        ops.push(
          random() < 0.5
            ? { op: 'setNodeVisibility', id: anyId(), visible: random() < 0.5 }
            : { op: pick(['toggleNodeVisibility']), id: anyId() }
        )
      else if (r < 0.45) ops.push({ op: 'toggleVisibility' })
      else if (r < 0.49) ops.push({ op: 'moveToPage', pageId: random() < 0.15 ? anyId() : pick(pages) })
      else if (r < 0.53) ops.push({ op: pick(['groupSelected', 'frameSelection', 'ungroupSelected']) })
      else if (r < 0.57) ops.push({ op: 'setTool', tool: pick(TOOLS) })
      else if (r < 0.6)
        ops.push({ op: 'setReadOnly', readOnly: random() < 0.5, ...(random() < 0.5 ? { comments: random() < 0.5 } : {}) })
      else if (r < 0.62) ops.push({ op: 'setDocumentKind', kind: pick(['design', 'board']) })
      else if (r < 0.66)
        ops.push({
          op: pick([
            'startPlay',
            'stopPlay',
            'togglePlay',
            'resetPlay',
            'leaveCanvasView',
            'startPresentation',
            'stopPresentation',
            'togglePresentation',
            'presentNextSlide',
            'presentPreviousSlide',
            'fitPresentation',
            'getPresentation',
            'getSlides'
          ])
        })
      else if (r < 0.68) ops.push({ op: 'setPresentationScale', scale: pick(['fit', 'actual']) })
      else if (r < 0.7) ops.push({ op: 'scrollPresentation', dx: coord(), dy: coord() })
      else if (r < 0.72) ops.push({ op: 'presentSlide', slideId: anyId() })
      else if (r < 0.74)
        ops.push({ op: pick(['canStartShaderMode', 'startShaderMode', 'stopShaderMode', 'toggleShaderMode', 'getShaderMode']) })
      else if (r < 0.76)
        ops.push({ op: 'setViewport', panX: coord(), panY: coord(), zoom: pick([0.25, 0.5, 1, 2, 3]) })
      else if (r < 0.79)
        ops.push({ op: pick(['setHoveredNode', 'setDropTarget', 'setLayoutSpacingPreview']), id: random() < 0.3 ? null : anyId() })
      else if (r < 0.81) ops.push({ op: 'setMeasurementMode', mode: pick(['off', 'shallow', 'deep']) })
      else if (r < 0.83) ops.push({ op: pick(['requestRender', 'requestRefresh', 'requestRepaint', 'textSelectionChanged']) })
      else if (r < 0.85) ops.push({ op: 'setNavigationPhase', phase: pick(['idle', 'pan', 'zoom', 'momentum', 'settling']), inputAt: Math.round(random() * 3) * 50 })
      else if (r < 0.87)
        ops.push(
          random() < 0.5
            ? { op: 'commitMove', originals: some().map((id) => ({ id, x: coord(), y: coord() })) }
            : { op: 'commitRotation', id: anyId(), rotation: Math.round(random() * 360) }
        )
      else if (r < 0.92) ops.push({ op: 'undoAction' })
      else if (r < 0.96) ops.push({ op: 'redoAction' })
      else ops.push({ op: 'editorView' })
    }
    ops.push(...END)
    scripts.push(ops)
  }
  return scripts
}

// --- Lane W: `setDocumentColorSpace(space, 'convert')` (color-space.ts:76-:95) rewrites every
// layer's colours through OkHCL: solid, gradient and mesh fills, strokes, effects (not shaders),
// and style run fills; `assign` only names the space. The space is the graph's own field.
const W_RGB = (r: number, g: number, b: number, a = 1): Op => ({ r, g, b, a })
const W_PAINTS: Op = {
  fills: [
    { type: 'SOLID', color: W_RGB(1, 0.2, 0.1), opacity: 0.8, visible: true },
    { type: 'GRADIENT_LINEAR', color: W_RGB(0, 0, 0), opacity: 1, visible: true, gradientStops: [{ position: 0, color: W_RGB(1, 0, 0) }, { position: 1, color: W_RGB(0, 0.5, 1, 0.5) }], gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 } },
    { type: 'MESH', color: W_RGB(0.5, 0.5, 0.5), opacity: 1, visible: true, meshColumns: 1, meshRows: 1, meshPoints: [{ position: { x: 0, y: 0 }, color: W_RGB(1, 0, 0) }, { position: { x: 1, y: 0 }, color: W_RGB(0, 1, 0) }, { position: { x: 0, y: 1 }, color: W_RGB(0, 0, 1) }, { position: { x: 1, y: 1 }, color: W_RGB(1, 1, 0) }] }
  ],
  strokes: [{ type: 'SOLID', color: W_RGB(0.1, 0.9, 0.3), opacity: 1, visible: true, weight: 2, align: 'INSIDE', dashPattern: [4, 2] }],
  effects: [
    { type: 'DROP_SHADOW', color: W_RGB(0, 0, 0, 0.25), offset: { x: 0, y: 4 }, radius: 8, spread: 1, visible: true },
    { type: 'INNER_SHADOW', color: W_RGB(0.9, 0.1, 0.5, 0.5), offset: { x: 1, y: 1 }, radius: 2, spread: 0, visible: true },
    { type: 'NOISE', color: W_RGB(1, 1, 1), visible: true, noise: { noiseType: 'DUOTONE', noiseSize: { x: 2, y: 2 }, density: 0.5, seed: 42 } },
    { type: 'NOISE', color: W_RGB(0.2, 0.3, 0.4), visible: true, noise: { noiseType: 'DUOTONE', noiseSize: { x: 3, y: 3 }, density: 0.7, secondaryColor: W_RGB(0, 1, 0) } },
    { type: 'TEXTURE', color: W_RGB(0, 0, 0), radius: 6, visible: true, texture: { noiseSize: { x: 4, y: 4 }, clipToShape: true, seed: 7 } }
  ]
}
HAND.push(
  [
    { op: 'editorCreate' },
    rect(P, 0, 0, W_PAINTS),
    node('TEXT', P, { text: 'Hello world', styleRuns: [{ start: 0, length: 5, style: { fontWeight: 700, fills: [{ type: 'SOLID', color: W_RGB(0.3, 0.6, 0.9), opacity: 1, visible: true }] } }, { start: 6, length: 5, style: { fontSize: 20 } }], fills: [{ type: 'SOLID', color: W_RGB(0, 0, 0), opacity: 1, visible: true }] }),
    { op: 'setDocumentColorSpace', colorSpace: 'display-p3', mode: 'convert' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'editorGetNode', id: P },
    { op: 'setDocumentColorSpace', colorSpace: 'display-p3', mode: 'convert' },
    { op: 'setDocumentColorSpace', colorSpace: 'srgb', mode: 'convert' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'setDocumentColorSpace', colorSpace: 'display-p3', mode: 'assign' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'refreshDocumentSettings' },
    ...END
  ],
  [
    { op: 'editorCreate' },
    rect(P, 0, 0, { fills: [{ type: 'SOLID', color: W_RGB(2, -0.5, 0.5, 1.5), opacity: 1, visible: true }, { type: 'IMAGE', color: W_RGB(1, 1, 1), opacity: 0.5, visible: true, imageHash: 'abc', imageScaleMode: 'FILL' }] }),
    { op: 'setDocumentColorSpace', colorSpace: 'display-p3' },
    { op: 'setDocumentColorSpace', colorSpace: 'srgb', mode: 'convert' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'setDocumentKind', kind: 'board' },
    { op: 'setDocumentKind', kind: 'board' },
    ...END
  ]
)

// --- Lane FU1: `previewRenameSelected` / `renameSelected` (structure.ts:199-:231,
// structure/rename.ts). A JavaScript `RegExp` with no flags: the first match only, `$&`, `$'`,
// `$<name>` and capture references as `String.replace` reads them, `$n`/`$N` numbered runs,
// `trim()`, an empty name falling back to the layer's default, and one undo step for all layers.
const named = (type: string, name: string, extra: Op = {}): Op => node(type, P, { name, ...extra })
HAND.push(
  [
    { op: 'editorCreate' },
    named('RECTANGLE', 'Button / Primary'),
    named('FRAME', 'card-01'),
    named('ELLIPSE', 'card-02'),
    { op: 'previewRenameSelected', match: '/', replacement: ' - ', startNumber: 1 },
    { op: 'select', ids: ['0:3', '0:4', '0:5'] },
    { op: 'previewRenameSelected', match: '/', replacement: ' - ', startNumber: 1 },
    { op: 'renameSelected', match: '/', replacement: ' - ', startNumber: 1 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'editorState' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'redoAction' },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorState' },
    ...END
  ],
  // Capture references, named groups and the three prefix/suffix substitutions.
  [
    { op: 'editorCreate' },
    named('RECTANGLE', 'left-right'),
    named('RECTANGLE', 'left-right'),
    { op: 'select', ids: ['0:3', '0:4'] },
    { op: 'previewRenameSelected', match: '(\\w+)-(\\w+)', replacement: '$2 $1', startNumber: 1 },
    { op: 'renameSelected', match: '(\\w+)-(\\w+)', replacement: '$2 $1', startNumber: 1 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'renameSelected', match: '(left)', replacement: '[$&][$\'][$`]', startNumber: 1 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'renameSelected', match: '\\[', replacement: '$$', startNumber: 1 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'renameSelected', match: '(?<first>[a-z]+)', replacement: '$<first>-$<missing>', startNumber: 1 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'renameSelected', match: '(a)', replacement: '$10-$2', startNumber: 1 },
    { op: 'editorGetNode', id: '0:3' },
    ...END
  ],
  // Numbered runs both ways, padding, non-integer and non-finite starts, and trimming.
  [
    { op: 'editorCreate' },
    named('RECTANGLE', 'a'),
    named('RECTANGLE', 'b'),
    named('RECTANGLE', 'c'),
    { op: 'select', ids: ['0:3', '0:4', '0:5'] },
    { op: 'previewRenameSelected', match: '.*', replacement: 'Item $nnn', startNumber: 7 },
    { op: 'renameSelected', match: '.*', replacement: 'Item $nnn', startNumber: 7 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'renameSelected', match: '.*', replacement: '$N-$NN', startNumber: 1 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'renameSelected', match: '.*', replacement: '  spaced $n  ', startNumber: 2.9 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'undoAction' },
    { op: 'redoAction' },
    { op: 'editorGetNode', id: '0:3' },
    ...END
  ],
  // An invalid pattern changes nothing; an empty one matches the whole name; an empty result
  // takes the layer's default name; a text layer stops being renamed by its text.
  [
    { op: 'editorCreate' },
    named('RECTANGLE', 'kept'),
    named('TEXT', 'Copy', { text: 'Hello', autoRename: true }),
    named('STICKY', 'Note 7', { text: 'Hi', autoRename: true }),
    { op: 'select', ids: ['0:3', '0:4', '0:5'] },
    { op: 'previewRenameSelected', match: '(', replacement: 'x', startNumber: 1 },
    { op: 'renameSelected', match: '(', replacement: 'x', startNumber: 1 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorState' },
    { op: 'previewRenameSelected', match: '', replacement: 'blank', startNumber: 1 },
    { op: 'renameSelected', match: '', replacement: 'blank', startNumber: 1 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'renameSelected', match: '.*', replacement: '   ', startNumber: 1 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'editorGetNode', id: '0:5' },
    { op: 'editorState' },
    { op: 'undoAction' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'editorGetNode', id: '0:5' },
    ...END
  ],
  // No selection is a no-op; no match keeps the name; a unicode name keeps its characters;
  // a surrogate pair matched by `.`.
  [
    { op: 'editorCreate' },
    named('RECTANGLE', 'Café ☕'),
    named('RECTANGLE', '😀 smile'),
    { op: 'previewRenameSelected', match: '.*', replacement: 'x', startNumber: 1 },
    { op: 'renameSelected', match: '.*', replacement: 'x', startNumber: 1 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'select', ids: ['0:3', '0:4'] },
    { op: 'renameSelected', match: 'zzz', replacement: 'y', startNumber: 1 },
    { op: 'editorGetNode', id: '0:3' },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'renameSelected', match: '.', replacement: 'X', startNumber: 1 },
    { op: 'editorGetNode', id: '0:4' },
    { op: 'renameSelected', match: 'X', replacement: 'x', startNumber: 1 },
    { op: 'editorGetNode', id: '0:3' },
    ...END
  ],
  // Every argument error the driver reaches before a pattern is compiled.
  [
    { op: 'editorCreate' },
    { op: 'previewRenameSelected' },
    { op: 'previewRenameSelected', match: 1, replacement: 'x', startNumber: 1 },
    { op: 'previewRenameSelected', match: 'x', replacement: 1, startNumber: 1 },
    { op: 'previewRenameSelected', match: 'x', replacement: 'y' },
    { op: 'renameSelected' },
    { op: 'renameSelected', match: 'x', replacement: 'y' },
    { op: 'editorState' },
    ...END
  ]
)

const lines = [...HAND, ...generated(SEED)].map((ops) =>
  JSON.stringify({ fn: 'runEditorE1bScript', args: [JSON.stringify(ops)] })
)
writeFileSync(join(import.meta.dirname, 'inputs.jsonl'), `${lines.join('\n')}\n`)
