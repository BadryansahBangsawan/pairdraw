import { expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'
import { fromUint8Array } from 'js-base64'

import { svgFormat } from '@pairdraw/core/io/formats'
import { exportPDFDocument, planPDFPages } from '@pairdraw/core/io/formats/pdf'
import { initCanvasKit } from '@pairdraw/core/io/formats/raster'
import { computeContentBounds } from '@pairdraw/core/io/formats/raster'
import { prepareSVGImport, renderNodesToSVG, renderRegionSVG } from '@pairdraw/core/io/formats/svg'
import { SceneGraph } from '@pairdraw/scene-graph'
import { getWorldMatrix } from '@pairdraw/scene-graph/coordinate'
import Matrix from '@pairdraw/scene-graph/matrix'

const red = [
  { type: 'SOLID' as const, color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }
]

test('a slice SVG and PDF page are the page region under its box', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const frame = graph.createNode('FRAME', page.id, {
    name: 'Board',
    x: 100,
    y: 0,
    width: 50,
    height: 50
  })
  graph.createNode('RECTANGLE', frame.id, {
    name: 'Under',
    x: 0,
    y: 0,
    width: 50,
    height: 50,
    fills: red
  })
  graph.createNode('RECTANGLE', page.id, {
    name: 'Page under',
    x: 100,
    y: 0,
    width: 50,
    height: 50,
    fills: red
  })
  const slice = graph.createNode('SLICE', frame.id, {
    name: 'Cut',
    x: 10,
    y: 10,
    width: 20,
    height: 20
  })

  const svg = renderNodesToSVG(graph, page.id, [slice.id], { xmlDeclaration: false })
  expect(svg).toContain('clip-path')
  expect(svg).toContain('viewBox="0 0 20 20"')
  expect(svg).not.toContain('data-figma-slice')

  const [spec] = planPDFPages(graph, { mode: 'frames', ids: [slice.id], currentPageId: page.id })
  expect(spec?.clip).toMatchObject({ minX: 110, maxX: 130, minY: 10, maxY: 30 })
})

test('a slice PDF page is the clipped region under it', async () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const frame = graph.createNode('FRAME', page.id, {
    name: 'Board',
    x: 100,
    y: 0,
    width: 50,
    height: 50
  })
  graph.createNode('RECTANGLE', frame.id, { name: 'Under', width: 50, height: 50, fills: red })
  const slice = graph.createNode('SLICE', frame.id, {
    name: 'Cut',
    x: 10,
    y: 10,
    width: 20,
    height: 20
  })
  const [spec] = planPDFPages(graph, { mode: 'frames', ids: [slice.id], currentPageId: page.id })
  if (!spec) throw new Error('missing spec')
  const result = await exportPDFDocument(graph, [spec], { embedFonts: false })
  expect(new TextDecoder().decode(result?.data.slice(0, 5))).toBe('%PDF-')
  expect(result?.pages).toEqual([{ label: 'Cut', width: 20, height: 20 }])
})

test('parent SVG export and region SVG export skip nested slices', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const frame = graph.createNode('FRAME', page.id, {
    name: 'Board',
    x: 100,
    y: 0,
    width: 50,
    height: 50
  })
  graph.createNode('RECTANGLE', frame.id, {
    name: 'Under',
    x: 0,
    y: 0,
    width: 50,
    height: 50,
    fills: red
  })
  graph.createNode('SLICE', frame.id, {
    name: 'Cut',
    x: -20,
    y: 0,
    width: 20,
    height: 20,
    fills: [{ type: 'SOLID', color: { r: 0, g: 0, b: 1, a: 1 }, opacity: 1, visible: true }]
  })

  const frameSVG = renderNodesToSVG(graph, page.id, [frame.id], { xmlDeclaration: false })
  expect(frameSVG).not.toContain('#0000FF')
  expect(frameSVG).toContain('viewBox="0 0 50 50"')

  const regionSVG = renderRegionSVG(
    graph,
    page.id,
    { minX: 70, minY: 0, maxX: 150, maxY: 50 },
    { xmlDeclaration: false }
  )
  expect(regionSVG).not.toContain('#0000FF')
})

test('laid-out SVG slice export prepares adjusted image paints on layers under the slice', async () => {
  const ck = await initCanvasKit()
  const surface = ck.MakeSurface(4, 4)
  if (!surface) throw new Error('missing surface')
  surface.getCanvas().clear(ck.Color4f(0.5, 0.5, 0.5, 1))
  const snapshot = surface.makeImageSnapshot()
  const pngBytes = snapshot.encodeToBytes()
  snapshot.delete()
  surface.delete()
  if (!pngBytes) throw new Error('missing png')

  const graph = new SceneGraph()
  graph.images.set('img-1', pngBytes)
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  graph.createNode('RECTANGLE', page.id, {
    name: 'Photo',
    x: 0,
    y: 0,
    width: 20,
    height: 20,
    fills: [
      {
        type: 'IMAGE',
        color: { r: 0, g: 0, b: 0, a: 1 },
        imageHash: 'img-1',
        imageScaleMode: 'FILL',
        visible: true,
        opacity: 1,
        filters: { exposure: 0.5 }
      }
    ]
  })
  const slice = graph.createNode('SLICE', page.id, {
    name: 'Cut',
    x: 0,
    y: 0,
    width: 20,
    height: 20
  })

  const laidOut = expectDefined(
    await svgFormat.exportContent?.(
      { graph, target: { scope: 'selection', nodeIds: [slice.id] } },
      undefined,
      { canvasKit: ck }
    ),
    'laid out svg'
  )
  if (typeof laidOut.data !== 'string') throw new Error('expected svg string')
  expect(laidOut.data).toContain('<image ')
  const rawB64 = fromUint8Array(pngBytes)
  expect(laidOut.data).not.toContain(rawB64)
})

