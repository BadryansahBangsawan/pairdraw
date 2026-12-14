/**
 * Lane GAP2 captures: renderer parity recordings for the in-scope TS functions the coverage
 * ledger lists as gaps and no earlier fixture reaches: section/frame statuses, flashes, the
 * path-text caret, the region hatch, and the sticky and connector-label placeholders. Same
 * recipe as `../capture.ts` and `../overlay-capture.ts` (ADR-042): render through the TS
 * renderer at `003ed1ce49`, record the serialized SkPicture, the direct CanvasKit pixels, and
 * the scene/editor state the Rust harness replays.
 *
 *     sh rust/parity/render/gap2/capture.sh [out-dir] [name-prefix ...]
 */
import { mkdir, rm, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'

import type { Canvas, CanvasKit, Surface } from 'canvaskit-wasm'
import { fromUint8Array } from 'js-base64'

import { SceneGraph, type SceneNode } from '@pairdraw/scene-graph'
import { createConnector } from '@pairdraw/scene-graph/connectors'
import type { Color } from '@pairdraw/scene-graph/primitives'
import { shownStatusState } from '@pairdraw/scene-graph/statuses'

import { SkiaRenderer } from '../../../../packages/core/src/canvas/renderer.ts'
import { initializeRendererPaints } from '../../../../packages/core/src/canvas/renderer/paints.ts'
import { renderFromEditorState } from '../../../../packages/core/src/canvas/renderer/pipeline.ts'
import { createEditor, type Editor } from '../../../../packages/core/src/editor/create.ts'
import type { EditorState } from '../../../../packages/core/src/editor/types.ts'
import { resolveEditorProfile } from '../../../../packages/core/src/editor/views/profile.ts'
import { headlessRenderer } from '../../../../packages/core/src/io/formats/raster/headless.ts'
import {
  headlessRenderNodes,
  initCanvasKit
} from '../../../../packages/core/src/io/formats/raster/index.ts'
import { TextEditor } from '../../../../packages/core/src/text/editor.ts'
import {
  connectorLabelPlaceholderNode,
  stickyPlaceholderNode
} from '../../../../packages/core/src/canvas/text/placeholder.ts'
import { encodeNode } from '../../scene-graph/core.ts'
import { REPO } from '../fixtures.ts'

const OUT = resolve(process.argv[2] ?? join(REPO, 'rust/target/render-parity/gap2'))
/** Only capture fixtures whose name starts with one of these prefixes (all when none given). */
const ONLY = process.argv.slice(3)

const DEFAULT_WIDTH = 480
const DEFAULT_HEIGHT = 360

const BLUE: Color = { r: 0.2, g: 0.45, b: 0.95, a: 1 }
const CORAL: Color = { r: 0.92, g: 0.35, b: 0.28, a: 1 }
const GREEN: Color = { r: 0.18, g: 0.68, b: 0.42, a: 1 }
const SLATE: Color = { r: 0.28, g: 0.32, b: 0.4, a: 1 }
const WHITE: Color = { r: 1, g: 1, b: 1, a: 1 }

interface Grab {
  picture: Uint8Array
  direct: Uint8Array
  width: number
  height: number
  matrix: number[]
  supersampled: number[] | null
}

type Renderer = {
  renderSceneToCanvas: (c: Canvas, g: SceneGraph, p: string) => void
  supersampledOutput: { outputFromWorld: number[] } | null
}

/** Wraps `renderSceneToCanvas` once so a scene fixture records its picture and pixels. */
function instrument(ck: CanvasKit, renderer: Renderer) {
  const grabs: Grab[] = []
  const original = renderer.renderSceneToCanvas.bind(renderer)
  renderer.renderSceneToCanvas = (canvas, graph, pageId) => {
    const clip = canvas.getDeviceClipBounds()
    const width = clip[2] - clip[0]
    const height = clip[3] - clip[1]
    const matrix = [...canvas.getTotalMatrix()]
    const supersampled = renderer.supersampledOutput
      ? [...renderer.supersampledOutput.outputFromWorld]
      : null
    const recorder = new ck.PictureRecorder()
    const recording = recorder.beginRecording(ck.XYWHRect(0, 0, width, height))
    recording.concat(canvas.getTotalMatrix())
    original(recording, graph, pageId)
    const picture = recorder.finishRecordingAsPicture()
    const bytes = picture.serialize()
    picture.delete()
    recorder.delete()
    original(canvas, graph, pageId)
    const info = {
      width,
      height,
      colorType: ck.ColorType.RGBA_8888,
      alphaType: ck.AlphaType.Premul,
      colorSpace: ck.ColorSpace.SRGB
    }
    const direct = canvas.readPixels(0, 0, info)
    if (!bytes || !(direct instanceof Uint8Array)) throw new Error('capture failed')
    grabs.push({ picture: bytes, direct, width, height, matrix, supersampled })
  }
  return grabs
}

function sceneJSON(
  graph: SceneGraph,
  pageId: string,
  grab: Grab,
  stickyPlaceholder: string | null
): string {
  const nodes = [...graph.nodes.values()].map((node) => encodeNode(node))
  const script = `[{"op":"loadSnapshot","rootId":${JSON.stringify(graph.rootId)},"nodes":[${nodes.join(',')}]}]`
  const images: Record<string, string> = {}
  for (const [hash, bytes] of graph.images) images[hash] = fromUint8Array(bytes)
  return `${JSON.stringify(
    {
      pageId,
      width: grab.width,
      height: grab.height,
      matrix: grab.matrix,
      supersampledOutput: grab.supersampled,
      documentColorSpace: graph.documentColorSpace ?? null,
      stickyPlaceholder,
      images,
      script
    },
    null,
    1
  )}\n`
}

function solidFill(color: Color): SceneNode['fills'] {
  return [{ type: 'SOLID', color, opacity: 1, visible: true }]
}

function addFrame(
  graph: SceneGraph,
  pageId: string,
  name: string,
  x: number,
  y: number,
  width: number,
  height: number,
  fill: Color = WHITE
): SceneNode {
  return graph.createNode('FRAME', pageId, {
    name,
    x,
    y,
    width,
    height,
    fills: solidFill(fill)
  })
}

type BlobCmd =
  | { op: 'M' | 'L'; x: number; y: number }
  | { op: 'Q'; x1: number; y1: number; x: number; y: number }
  | { op: 'C'; x1: number; y1: number; x2: number; y2: number; x: number; y: number }
  | { op: 'Z' }

/** A saved glyph outline blob, the format `derivedTextGlyphs[].commandsBlob` holds. */
function encodeBlob(cmds: readonly BlobCmd[]): Uint8Array {
  let size = 0
  for (const cmd of cmds) {
    if (cmd.op === 'Z') size += 1
    else if (cmd.op === 'M' || cmd.op === 'L') size += 1 + 8
    else if (cmd.op === 'Q') size += 1 + 16
    else size += 1 + 24
  }
  const buf = new ArrayBuffer(size)
  const out = new Uint8Array(buf)
  const dv = new DataView(buf)
  let o = 0
  for (const cmd of cmds) {
    if (cmd.op === 'Z') {
      out[o++] = 0
    } else if (cmd.op === 'M' || cmd.op === 'L') {
      out[o++] = cmd.op === 'M' ? 1 : 2
      dv.setFloat32(o, cmd.x, true)
      dv.setFloat32(o + 4, cmd.y, true)
      o += 8
    } else if (cmd.op === 'Q') {
      out[o++] = 3
      dv.setFloat32(o, cmd.x1, true)
      dv.setFloat32(o + 4, cmd.y1, true)
      dv.setFloat32(o + 8, cmd.x, true)
      dv.setFloat32(o + 12, cmd.y, true)
      o += 16
    } else if (cmd.op === 'C') {
      out[o++] = 4
      dv.setFloat32(o, cmd.x1, true)
      dv.setFloat32(o + 4, cmd.y1, true)
      dv.setFloat32(o + 8, cmd.x2, true)
      dv.setFloat32(o + 12, cmd.y2, true)
      dv.setFloat32(o + 16, cmd.x, true)
      dv.setFloat32(o + 20, cmd.y, true)
      o += 24
    }
  }
  return out
}

/** The renderer fields an overlay fixture sets that `RenderOverlays` does not carry. */
interface RendererExtras {
  connectorLabelPlaceholder?: string | null
  nowMs?: number
  flashes?: Array<{ nodeId: string; startTime: number }>
  stickyPlaceholder?: string | null
}

interface FixtureContext {
  ck: CanvasKit
  renderer: SkiaRenderer
  editor: Editor
  graph: SceneGraph
  pageId: string
  setTextEditor: (te: TextEditor | null) => void
  extras: RendererExtras
}

interface OverlayFixtureSpec {
  name: string
  class: string
  viewportWidth?: number
  viewportHeight?: number
  dpr?: number
  showRulers?: boolean
  setup: (ctx: FixtureContext) => void | Promise<void>
}

const GLYPH = encodeBlob([
  { op: 'M', x: 0.05, y: 0 },
  { op: 'L', x: 0.35, y: 0.72 },
  { op: 'L', x: 0.65, y: 0 },
  { op: 'L', x: 0.5, y: 0 },
  { op: 'L', x: 0.35, y: 0.38 },
  { op: 'L', x: 0.2, y: 0 },
  { op: 'Z' }
])

/** A text layer on a path with two saved glyphs, as the existing path-selection fixture has. */
function pathTextNode(graph: SceneGraph, pageId: string, name: string): SceneNode {
  const node = graph.createNode('TEXT', pageId, {
    name,
    x: 40,
    y: 100,
    width: 400,
    height: 130,
    text: 'Pairdraw',
    fontSize: 44,
    fontFamily: 'Inter',
    fills: solidFill({ r: 0.1, g: 0.1, b: 0.12, a: 1 })
  })
  graph.updateNode(node.id, {
    textPathBox: { x: 0, y: 0, width: 400, height: 130 },
    textPathData: {
      network: {
        vertices: [
          { x: 20, y: 90 },
          { x: 360, y: 90 }
        ],
        segments: [
          {
            start: 0,
            end: 1,
            tangentStart: { x: 80, y: -50 },
            tangentEnd: { x: -80, y: -50 }
          }
        ],
        regions: []
      },
      normalizedSize: { x: 400, y: 130 },
      tValue: 0,
      forward: true
    },
    derivedTextGlyphs: [
      {
        commandsBlob: GLYPH,
        x: 60,
        y: 85,
        fontSize: 44,
        rotation: 0.25,
        firstCharacter: 0,
        advance: 34
      },
      {
        commandsBlob: GLYPH,
        x: 180,
        y: 76,
        fontSize: 44,
        rotation: -0.2,
        firstCharacter: 1,
        advance: 34
      }
    ]
  })
  return node
}

const OVERLAY_FIXTURES: readonly OverlayFixtureSpec[] = [
  {
    name: 'gap2-statuses',
    class: 'labels',
    showRulers: false,
    setup({ graph, pageId }) {
      // A section's status pill sits beside its title, in the title's colors.
      const section = graph.createNode('SECTION', pageId, {
        name: 'Ready for dev',
        x: 40,
        y: 70,
        width: 330,
        height: 210,
        fills: solidFill(SLATE)
      })
      graph.updateNode(section.id, { status: 'ready-for-dev' })
      // A frame's status is a dot after its name.
      const frame = addFrame(graph, pageId, 'Handoff card', 390, 110, 70, 60, BLUE)
      graph.updateNode(frame.id, { status: 'completed' })
      // A component shows the same dot.
      const component = graph.createNode('COMPONENT', pageId, {
        name: 'Button',
        x: 390,
        y: 210,
        width: 70,
        height: 40,
        fills: solidFill(GREEN)
      })
      graph.updateNode(component.id, { status: 'ready-for-dev' })
      // A second section whose width cuts the title short, to keep the compact pill in view.
      const narrow = graph.createNode('SECTION', pageId, {
        name: 'Review',
        x: 40,
        y: 310,
        width: 110,
        height: 40,
        fills: solidFill(CORAL)
      })
      graph.updateNode(narrow.id, { status: 'completed' })
      for (const node of [section, frame, component, narrow]) {
        if (!shownStatusState(graph, node)) {
          throw new Error(`gap2-statuses: ${node.name} shows no status`)
        }
      }
    }
  },
  {
    name: 'gap2-flashes',
    class: 'overlays',
    showRulers: false,
    setup({ renderer, graph, pageId, extras }) {
      const now = 10_000
      const attack = addFrame(graph, pageId, 'Fading in', 60, 60, 140, 100, BLUE)
      const hold = addFrame(graph, pageId, 'Holding', 230, 60, 140, 100, GREEN)
      const release = addFrame(graph, pageId, 'Fading out', 60, 220, 140, 100, CORAL)
      renderer._flashes = [
        { nodeId: attack.id, startTime: now - 50 },
        { nodeId: hold.id, startTime: now - 300 },
        { nodeId: release.id, startTime: now - 650 },
        // A finished flash is dropped, not drawn.
        { nodeId: attack.id, startTime: now - 1000 }
      ]
      extras.nowMs = now
      extras.flashes = renderer._flashes.map(
        (flash: { nodeId: string; startTime: number }) => ({ ...flash })
      )
    }
  },
  {
    name: 'gap2-path-text-caret',
    class: 'editing',
    showRulers: false,
    setup({ ck, renderer, editor, graph, pageId, setTextEditor }) {
      const node = pathTextNode(graph, pageId, 'CurvedLabelCaret')
      const te = new TextEditor(ck)
      te.setRenderer(renderer)
      te.start(node)
      const st = te.state
      if (st) {
        st.selectionAnchor = null
        st.cursor = 4
      }
      te.caretVisible = true
      if (!te.getPathCaret() || te.getPathTextQuads().length === 0) {
        throw new Error('gap2-path-text-caret: the editor has no path caret')
      }
      editor.state.editingTextId = node.id
      editor.select([node.id])
      setTextEditor(te)
    }
  },
  {
    name: 'gap2-path-text-selection',
    class: 'editing',
    showRulers: false,
    setup({ ck, renderer, editor, graph, pageId, setTextEditor }) {
      const node = pathTextNode(graph, pageId, 'CurvedLabelSelection')
      const te = new TextEditor(ck)
      te.setRenderer(renderer)
      te.start(node)
      const st = te.state
      if (st) {
        st.selectionAnchor = 0
        st.cursor = 3
      }
      te.caretVisible = true
      editor.state.editingTextId = node.id
      editor.select([node.id])
      setTextEditor(te)
    }
  },
  {
    name: 'gap2-region-hatch',
    class: 'editing',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const vertices = [
        { x: 0, y: 0 },
        { x: 180, y: 20 },
        { x: 90, y: 150 }
      ]
      const segments = [
        { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 2, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
      ]
      const regions = [{ windingRule: 'NONZERO' as const, loops: [[0, 1, 2]] }]
      const node = graph.createNode('VECTOR', pageId, {
        name: 'ShadedRegion',
        x: 120,
        y: 90,
        width: 180,
        height: 150,
        cornerRadius: 12,
        vectorNetwork: { vertices, segments, regions }
      })
      editor.select([node.id])
      editor.state.nodeEditState = {
        nodeId: node.id,
        vertices,
        segments,
        regions,
        selectedVertexIndices: new Set<number>(),
        selectedSegmentIndices: new Set<number>(),
        selectedRegions: new Set([0]),
        hoveredRegion: null
      }
    }
  },
  {
    name: 'gap2-region-hatch-hover',
    class: 'editing',
    showRulers: false,
    setup({ editor, graph, pageId }) {
      const vertices = [
        { x: 10, y: 10 },
        { x: 210, y: 0 },
        { x: 210, y: 130 },
        { x: 20, y: 150 }
      ]
      const segments = [
        { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 2, end: 3, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 3, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
      ]
      const regions = [{ windingRule: 'EVENODD' as const, loops: [[0, 1, 2, 3]] }]
      const node = graph.createNode('VECTOR', pageId, {
        name: 'HoveredRegion',
        x: 100,
        y: 80,
        width: 220,
        height: 150,
        vectorNetwork: { vertices, segments, regions }
      })
      editor.select([node.id])
      editor.state.nodeEditState = {
        nodeId: node.id,
        vertices,
        segments,
        regions,
        selectedVertexIndices: new Set<number>(),
        selectedSegmentIndices: new Set<number>(),
        selectedRegions: new Set<number>(),
        hoveredRegion: 0
      }
    }
  },
  {
    name: 'gap2-connector-placeholder',
    class: 'editing',
    showRulers: false,
    setup({ ck, renderer, editor, graph, pageId, setTextEditor, extras }) {
      const start = addFrame(graph, pageId, 'FlowStart', 50, 90, 120, 80, BLUE)
      const end = addFrame(graph, pageId, 'FlowEnd', 300, 170, 120, 80, GREEN)
      const connector = createConnector(graph, pageId, {
        start: { nodeId: start.id, magnet: 'RIGHT', position: { x: 0, y: 0 } },
        end: { nodeId: end.id, magnet: 'LEFT', position: { x: 0, y: 0 } },
        lineType: 'ELBOWED'
      })
      const label = graph
        .getChildren(connector.id)
        .find((node) => node.type === 'TEXT')
      if (!label) throw new Error('gap2-connector-placeholder: the connector has no label')
      graph.updateNode(label.id, { text: '', visible: true })
      const te = new TextEditor(ck)
      te.setRenderer(renderer)
      te.start(label)
      te.caretVisible = true
      editor.state.editingTextId = label.id
      editor.select([label.id])
      setTextEditor(te)
      if (!connectorLabelPlaceholderNode(graph, label, 'Add a label', label.id)) {
        throw new Error('gap2-connector-placeholder: no placeholder node')
      }
      renderer.connectorLabelPlaceholder = 'Add a label'
      extras.connectorLabelPlaceholder = 'Add a label'
    }
  }
]

function serializeTextEditor(te: TextEditor | null) {
  if (!te?.state) return null
  const st = te.state
  return {
    nodeId: st.nodeId,
    text: st.text,
    cursor: st.cursor,
    selectionAnchor: st.selectionAnchor,
    textDirection: st.textDirection,
    caretVisible: te.caretVisible,
    caretIndex: te.caretIndex ?? null,
    hasSelection: te.hasSelection(),
    caretRect: te.getCaretRect(),
    selectionRects: te.getSelectionRects(),
    pathTextQuads: te.getPathTextQuads(),
    pathSelectionQuads: te.getPathSelectionQuads(),
    pathCaret: te.getPathCaret()
  }
}

/** Builds `<name>.overlay.json` with every screen-pass input plus the scene script. */
function overlayJSON(
  graph: SceneGraph,
  state: EditorState,
  textEditor: TextEditor | null,
  viewportWidth: number,
  viewportHeight: number,
  showRulers: boolean,
  dpr: number,
  pixelWidth: number,
  pixelHeight: number,
  extras: RendererExtras
): string {
  const nodes = [...graph.nodes.values()].map((node) => encodeNode(node))
  const script = `[{"op":"loadSnapshot","rootId":${JSON.stringify(graph.rootId)},"nodes":[${nodes.join(',')}]}]`
  const images: Record<string, string> = {}
  for (const [hash, bytes] of graph.images) images[hash] = fromUint8Array(bytes)

  const { editChrome, edits } = resolveEditorProfile(state)
  const selectedIds = editChrome ? [...state.selectedIds] : []

  const nodeEditState = state.nodeEditState
    ? {
        ...state.nodeEditState,
        vertices: state.nodeEditState.vertices.map((vertex) => ({
          x: vertex.x,
          y: vertex.y,
          cornerRadius: vertex.cornerRadius
        })),
        regions: state.nodeEditState.regions ?? [],
        selectedVertexIndices: [...state.nodeEditState.selectedVertexIndices],
        selectedSegmentIndices: state.nodeEditState.selectedSegmentIndices
          ? [...state.nodeEditState.selectedSegmentIndices]
          : undefined,
        selectedHandles: state.nodeEditState.selectedHandles
          ? [...state.nodeEditState.selectedHandles]
          : undefined,
        selectedRegions: state.nodeEditState.selectedRegions
          ? [...state.nodeEditState.selectedRegions]
          : undefined,
        pointsTransformable: state.activeTool === 'SELECT'
      }
    : null

  return `${JSON.stringify(
    {
      pageId: state.currentPageId,
      width: pixelWidth,
      height: pixelHeight,
      viewportWidth,
      viewportHeight,
      dpr,
      panX: state.panX,
      panY: state.panY,
      zoom: state.zoom,
      showRulers,
      pageColor: state.pageColor,
      rulerTheme: state.rulerTheme ?? null,
      selectionTheme: state.selectionTheme ?? null,
      documentColorSpace: graph.documentColorSpace ?? null,
      connectorLabelPlaceholder: extras.connectorLabelPlaceholder ?? null,
      nowMs: extras.nowMs ?? null,
      flashes: extras.flashes ?? [],
      editChrome,
      editHandles: edits,
      playing: !editChrome,
      sceneVersion: state.canvasVersion,
      selectedIds,
      overlays: {
        hoveredNodeId: editChrome ? state.hoveredNodeId : null,
        showPixelGrid: editChrome && state.showPixelGrid !== false,
        showLayoutGrids: editChrome && state.showLayoutGrids !== false,
        showAnnotations: state.showAnnotations === true,
        gradientEdit: state.gradientEdit ?? null,
        imageEdit: state.imageEdit ?? null,
        transforming: state.transforming,
        measurementMode: state.measurementMode,
        editingTextId: state.editingTextId,
        renamingLabelId: state.renamingLabelId,
        textEditor: serializeTextEditor(textEditor),
        marquee: state.marquee,
        snapGuides: state.snapGuides,
        guides: state.guides,
        rotationPreview: state.rotationPreview,
        dropTargetId: state.dropTargetId,
        layoutInsertIndicator: state.layoutInsertIndicator,
        penState: state.penState,
        pencilState: state.pencilState,
        nodeEditState,
        presenceCursors: state.presenceCursors,
        designIssueHighlight: state.designIssueHighlight,
        codeFocusNodeId: state.codeFocusNodeId,
        autoLayoutHover: state.autoLayoutHover,
        layoutSpacing: state.layoutSpacingNodeId ? { nodeId: state.layoutSpacingNodeId } : null,
        shapeHandleHover: state.shapeHandleHover,
        connectorTarget: state.connectorTarget
      },
      images,
      script
    },
    null,
    1
  )}\n`
}

interface OverlayGrab {
  picture: Uint8Array
  direct: Uint8Array
  width: number
  height: number
}

function captureOverlayPass(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  state: EditorState,
  graph: SceneGraph,
  textEditor: TextEditor | null,
  viewportWidth: number,
  viewportHeight: number,
  showRulers: boolean,
  dpr: number
): OverlayGrab {
  const width = Math.round(viewportWidth * dpr)
  const height = Math.round(viewportHeight * dpr)
  const realSurface = ck.MakeSurface(width, height)
  if (!realSurface) throw new Error(`Failed to allocate ${width}x${height} raster surface`)

  const prevSurface = renderer.surface
  const recorder = new ck.PictureRecorder()
  try {
    const recCanvas: Canvas = recorder.beginRecording(ck.XYWHRect(0, 0, width, height))
    const recordingSurface = {
      getCanvas: () => recCanvas,
      flush: () => {}
    } as unknown as Surface

    renderer.surface = recordingSurface
    renderFromEditorState(
      renderer,
      state,
      graph,
      textEditor,
      viewportWidth,
      viewportHeight,
      showRulers,
      dpr,
      'overlays',
      false
    )
    const picture = recorder.finishRecordingAsPicture()
    const pictureBytes = picture.serialize()
    picture.delete()

    renderer.surface = realSurface
    renderFromEditorState(
      renderer,
      state,
      graph,
      textEditor,
      viewportWidth,
      viewportHeight,
      showRulers,
      dpr,
      'overlays',
      false
    )
    const direct = realSurface.getCanvas().readPixels(0, 0, {
      width,
      height,
      colorType: ck.ColorType.RGBA_8888,
      alphaType: ck.AlphaType.Premul,
      colorSpace: ck.ColorSpace.SRGB
    })
    if (!pictureBytes || !(direct instanceof Uint8Array)) {
      throw new Error('overlay capture failed: empty picture or pixels')
    }
    return { picture: pictureBytes, direct, width, height }
  } finally {
    renderer.surface = prevSurface
    recorder.delete()
    realSurface.dispose()
  }
}

async function captureStickyPlaceholder(
  ck: CanvasKit,
  name: string,
  manifest: string[]
): Promise<void> {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('no page')
  const sticky = graph.createNode('STICKY', page.id, {
    name: 'Note',
    x: 80,
    y: 60,
    width: 200,
    height: 200,
    fills: solidFill({ r: 1, g: 0.85, b: 0.3, a: 1 })
  })
  graph.createNode('TEXT', sticky.id, {
    name: 'Text',
    x: 16,
    y: 56,
    width: 168,
    height: 128,
    text: '',
    fontSize: 18,
    fontFamily: 'Inter',
    textAutoResize: 'HEIGHT',
    fills: solidFill({ r: 0, g: 0, b: 0, a: 1 })
  })
  graph.createNode('TEXT', sticky.id, {
    name: 'Author',
    x: 16,
    y: 16,
    width: 168,
    height: 20,
    text: 'You',
    fontSize: 12,
    fontFamily: 'Inter',
    fills: solidFill({ r: 0, g: 0, b: 0, a: 1 })
  })

  const body = graph.getChildren(sticky.id).find((node) => node.name === 'Text')
  if (!body || !stickyPlaceholderNode(graph, body, 'Type something…')) {
    throw new Error(`${name}: the sticky body shows no placeholder`)
  }
  const { renderer } = await headlessRenderer(ck)
  renderer.stickyPlaceholder = 'Type something…'
  const grabs = instrument(ck, renderer)
  const before = grabs.length
  await headlessRenderNodes(graph, page.id, [sticky.id], { scale: 1 }, ck)
  const placeholder = renderer.stickyPlaceholder
  renderer.stickyPlaceholder = null
  if (grabs.length !== before + 1) throw new Error(`${name}: expected one render pass`)
  const grab = grabs[before]!
  await writeFile(join(OUT, `${name}.skp`), grab.picture)
  await writeFile(join(OUT, `${name}.direct.rgba`), grab.direct)
  await writeFile(join(OUT, `${name}.scene.json`), sceneJSON(graph, page.id, grab, placeholder))
  manifest.push(`${name}\tscene\t${grab.width}\t${grab.height}\n`)
  console.error(`${name} scene ${grab.width}x${grab.height}`)
}

async function main(): Promise<void> {
  await rm(OUT, { recursive: true, force: true })
  await mkdir(OUT, { recursive: true })

  const ck = await initCanvasKit()
  const wanted = (name: string) => ONLY.length === 0 || ONLY.some((p) => name.startsWith(p))
  const manifest: string[] = []

  if (wanted('gap2-sticky-placeholder')) {
    await captureStickyPlaceholder(ck, 'gap2-sticky-placeholder', manifest)
  }

  const baseSurface = ck.MakeSurface(1, 1)
  if (!baseSurface) throw new Error('Failed to create base CanvasKit surface')
  const renderer = new SkiaRenderer(ck, baseSurface)
  await renderer.loadFonts()

  for (const fixture of OVERLAY_FIXTURES) {
    if (!wanted(fixture.name)) continue
    // A fixture's picture must not depend on the paint state a previous fixture left behind.
    initializeRendererPaints(renderer)
    renderer._flashes = []
    renderer.connectorLabelPlaceholder = null

    const extras: RendererExtras = {}
    const graph = new SceneGraph()
    const editor = createEditor({ graph })
    const pageId = editor.state.currentPageId
    let textEditor: TextEditor | null = null

    await fixture.setup({
      ck,
      renderer,
      editor,
      graph,
      pageId,
      setTextEditor: (te) => {
        textEditor = te
      },
      extras
    })
    const viewportWidth = fixture.viewportWidth ?? DEFAULT_WIDTH
    const viewportHeight = fixture.viewportHeight ?? DEFAULT_HEIGHT
    const dpr = fixture.dpr ?? 1
    const showRulers = fixture.showRulers ?? false

    // A placeholder's text is demanded on its first draw; draw once for the demand to settle so
    // the capture records the picture an editing canvas shows a frame later.
    if (extras.connectorLabelPlaceholder) {
      captureOverlayPass(
        ck,
        renderer,
        editor.state,
        graph,
        textEditor,
        viewportWidth,
        viewportHeight,
        showRulers,
        dpr
      )
      const { promise: settled, resolve: settle } = Promise.withResolvers<void>()
      setTimeout(settle, 100)
      await settled
    }

    // `drawFlashes` reads `performance.now()`; pin it so the recorded picture and the replay
    // compute the same elapsed time for every flash.
    const realNow = performance.now
    if (extras.nowMs !== undefined) {
      performance.now = () => extras.nowMs!
    }
    let grab: OverlayGrab
    try {
      grab = captureOverlayPass(
        ck,
        renderer,
        editor.state,
        graph,
        textEditor,
        viewportWidth,
        viewportHeight,
        showRulers,
        dpr
      )
    } finally {
      performance.now = realNow
    }

    await writeFile(join(OUT, `${fixture.name}.skp`), grab.picture)
    await writeFile(join(OUT, `${fixture.name}.direct.rgba`), grab.direct)
    await writeFile(
      join(OUT, `${fixture.name}.overlay.json`),
      overlayJSON(
        graph,
        editor.state,
        textEditor,
        viewportWidth,
        viewportHeight,
        showRulers,
        dpr,
        grab.width,
        grab.height,
        extras
      )
    )

    textEditor?.stop()
    manifest.push(`${fixture.name}\t${fixture.class}\t${grab.width}\t${grab.height}\n`)
    console.error(`${fixture.name} ${fixture.class} ${grab.width}x${grab.height}`)
  }

  await writeFile(join(OUT, 'manifest.tsv'), manifest.join(''))
  console.error(`captured ${manifest.length} fixtures into ${OUT}`)
  renderer.destroy()
}

if (import.meta.main) {
  await main()
}
