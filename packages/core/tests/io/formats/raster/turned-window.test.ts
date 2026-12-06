import { expect, setDefaultTimeout, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { SkiaRenderer } from '@pairdraw/core/canvas'
import {
  initCanvasKit,
  renderNodesToImage,
  renderRegionToImage
} from '@pairdraw/core/io/formats/raster'
import {
  computeContentBounds,
  selectionRenderGraph,
  sliceRegion
} from '@pairdraw/core/io/formats/raster/render'
import { SceneGraph, type Effect } from '@pairdraw/scene-graph'
import type { VisualBounds } from '@pairdraw/scene-graph/geometry'

setDefaultTimeout(60_000)

const ck = await initCanvasKit()
const WHITE = { r: 1, g: 1, b: 1, a: 1 }
const PAGE: VisualBounds = { minX: -100, minY: -100, maxX: 700, maxY: 700 }
const RED = [
  { type: 'SOLID' as const, color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }
]

function shadow(x: number, y: number, radius = 0, spread = 0): Effect {
  return {
    type: 'DROP_SHADOW',
    color: { r: 0, g: 0, b: 0, a: 1 },
    offset: { x, y },
    radius,
    spread,
    visible: true,
    blendMode: 'NORMAL',
    showShadowBehindNode: true
  }
}

/** The page area the renderer really paints, found in its pixels over a white page. */
async function drawnBounds(graph: SceneGraph, pageId: string): Promise<VisualBounds> {
  const png = expectDefined(
    await renderRegionToImage(ck, graph, pageId, PAGE, 1, { pageColor: WHITE }),
    'region png'
  )
  const image = expectDefined(ck.MakeImageFromEncoded(png), 'image')
  const width = image.width()
  const height = image.height()
  const pixels = expectDefined(
    image.readPixels(0, 0, {
      alphaType: ck.AlphaType.Unpremul,
      colorType: ck.ColorType.RGBA_8888,
      colorSpace: ck.ColorSpace.SRGB,
      width,
      height
    }),
    'pixels'
  )
  image.delete()
  let minX = width
  let minY = height
  let maxX = -1
  let maxY = -1
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const at = (y * width + x) * 4
      const touched = [0, 1, 2].some((channel) => (pixels[at + channel] ?? 255) < 250)
      if (!touched) continue
      minX = Math.min(minX, x)
      minY = Math.min(minY, y)
      maxX = Math.max(maxX, x + 1)
      maxY = Math.max(maxY, y + 1)
    }
  }
  return {
    minX: PAGE.minX + minX,
    minY: PAGE.minY + minY,
    maxX: PAGE.minX + maxX,
    maxY: PAGE.minY + maxY
  }
}

/** The page area `renderNodesToImage` exports for `nodeId`. */
function exportWindow(graph: SceneGraph, nodeId: string): VisualBounds {
  const prepared = expectDefined(selectionRenderGraph(graph, [nodeId]), 'render graph')
  return expectDefined(computeContentBounds(prepared.graph, [nodeId]), 'window')
}

function expectWithinPixel(actual: VisualBounds, expected: VisualBounds) {
  for (const side of ['minX', 'minY', 'maxX', 'maxY'] as const) {
    expect(Math.abs(actual[side] - expected[side])).toBeLessThanOrEqual(1)
  }
}

function pageGraph() {
  const graph = new SceneGraph()
  const page = expectDefined(graph.getPages()[0], 'page')
  return { graph, pageId: page.id }
}

/** A red 120 by 60 rectangle at 50,40 casting a hard shadow 30 right and 10 down. */
function shadowedRect(
  graph: SceneGraph,
  parentId: string,
  turn: { rotation?: number; flipX?: boolean; flipY?: boolean },
  effect = shadow(30, 10)
) {
  return graph.createNode('RECTANGLE', parentId, {
    x: 50,
    y: 40,
    width: 120,
    height: 60,
    fills: RED,
    effects: [effect],
    ...turn
  })
}

/** An empty, non-clipping 200 by 200 frame at 300,100 that draws nothing itself. */
function emptyFrame(
  graph: SceneGraph,
  parentId: string,
  turn: { rotation?: number; flipX?: boolean; flipY?: boolean },
  at = { x: 300, y: 100 }
) {
  return graph.createNode('FRAME', parentId, {
    ...at,
    width: 200,
    height: 200,
    fills: [],
    clipsContent: false,
    ...turn
  })
}