test('a document export ignores a top-level slice overhanging the content', async () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const board = graph.createNode('FRAME', page.id, {
    name: 'Board',
    x: 0,
    y: 0,
    width: 40,
    height: 40
  })
  graph.createNode('RECTANGLE', board.id, { name: 'Ink', width: 40, height: 40, fills: red })
  graph.createNode('SLICE', page.id, {
    name: 'Cut',
    x: -20,
    y: 0,
    width: 20,
    height: 20,
    fills: [{ type: 'SOLID', color: { r: 0, g: 0, b: 1, a: 1 }, opacity: 1, visible: true }]
  })

  const exported = await svgFormat.exportContent?.({ graph, target: { scope: 'document' } })
  if (typeof exported?.data !== 'string') throw new Error('missing svg')
  expect(exported.data).toContain('viewBox="0 0 40 40"')
  expect(exported.data).not.toContain('#0000FF')
})

test('exports a slice inside a 90° rotated parent with the rotated content under it', () => {
  const graph = new SceneGraph()
  const page = expectDefined(graph.getPages()[0], 'page')
  const frame = graph.createNode('FRAME', page.id, {
    name: 'Board',
    x: 100,
    y: 100,
    width: 200,
    height: 100,
    rotation: 90
  })
  const under = graph.createNode('RECTANGLE', frame.id, {
    name: 'Under',
    x: 20,
    y: 25,
    width: 40,
    height: 20,
    fills: red
  })
  const slice = graph.createNode('SLICE', frame.id, {
    name: 'RotatedCut',
    x: 10,
    y: 20,
    width: 60,
    height: 30
  })

  const bounds = expectDefined(computeContentBounds(graph, [slice.id]), 'slice bounds')
  const svg = expectDefined(
    renderNodesToSVG(graph, page.id, [slice.id], { xmlDeclaration: false }),
    'slice svg'
  )
  expect(svg).toContain('viewBox="0 0 30 60"')

  const imported = expectDefined(prepareSVGImport(svg), 'imported slice svg')
  const mapped = Matrix.mapPoints(getWorldMatrix(under, graph), [
    0,
    0,
    under.width,
    0,
    under.width,
    under.height,
    0,
    under.height
  ])
  const xs = mapped.filter((_, index) => index % 2 === 0).map((x) => x - bounds.minX)
  const ys = mapped.filter((_, index) => index % 2 === 1).map((y) => y - bounds.minY)
  expect(imported.contentBounds.x).toBeCloseTo(Math.min(...xs), 1)
  expect(imported.contentBounds.y).toBeCloseTo(Math.min(...ys), 1)
  expect(imported.contentBounds.width).toBeCloseTo(Math.max(...xs) - Math.min(...xs), 1)
  expect(imported.contentBounds.height).toBeCloseTo(Math.max(...ys) - Math.min(...ys), 1)
})

test('renderRegionSVG places a rotated top-level page child at its world transform', () => {
  const graph = new SceneGraph()
  const page = expectDefined(graph.getPages()[0], 'page')
  const rect = graph.createNode('RECTANGLE', page.id, {
    x: 50,
    y: 50,
    width: 80,
    height: 40,
    rotation: 45,
    fills: red
  })

  const region = { minX: 40, minY: 20, maxX: 140, maxY: 120 }
  const svg = expectDefined(
    renderRegionSVG(graph, page.id, region, { xmlDeclaration: false }),
    'region svg'
  )
  const imported = expectDefined(prepareSVGImport(svg), 'imported region svg')
  const mapped = Matrix.mapPoints(getWorldMatrix(rect, graph), [
    0,
    0,
    rect.width,
    0,
    rect.width,
    rect.height,
    0,
    rect.height
  ])
  const actual = (imported.paths[0]?.vectorNetwork.vertices ?? [])
    .map((point) => [Math.round(point.x * 10) / 10, Math.round(point.y * 10) / 10])
    .sort((a, b) => (a[0] ?? 0) - (b[0] ?? 0) || (a[1] ?? 0) - (b[1] ?? 0))
  const expected = [0, 2, 4, 6]
    .map((index) => [
      Math.round(((mapped[index] ?? 0) - region.minX) * 10) / 10,
      Math.round(((mapped[index + 1] ?? 0) - region.minY) * 10) / 10
    ])
    .sort((a, b) => (a[0] ?? 0) - (b[0] ?? 0) || (a[1] ?? 0) - (b[1] ?? 0))
  expect(actual).toHaveLength(4)
  for (let i = 0; i < 4; i++) {
    expect(actual[i]?.[0]).toBeCloseTo(expected[i]?.[0] ?? 0, 1)
    expect(actual[i]?.[1]).toBeCloseTo(expected[i]?.[1] ?? 0, 1)
  }
})
