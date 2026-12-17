/**
 * Lane FIXR capture: a node-edit overlay whose live shape and technical outline must keep the
 * edited network's EVENODD hole region and per-vertex corner radii, as
 * `packages/core/src/canvas/node-edit-overlay.ts` `drawLiveShape` and `drawTechStroke` pass them.
 * Same recipe as `../gap2/capture.ts` (ADR-042).
 *
 *     sh rust/parity/render/fixr/capture.sh [out-dir] [name-prefix ...]
 */
import { mkdir, rm, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'

import type { Canvas, CanvasKit, Surface } from 'canvaskit-wasm'
import { fromUint8Array } from 'js-base64'

import { SceneGraph } from '@pairdraw/scene-graph'

import { SkiaRenderer } from '../../../../packages/core/src/canvas/renderer.ts'
import { initializeRendererPaints } from '../../../../packages/core/src/canvas/renderer/paints.ts'
import { renderFromEditorState } from '../../../../packages/core/src/canvas/renderer/pipeline.ts'
import { regenerateFillGeometry } from '../../../../packages/core/src/vector/fill-geometry.ts'
import { createEditor, type Editor } from '../../../../packages/core/src/editor/create.ts'
import type { EditorState } from '../../../../packages/core/src/editor/types.ts'
import { resolveEditorProfile } from '../../../../packages/core/src/editor/views/profile.ts'
import { initCanvasKit } from '../../../../packages/core/src/io/formats/raster/index.ts'
import { encodeNode } from '../../scene-graph/core.ts'
import { REPO } from '../fixtures.ts'

const OUT = resolve(process.argv[2] ?? join(REPO, 'rust/target/render-parity/fixr'))
const ONLY = process.argv.slice(3)

const DEFAULT_WIDTH = 480
const DEFAULT_HEIGHT = 360

const BLUE = { r: 0.2, g: 0.45, b: 0.95, a: 1 }
const WHITE = { r: 1, g: 1, b: 1, a: 1 }

interface OverlayGrab {
  picture: Uint8Array
  direct: Uint8Array
  width: number
  height: number
}

function overlayJSON(
  graph: SceneGraph,
  state: EditorState,
  viewportWidth: number,
  viewportHeight: number,
  showRulers: boolean,
  dpr: number,
  pixelWidth: number,
  pixelHeight: number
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
      connectorLabelPlaceholder: null,
      nowMs: null,
      flashes: [],
      editChrome,
      editHandles: edits,
      playing: false,
      sceneVersion: state.canvasVersion,
      selectedIds,
      overlays: {
        hoveredNodeId: null,
        showPixelGrid: false,
        showLayoutGrids: false,
        showAnnotations: false,
        gradientEdit: null,
        imageEdit: null,
        transforming: state.transforming,
        measurementMode: state.measurementMode,
        editingTextId: null,
        renamingLabelId: null,
        textEditor: null,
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

function captureOverlayPass(
  ck: CanvasKit,
  renderer: SkiaRenderer,
  state: EditorState,
  graph: SceneGraph,
  viewportWidth: number,
  viewportHeight: number,
  showRulers: boolean,
  dpr: number
): OverlayGrab {
  const width = Math.round(viewportWidth * dpr)
  const height = Math.round(viewportHeight * dpr)
  const realSurface = ck.MakeSurface(width, height)
  if (!realSurface) throw new Error(`Failed to allocate ${width}x${height} raster surface`)
  const previousSurface = renderer.surface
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
      null,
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
      null,
      viewportWidth,
      viewportHeight,
      showRulers,
      dpr,
      'overlays',
      false
    )
    const info = {
      width,
      height,
      colorType: ck.ColorType.RGBA_8888,
      alphaType: ck.AlphaType.Premul,
      colorSpace: ck.ColorSpace.SRGB
    }
    const direct = realSurface.getCanvas().readPixels(0, 0, info)
    if (!pictureBytes || !(direct instanceof Uint8Array)) throw new Error('capture failed')
    return { picture: pictureBytes, direct, width, height }
  } finally {
    renderer.surface = previousSurface
    realSurface.delete()
  }
}

const FIXTURES = [
  {
    name: 'fixr-node-edit-evenodd',
    setup({ graph, editor }: { graph: SceneGraph; editor: Editor }) {
      const pageId = editor.state.currentPageId
      const frame = graph.createNode('FRAME', pageId, {
        name: 'Fixr',
        x: 0,
        y: 0,
        width: DEFAULT_WIDTH,
        height: DEFAULT_HEIGHT,
        fills: [{ type: 'SOLID', color: WHITE, opacity: 1, visible: true }]
      })
      const localVertices = [
        { x: 0, y: 0, cornerRadius: 18 },
        { x: 200, y: 0 },
        { x: 200, y: 150, cornerRadius: 18 },
        { x: 0, y: 150 },
        { x: 50, y: 40, cornerRadius: 10 },
        { x: 150, y: 40 },
        { x: 150, y: 110, cornerRadius: 10 },
        { x: 50, y: 110 }
      ]
      const segments = [
        { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 2, end: 3, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 3, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 4, end: 5, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 5, end: 6, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 6, end: 7, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 7, end: 4, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
      ]
      const regions = [
        {
          windingRule: 'EVENODD' as const,
          loops: [
            [0, 1, 2, 3],
            [4, 5, 6, 7]
          ]
        }
      ]
      const nodeX = 120
      const nodeY = 90
      const node = graph.createNode('VECTOR', frame.id, {
        name: 'EvenOddHole',
        x: nodeX,
        y: nodeY,
        width: 200,
        height: 150,
        fills: [{ type: 'SOLID', color: BLUE, opacity: 1, visible: true }],
        vectorNetwork: { vertices: localVertices, segments, regions }
      })
      const vertices = localVertices.map((vertex) => ({
        x: nodeX + vertex.x,
        y: nodeY + vertex.y,
        cornerRadius: vertex.cornerRadius
      }))
      editor.select([node.id])
      editor.state.nodeEditState = {
        nodeId: node.id,
        vertices,
        segments,
        regions,
        selectedVertexIndices: new Set<number>(),
        selectedSegmentIndices: new Set<number>(),
        selectedRegions: new Set<number>(),
        hoveredRegion: null
      }
    }
  },
  {
    name: 'fixr-node-edit-fillgeometry',
    setup({ graph, editor }: { graph: SceneGraph; editor: Editor }) {
      const pageId = editor.state.currentPageId
      const frame = graph.createNode('FRAME', pageId, {
        name: 'Fixr',
        x: 0,
        y: 0,
        width: DEFAULT_WIDTH,
        height: DEFAULT_HEIGHT,
        fills: [{ type: 'SOLID', color: WHITE, opacity: 1, visible: true }]
      })
      const localVertices = [
        { x: 0, y: 0, cornerRadius: 18 },
        { x: 200, y: 0 },
        { x: 200, y: 150, cornerRadius: 18 },
        { x: 0, y: 150 },
        { x: 50, y: 40, cornerRadius: 10 },
        { x: 150, y: 40 },
        { x: 150, y: 110, cornerRadius: 10 },
        { x: 50, y: 110 }
      ]
      const segments = [
        { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 2, end: 3, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 3, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 4, end: 5, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 5, end: 6, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 6, end: 7, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 7, end: 4, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
      ]
      const regions = [
        {
          windingRule: 'EVENODD' as const,
          loops: [
            [0, 1, 2, 3],
            [4, 5, 6, 7]
          ]
        }
      ]
      const fillGeometry = regenerateFillGeometry(
        { vertices: localVertices, segments, regions },
        [{ windingRule: 'EVENODD' as const, commandsBlob: new Uint8Array([0]) }],
        0
      )
      const nodeX = 120
      const nodeY = 90
      const node = graph.createNode('VECTOR', frame.id, {
        name: 'FilledGeometry',
        x: nodeX,
        y: nodeY,
        width: 200,
        height: 150,
        fills: [{ type: 'SOLID', color: BLUE, opacity: 1, visible: true }],
        vectorNetwork: { vertices: localVertices, segments, regions },
        fillGeometry
      })
      // Drag two vertices: the live shape must rebuild its fillGeometry from the edited
      // network, not draw the stored pre-edit blob.
      const editedVertices = localVertices.map((vertex) => ({ ...vertex }))
      editedVertices[2].x += 40
      editedVertices[2].y += 20
      editedVertices[5].y -= 15
      const vertices = editedVertices.map((vertex) => ({
        x: nodeX + vertex.x,
        y: nodeY + vertex.y,
        cornerRadius: vertex.cornerRadius
      }))
      editor.select([node.id])
      editor.state.nodeEditState = {
        nodeId: node.id,
        vertices,
        segments,
        regions,
        selectedVertexIndices: new Set<number>(),
        selectedSegmentIndices: new Set<number>(),
        selectedRegions: new Set<number>(),
        hoveredRegion: null
      }
    }
  },
  {
    name: 'fixr-node-edit-sharp',
    setup({ graph, editor }: { graph: SceneGraph; editor: Editor }) {
      const pageId = editor.state.currentPageId
      const frame = graph.createNode('FRAME', pageId, {
        name: 'Fixr',
        x: 0,
        y: 0,
        width: DEFAULT_WIDTH,
        height: DEFAULT_HEIGHT,
        fills: [{ type: 'SOLID', color: WHITE, opacity: 1, visible: true }]
      })
      const localVertices = [
        { x: 0, y: 0 },
        { x: 200, y: 0 },
        { x: 200, y: 150 },
        { x: 0, y: 150 },
        { x: 50, y: 40 },
        { x: 150, y: 40 },
        { x: 150, y: 110 },
        { x: 50, y: 110 }
      ]
      const segments = [
        { start: 0, end: 1, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 1, end: 2, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 2, end: 3, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 3, end: 0, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 4, end: 5, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 5, end: 6, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 6, end: 7, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } },
        { start: 7, end: 4, tangentStart: { x: 0, y: 0 }, tangentEnd: { x: 0, y: 0 } }
      ]
      const regions = [
        {
          windingRule: 'EVENODD' as const,
          loops: [
            [0, 1, 2, 3],
            [4, 5, 6, 7]
          ]
        }
      ]
      const nodeX = 120
      const nodeY = 90
      const node = graph.createNode('VECTOR', frame.id, {
        name: 'EvenOddSharp',
        x: nodeX,
        y: nodeY,
        width: 200,
        height: 150,
        fills: [{ type: 'SOLID', color: BLUE, opacity: 1, visible: true }],
        vectorNetwork: { vertices: localVertices, segments, regions }
      })
      const vertices = localVertices.map((vertex) => ({
        x: nodeX + vertex.x,
        y: nodeY + vertex.y
      }))
      editor.select([node.id])
      editor.state.nodeEditState = {
        nodeId: node.id,
        vertices,
        segments,
        regions,
        selectedVertexIndices: new Set<number>(),
        selectedSegmentIndices: new Set<number>(),
        selectedRegions: new Set<number>(),
        hoveredRegion: null
      }
    }
  }
]

async function main(): Promise<void> {
  await rm(OUT, { recursive: true, force: true })
  await mkdir(OUT, { recursive: true })
  const ck = await initCanvasKit()
  const wanted = (name: string) => ONLY.length === 0 || ONLY.some((p) => name.startsWith(p))
  const manifest: string[] = []
  const baseSurface = ck.MakeSurface(1, 1)
  if (!baseSurface) throw new Error('Failed to create base CanvasKit surface')
  const renderer = new SkiaRenderer(ck, baseSurface)
  await renderer.loadFonts()
  for (const fixture of FIXTURES) {
    if (!wanted(fixture.name)) continue
    initializeRendererPaints(renderer)
    renderer._flashes = []
    renderer.connectorLabelPlaceholder = null
    const graph = new SceneGraph()
    const editor = createEditor({ graph })
    fixture.setup({ graph, editor })
    const viewportWidth = DEFAULT_WIDTH
    const viewportHeight = DEFAULT_HEIGHT
    const dpr = 1
    const grab = captureOverlayPass(
      ck,
      renderer,
      editor.state,
      graph,
      viewportWidth,
      viewportHeight,
      false,
      dpr,
    )
    await writeFile(join(OUT, `${fixture.name}.skp`), grab.picture)
    await writeFile(join(OUT, `${fixture.name}.direct.rgba`), grab.direct)
    await writeFile(
      join(OUT, `${fixture.name}.overlay.json`),
      overlayJSON(graph, editor.state, viewportWidth, viewportHeight, false, dpr, grab.width, grab.height)
    )
    manifest.push(`${fixture.name}\timage\t${grab.width}\t${grab.height}\n`)
    console.error(`${fixture.name} image ${grab.width}x${grab.height}`)
  }
  await writeFile(join(OUT, 'manifest.tsv'), manifest.join(''))
  console.error(`captured ${manifest.length} fixtures into ${OUT}`)
  renderer.destroy()
}

if (import.meta.main) {
  await main()
}