async function expectWindowMatchesDrawing(graph: SceneGraph, pageId: string, nodeId: string) {
  const drawn = await drawnBounds(graph, pageId)
  expectWithinPixel(exportWindow(graph, nodeId), drawn)
  return drawn
}

test('a shadow on an unturned layer is exported where it is drawn', async () => {
  const { graph, pageId } = pageGraph()
  const rect = shadowedRect(graph, pageId, {})
  const drawn = await expectWindowMatchesDrawing(graph, pageId, rect.id)
  expectWithinPixel(drawn, { minX: 50, minY: 40, maxX: 200, maxY: 110 })
})

test('a shadow on a turned layer turns with it in the export', async () => {
  const { graph, pageId } = pageGraph()
  const rect = shadowedRect(graph, pageId, { rotation: 90 })
  const drawn = await expectWindowMatchesDrawing(graph, pageId, rect.id)
  expectWithinPixel(drawn, { minX: 70, minY: 10, maxX: 140, maxY: 160 })
})

test('a shadow on a flipped layer flips with it in the export', async () => {
  for (const flip of [{ flipX: true }, { flipY: true }]) {
    const { graph, pageId } = pageGraph()
    const rect = shadowedRect(graph, pageId, flip)
    await expectWindowMatchesDrawing(graph, pageId, rect.id)
  }
})

test('a shadow on a turned and flipped layer is exported where it is drawn', async () => {
  const { graph, pageId } = pageGraph()
  const rect = shadowedRect(graph, pageId, { rotation: 30, flipX: true })
  await expectWindowMatchesDrawing(graph, pageId, rect.id)
})

test('a shadow on a layer in a turned or flipped parent is exported where it is drawn', async () => {
  for (const turn of [{ rotation: 90 }, { flipX: true }, { rotation: -60 }]) {
    const { graph, pageId } = pageGraph()
    const frame = emptyFrame(graph, pageId, turn)
    const rect = shadowedRect(graph, frame.id, {})
    await expectWindowMatchesDrawing(graph, pageId, rect.id)
  }
})

test('a shadow two turned parents deep is exported where it is drawn', async () => {
  const { graph, pageId } = pageGraph()
  const outer = emptyFrame(graph, pageId, { rotation: 90 })
  const inner = emptyFrame(graph, outer.id, { flipX: true, rotation: 20 }, { x: 10, y: 0 })
  const rect = shadowedRect(graph, inner.id, { rotation: 15 })
  await expectWindowMatchesDrawing(graph, pageId, rect.id)
})

test('a shadow spread grows square with the turned layer in the export', async () => {
  const { graph, pageId } = pageGraph()
  const rect = shadowedRect(graph, pageId, { rotation: 45 }, shadow(0, 0, 0, 8))
  await expectWindowMatchesDrawing(graph, pageId, rect.id)
})

test('a blurred shadow on a turned layer gets the margins it gets unturned', async () => {
  const blurred = shadow(30, 10, 8)
  const turned = pageGraph()
  const turnedRect = shadowedRect(turned.graph, turned.pageId, { rotation: 90 }, blurred)
  // The same drawing without a turn: the box stands 60 by 120 and the shadow falls 10 left, 30 down.
  const upright = pageGraph()
  const uprightRect = upright.graph.createNode('RECTANGLE', upright.pageId, {
    x: 80,
    y: 10,
    width: 60,
    height: 120,
    fills: RED,
    effects: [shadow(-10, 30, 8)]
  })

  expectWithinPixel(
    await drawnBounds(turned.graph, turned.pageId),
    await drawnBounds(upright.graph, upright.pageId)
  )
  expectWithinPixel(
    exportWindow(turned.graph, turnedRect.id),
    exportWindow(upright.graph, uprightRect.id)
  )
})

test('children overflowing a turned frame are exported where they are drawn', async () => {
  for (const turn of [{ rotation: 45 }, { flipX: true, rotation: 30 }]) {
    const { graph, pageId } = pageGraph()
    const frame = graph.createNode('FRAME', pageId, {
      x: 200,
      y: 150,
      width: 150,
      height: 100,
      fills: RED,
      clipsContent: false,
      ...turn
    })
    graph.createNode('RECTANGLE', frame.id, { x: 100, y: 60, width: 120, height: 90, fills: RED })
    await expectWindowMatchesDrawing(graph, pageId, frame.id)
  }
})

