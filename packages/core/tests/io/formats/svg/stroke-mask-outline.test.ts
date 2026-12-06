import { afterAll, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'
import { DOMParser } from '@xmldom/xmldom'

import { SkiaRenderer } from '@pairdraw/core/canvas'
import { createEditor } from '@pairdraw/core/editor'
import {
  comparePNGs,
  createCanvasKitRasterCodec,
  initCanvasKit,
  renderNodesToImage
} from '@pairdraw/core/io/formats/raster'
import { createSVGNodes } from '@pairdraw/core/io/formats/svg'
import { renderNodesToLaidOutSVG } from '@pairdraw/core/io/formats/svg/text/layout'
import { SceneGraph } from '@pairdraw/scene-graph'

const ck = await initCanvasKit()
const rasterCodec = createCanvasKitRasterCodec(ck)
// One renderer for the file, as the app paints: a per-test renderer would hide paint state a
// previous scene leaves behind.
const renderer = new SkiaRenderer(ck, expectDefined(ck.MakeSurface(1, 1)))
afterAll(() => renderer.destroy())

const solid = (r: number, g: number, b: number) => ({
  type: 'SOLID' as const,
  color: { r, g, b, a: 1 },
  opacity: 1,
  visible: true
})
const white = solid(1, 1, 1)
const red = solid(1, 0, 0)

function renderCanvasPNG(
  renderer: SkiaRenderer,
  graph: SceneGraph,
  pageId: string,
  nodeIds: string[]
) {
  return expectDefined(
    renderNodesToImage(ck, renderer, graph, pageId, nodeIds, {
      scale: 1,
      format: 'PNG',
      trimTransparent: false
    }),
    'canvas PNG'
  )
}

function renderSVGAsCanvasPNG(renderer: SkiaRenderer, svg: string) {
  const importedGraph = new SceneGraph()
  const importedPage = importedGraph.getPages()[0].id
  const root = expectDefined(createSVGNodes(importedGraph, importedPage, svg), 'imported SVG root')
  root.fills = []
  return renderCanvasPNG(renderer, importedGraph, importedPage, [root.id])
}

function expectSVGClipsLikeCanvas(
  renderer: SkiaRenderer,
  graph: SceneGraph,
  pageId: string,
  nodeIds: string[],
  svg: string
) {
  const canvasPNG = renderCanvasPNG(renderer, graph, pageId, nodeIds)
  const svgPNG = renderSVGAsCanvasPNG(renderer, svg)
  const comparison = expectDefined(comparePNGs(rasterCodec, canvasPNG, svgPNG))
  expect(comparison.changedPixels).toBe(0)
}

function exportLaidOut(
  renderer: SkiaRenderer,
  graph: SceneGraph,
  page: string,
  id: string
): Promise<string> {
  return renderNodesToLaidOutSVG(graph, page, [id], { xmlDeclaration: false }, ck, renderer).then(
    (svg) => expectDefined(svg, 'exported SVG')
  )
}

/** A frame with a vector mask and one masked red layer, as the masked run draws it. */
function maskedFrame(buildMask: (graph: SceneGraph, frameId: string) => void) {
  const graph = new SceneGraph()
  const page = graph.getPages()[0].id
  const frame = graph.createNode('FRAME', page, { width: 200, height: 200, fills: [] })
  buildMask(graph, frame.id)
  graph.createNode('RECTANGLE', frame.id, { width: 200, height: 200, fills: [red] })
  return { graph, page, frameId: frame.id }
}

test('a stroke-only rectangle mask keeps its round join', async () => {
  const { graph, page, frameId } = maskedFrame((g, f) => {
    g.createNode('RECTANGLE', f, {
      name: 'Round join mask',
      x: 40,
      y: 40,
      width: 120,
      height: 120,
      isMask: true,
      maskType: 'VECTOR',
      fills: [],
      strokes: [
        {
          type: 'SOLID',
          color: { r: 0, g: 0, b: 0, a: 1 },
          weight: 20,
          opacity: 1,
          visible: true,
          align: 'OUTSIDE',
          join: 'ROUND'
        }
      ]
    })
  })
  const svg = await exportLaidOut(renderer, graph, page, frameId)
  const doc = new DOMParser().parseFromString(svg, 'image/svg+xml')
  expect(doc.getElementsByTagName('clipPath')).toHaveLength(1)
  expectSVGClipsLikeCanvas(renderer, graph, page, [frameId], svg)
})

test('a stroke-only boolean mask clips to its band without the operands behind it', async () => {
  const editor = createEditor()
  const page = editor.state.currentPageId
  const frame = editor.graph.createNode('FRAME', page, { width: 200, height: 200, fills: [] })
  const outer = editor.graph.createNode('RECTANGLE', frame.id, {
    x: 20,
    y: 20,
    width: 100,
    height: 100,
    fills: [white]
  })
  const inner = editor.graph.createNode('RECTANGLE', frame.id, {
    x: 45,
    y: 45,
    width: 50,
    height: 50,
    fills: [white]
  })
  editor.select([outer.id, inner.id])
  const created = expectDefined(editor.booleanOperationSelected('SUBTRACT'), 'boolean')
  const boolId = typeof created === 'string' ? created : created.id
  editor.graph.updateNode(boolId, {
    isMask: true,
    maskType: 'VECTOR',
    fills: [],
    strokes: [
      {
        type: 'SOLID',
        color: { r: 0, g: 0, b: 0, a: 1 },
        weight: 20,
        opacity: 1,
        visible: true,
        align: 'CENTER'
      }
    ]
  })
  editor.graph.createNode('RECTANGLE', frame.id, { width: 200, height: 200, fills: [red] })

  // No booleanPath option: the stroke outline resolves the boolean result on its own.
  const svg = await exportLaidOut(renderer, editor.graph, page, frame.id)
  const doc = new DOMParser().parseFromString(svg, 'image/svg+xml')
  expect(doc.getElementsByTagName('clipPath')).toHaveLength(1)
  const clipPath = expectDefined(doc.getElementsByTagName('clipPath')[0], 'clipPath')
  expect(Array.from(clipPath.childNodes).filter((node) => node.nodeType === 1)).toHaveLength(1)
  expectSVGClipsLikeCanvas(renderer, editor.graph, page, [frame.id], svg)
})

test('a line mask with no opacity adds nothing to the clip', async () => {
  const { graph, page, frameId } = maskedFrame((g, f) => {
    g.createNode('ELLIPSE', f, {
      name: 'Ellipse mask',
      x: 20,
      y: 20,
      width: 160,
      height: 160,
      isMask: true,
      maskType: 'VECTOR',
      fills: [],
      strokes: [
        {
          type: 'SOLID',
          color: { r: 0, g: 0, b: 0, a: 1 },
          weight: 20,
          opacity: 1,
          visible: true,
          align: 'CENTER'
        }
      ]
    })
    g.createNode('LINE', f, {
      name: 'Invisible line mask',
      x: 10,
      y: 100,
      width: 180,
      height: 0,
      isMask: true,
      maskType: 'VECTOR',
      fills: [],
      strokes: [
        {
          type: 'SOLID',
          color: { r: 0, g: 0, b: 0, a: 1 },
          weight: 20,
          opacity: 0,
          visible: true,
          align: 'CENTER'
        }
      ]
    })
  })
  const svg = await exportLaidOut(renderer, graph, page, frameId)
  expectSVGClipsLikeCanvas(renderer, graph, page, [frameId], svg)
})

test('a zero-weight line mask adds no band to the clip', async () => {
  const { graph, page, frameId } = maskedFrame((g, f) => {
    g.createNode('ELLIPSE', f, {
      name: 'Ellipse mask',
      x: 20,
      y: 20,
      width: 160,
      height: 160,
      isMask: true,
      maskType: 'VECTOR',
      fills: [],
      strokes: [
        {
          type: 'SOLID',
          color: { r: 0, g: 0, b: 0, a: 1 },
          weight: 20,
          opacity: 1,
          visible: true,
          align: 'CENTER'
        }
      ]
    })
    g.createNode('LINE', f, {
      name: 'Zero-weight line mask',
      x: 10,
      y: 100,
      width: 180,
      height: 0,
      isMask: true,
      maskType: 'VECTOR',
      fills: [],
      strokes: [
        {
          type: 'SOLID',
          color: { r: 0, g: 0, b: 0, a: 1 },
          weight: 0,
          opacity: 1,
          visible: true,
          align: 'CENTER'
        }
      ]
    })
  })
  const svg = await exportLaidOut(renderer, graph, page, frameId)
  const doc = new DOMParser().parseFromString(svg, 'image/svg+xml')
  const clipPath = expectDefined(doc.getElementsByTagName('clipPath')[0], 'clipPath')
  const shapes = Array.from(clipPath.childNodes).filter((node) => node.nodeType === 1)
  expect(shapes).toHaveLength(1)
})