test('children overflowing a frame in a turned parent are exported where they are drawn', async () => {
  const { graph, pageId } = pageGraph()
  const outer = emptyFrame(graph, pageId, { rotation: 90 })
  const frame = graph.createNode('FRAME', outer.id, {
    x: 20,
    y: 20,
    width: 100,
    height: 80,
    fills: RED,
    clipsContent: false,
    rotation: 30
  })
  graph.createNode('RECTANGLE', frame.id, { x: 70, y: 50, width: 90, height: 60, fills: RED })
  await expectWindowMatchesDrawing(graph, pageId, frame.id)
})

test('a shadowed child overflowing a turned frame is exported where it is drawn', async () => {
  const { graph, pageId } = pageGraph()
  const frame = graph.createNode('FRAME', pageId, {
    x: 250,
    y: 150,
    width: 120,
    height: 80,
    fills: RED,
    clipsContent: false,
    rotation: 40
  })
  graph.createNode('RECTANGLE', frame.id, {
    x: 90,
    y: 50,
    width: 80,
    height: 50,
    fills: RED,
    effects: [shadow(25, 15)],
    rotation: -15
  })
  await expectWindowMatchesDrawing(graph, pageId, frame.id)
})

/** The 1x export width of `nodeId`, as `renderNodesToImage` sizes it. */
function exportedWidth(graph: SceneGraph, nodeId: string): number {
  const surface = expectDefined(ck.MakeSurface(1, 1), 'surface')
  const renderer = new SkiaRenderer(ck, surface)
  try {
    const png = expectDefined(
      renderNodesToImage(ck, renderer, graph, graph.getPages()[0]?.id ?? '', [nodeId], {
        scale: 1,
        format: 'PNG'
      }),
      'png'
    )
    const image = expectDefined(ck.MakeImageFromEncoded(png), 'image')
    const width = image.width()
    image.delete()
    return width
  } finally {
    renderer.destroy()
  }
}

// Earlier releases measured this layer exactly 22 wide; a 22.000000000000004 window exports 23 px.
test('an unturned layer with fractional sizes keeps its exact export width', () => {
  const decimalShadow = shadow(-3.3, 0, 1.3, 8)
  const { graph, pageId } = pageGraph()
  const rect = graph.createNode('RECTANGLE', pageId, {
    x: 0.1,
    width: 0.1,
    height: 10,
    fills: RED,
    effects: [decimalShadow]
  })
  const frame = graph.createNode('FRAME', pageId, { x: 0.1, width: 0.1, height: 10, fills: [] })
  const child = graph.createNode('RECTANGLE', frame.id, {
    width: 0.1,
    height: 10,
    fills: RED,
    effects: [decimalShadow]
  })

  for (const nodeId of [rect.id, frame.id]) {
    const window = exportWindow(graph, nodeId)
    expect(window.maxX - window.minX).toBe(22)
    expect(exportedWidth(graph, nodeId)).toBe(22)
  }

  const childWindow = expectDefined(computeContentBounds(graph, [child.id]), 'child window')
  expect(childWindow.maxX - childWindow.minX).toBe(22)
})

test('computeContentBounds on source graph measures a shadow child inside a 30° rotated frame', async () => {
  const { graph, pageId } = pageGraph()
  const frame = emptyFrame(graph, pageId, { rotation: 30 })
  const rect = shadowedRect(graph, frame.id, {})
  const drawn = await drawnBounds(graph, pageId)
  expectWithinPixel(expectDefined(computeContentBounds(graph, [rect.id]), 'bounds'), drawn)
})

test('computeContentBounds on source graph measures a shadow child inside a flipX frame', async () => {
  const { graph, pageId } = pageGraph()
  const frame = emptyFrame(graph, pageId, { flipX: true })
  const rect = shadowedRect(graph, frame.id, {})
  const drawn = await drawnBounds(graph, pageId)
  expectWithinPixel(expectDefined(computeContentBounds(graph, [rect.id]), 'bounds'), drawn)
})

test('computeContentBounds on source graph measures a shadow child two turned parents deep', async () => {
  const { graph, pageId } = pageGraph()
  const outer = emptyFrame(graph, pageId, { rotation: 90 })
  const inner = emptyFrame(graph, outer.id, { flipX: true, rotation: 20 }, { x: 10, y: 0 })
  const rect = shadowedRect(graph, inner.id, { rotation: 15 })
  const drawn = await drawnBounds(graph, pageId)
  expectWithinPixel(expectDefined(computeContentBounds(graph, [rect.id]), 'bounds'), drawn)
})

test('sliceRegion measures a slice inside a 90° rotated frame', () => {
  const { graph, pageId } = pageGraph()
  const frame = graph.createNode('FRAME', pageId, {
    x: 100,
    y: 100,
    width: 200,
    height: 100,
    rotation: 90
  })
  const slice = graph.createNode('SLICE', frame.id, {
    x: 10,
    y: 20,
    width: 60,
    height: 30
  })
  const region = expectDefined(sliceRegion(graph, [slice.id]), 'slice region')
  expect(region.minX).toBeCloseTo(200, 6)
  expect(region.minY).toBeCloseTo(60, 6)
  expect(region.maxX).toBeCloseTo(230, 6)
  expect(region.maxY).toBeCloseTo(120, 6)
})

async function expectExportedLineMatchesDrawn(graph: SceneGraph, pageId: string, lineId: string) {
  const drawn = await drawnBounds(graph, pageId)
  const window = exportWindow(graph, lineId)
  const source = expectDefined(computeContentBounds(graph, [lineId]), 'source line bounds')
  expect(window.minX).toBeCloseTo(source.minX, 6)
  expect(window.minY).toBeCloseTo(source.minY, 6)
  expect(window.maxX).toBeCloseTo(source.maxX, 6)
  expect(window.maxY).toBeCloseTo(source.maxY, 6)

  const surface = expectDefined(ck.MakeSurface(1, 1), 'surface')
  const renderer = new SkiaRenderer(ck, surface)
  try {
    const png = expectDefined(
      renderNodesToImage(ck, renderer, graph, pageId, [lineId], {
        scale: 1,
        format: 'PNG'
      }),
      'line png'
    )
    const image = expectDefined(ck.MakeImageFromEncoded(png), 'image')
    const width = image.width()
    const height = image.height()
    const pixels = expectDefined(
      image.readPixels(0, 0, {
        alphaType: ck.AlphaType.Unpremul,
        colorType: ck.ColorType.RGBA_8888,
        colorSpace: ck.ColorSpace.SRGB,
        width,
        height
      }),
      'pixels'
    )
    image.delete()
    let minX = width
    let minY = height
    let maxX = -1
    let maxY = -1
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        if ((pixels[(y * width + x) * 4 + 3] ?? 0) <= 10) continue
        minX = Math.min(minX, x)
        minY = Math.min(minY, y)
        maxX = Math.max(maxX, x + 1)
        maxY = Math.max(maxY, y + 1)
      }
    }
    expectWithinPixel(
      {
        minX: window.minX + minX,
        minY: window.minY + minY,
        maxX: window.minX + maxX,
        maxY: window.minY + maxY
      },
      drawn
    )
  } finally {
    renderer.destroy()
  }
}

test('a line inside a rotated or flipped parent is exported where it is drawn', async () => {
  for (const turn of [{ rotation: 90 }, { flipX: true }, { rotation: 30, flipX: true }]) {
    const { graph, pageId } = pageGraph()
    const frame = emptyFrame(graph, pageId, turn)
    const line = graph.createNode('LINE', frame.id, {
      x: 20,
      y: 30,
      width: 80,
      height: 0,
      strokeWeight: 4,
      strokes: [
        {
          type: 'SOLID',
          color: { r: 1, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          weight: 4,
          align: 'CENTER'
        }
      ]
    })
    await expectExportedLineMatchesDrawn(graph, pageId, line.id)
  }
})

test('a rotated and flipped line inside a turned parent is exported where it is drawn', async () => {
  const cases = [
    { parent: { rotation: 90 }, line: { rotation: 25, flipX: true } },
    { parent: { flipX: true }, line: { rotation: -35, flipY: true } },
    { parent: { rotation: 30, flipX: true }, line: { rotation: 25, flipX: true } },
    { parent: { rotation: 30, flipY: true }, line: { rotation: 40, flipX: true, flipY: true } }
  ]
  for (const { parent, line: lineTurn } of cases) {
    const { graph, pageId } = pageGraph()
    const frame = emptyFrame(graph, pageId, parent)
    const line = graph.createNode('LINE', frame.id, {
      x: 20,
      y: 30,
      width: 80,
      height: 0,
      strokeWeight: 4,
      strokes: [
        {
          type: 'SOLID',
          color: { r: 1, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          weight: 4,
          align: 'CENTER'
        }
      ],
      ...lineTurn
    })
    await expectExportedLineMatchesDrawn(graph, pageId, line.id)
  }
})
