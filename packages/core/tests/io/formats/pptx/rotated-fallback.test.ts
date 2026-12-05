import { expect, test } from 'bun:test'

import { renderNodesToPPTX } from '@pairdraw/core/io'

import {
  gradientFill,
  inches,
  makeGraph,
  makeSlideFrame,
  pageId,
  picBox,
  slideXML,
  solidFill,
  stubRasterize,
  unzipPPTX
} from './helpers'

test('rotated fallback shapes are not double-rotated in PowerPoint', async () => {
  const graph = makeGraph()
  const frame = makeSlideFrame(graph, 'Slide')
  graph.createNode('RECTANGLE', frame.id, {
    name: 'Rotated Gradient',
    x: 200,
    y: 200,
    width: 200,
    height: 40,
    rotation: 45,
    fills: [gradientFill()]
  })

  // `renderNodesToImage` (used by `makeIsolatedRasterize`) renders the node in its world-space
  // axis-aligned bounding box (already rotated). Placing that image with `rot="2700000"` (45 deg)
  // rotates it a second time and squishes the AABB into the unrotated 200x40 box.
  const data = await renderNodesToPPTX(graph, pageId(graph), [frame.id], {
    rasterize: stubRasterize
  })
  expect(data).not.toBeNull()
  if (!data) return

  const xml = slideXML(unzipPPTX(data), 1)
  const picMatch = xml.match(/<p:pic>[\s\S]*?<\/p:pic>/)
  expect(picMatch).not.toBeNull()
  const rotMatch = picMatch?.[0].match(/<a:xfrm[^>]*\srot="(-?\d+)"/)
  expect(rotMatch).toBeNull()
})

test('0-degree fallback shape keeps its exact box, aspect ratio, and zero rotation', async () => {
  const graph = makeGraph()
  const frame = makeSlideFrame(graph, 'Slide')
  graph.createNode('RECTANGLE', frame.id, {
    name: 'Upright Gradient',
    x: 200,
    y: 200,
    width: 200,
    height: 40,
    rotation: 0,
    fills: [gradientFill()]
  })

  const data = await renderNodesToPPTX(graph, pageId(graph), [frame.id], {
    rasterize: stubRasterize
  })
  expect(data).not.toBeNull()
  if (!data) return

  const box = picBox(slideXML(unzipPPTX(data), 1))
  expect(box.rot).toBeNull()
  expect(box.flipH).toBe(false)
  expect(box.x).toBeCloseTo(inches(200), 3)
  expect(box.y).toBeCloseTo(inches(200), 3)
  expect(box.width).toBeCloseTo(inches(200), 3)
  expect(box.height).toBeCloseTo(inches(40), 3)
  expect(box.centerX).toBeCloseTo(inches(300), 3)
  expect(box.centerY).toBeCloseTo(inches(220), 3)
  expect(box.width / box.height).toBeCloseTo(200 / 40, 3)
})

test('45-degree fallback shape places its rotated AABB unrotated at its real aspect ratio', async () => {
  const graph = makeGraph()
  const frame = makeSlideFrame(graph, 'Slide')
  graph.createNode('RECTANGLE', frame.id, {
    name: 'Rotated 45 Gradient',
    x: 200,
    y: 200,
    width: 200,
    height: 40,
    rotation: 45,
    fills: [gradientFill()]
  })

  const data = await renderNodesToPPTX(graph, pageId(graph), [frame.id], {
    rasterize: stubRasterize
  })
  expect(data).not.toBeNull()
  if (!data) return

  const aabbSize = 120 * Math.SQRT2
  const box = picBox(slideXML(unzipPPTX(data), 1))
  expect(box.rot).toBeNull()
  expect(box.flipH).toBe(false)
  expect(box.centerX).toBeCloseTo(inches(300), 3)
  expect(box.centerY).toBeCloseTo(inches(220), 3)
  expect(box.width).toBeCloseTo(inches(aabbSize), 3)
  expect(box.height).toBeCloseTo(inches(aabbSize), 3)
  expect(box.width / box.height).toBeCloseTo(1, 3)
})

test('90-degree fallback shape swaps dimensions unrotated at its real aspect ratio', async () => {
  const graph = makeGraph()
  const frame = makeSlideFrame(graph, 'Slide')
  graph.createNode('RECTANGLE', frame.id, {
    name: 'Rotated 90 Gradient',
    x: 200,
    y: 200,
    width: 200,
    height: 40,
    rotation: 90,
    fills: [gradientFill()]
  })

  const data = await renderNodesToPPTX(graph, pageId(graph), [frame.id], {
    rasterize: stubRasterize
  })
  expect(data).not.toBeNull()
  if (!data) return

  const box = picBox(slideXML(unzipPPTX(data), 1))
  expect(box.rot).toBeNull()
  expect(box.flipH).toBe(false)
  expect(box.centerX).toBeCloseTo(inches(300), 3)
  expect(box.centerY).toBeCloseTo(inches(220), 3)
  expect(box.width).toBeCloseTo(inches(40), 3)
  expect(box.height).toBeCloseTo(inches(200), 3)
  expect(box.width / box.height).toBeCloseTo(40 / 200, 3)
})

test('fallback shape with a drop shadow expands its picture box to include shadow padding', async () => {
  const graph = makeGraph()
  const frame = makeSlideFrame(graph, 'Slide')
  graph.createNode('RECTANGLE', frame.id, {
    name: 'Shadowed Gradient',
    x: 200,
    y: 200,
    width: 200,
    height: 100,
    rotation: 0,
    fills: [gradientFill()],
    effects: [
      {
        type: 'DROP_SHADOW',
        color: { r: 0, g: 0, b: 0, a: 0.5 },
        offset: { x: 10, y: 20 },
        radius: 12,
        spread: 4,
        visible: true
      }
    ]
  })

  const data = await renderNodesToPPTX(graph, pageId(graph), [frame.id], {
    rasterize: stubRasterize
  })
  expect(data).not.toBeNull()
  if (!data) return

  // blur (12) + spread (4) = 16 on all sides, plus +10 right and +20 bottom from offset:
  // minX = 200 - 16 = 184, maxX = 400 + 26 = 426 (width = 242)
  // minY = 200 - 16 = 184, maxY = 300 + 36 = 336 (height = 152)
  const box = picBox(slideXML(unzipPPTX(data), 1))
  expect(box.rot).toBeNull()
  expect(box.flipH).toBe(false)
  expect(box.x).toBeCloseTo(inches(184), 3)
  expect(box.y).toBeCloseTo(inches(184), 3)
  expect(box.width).toBeCloseTo(inches(242), 3)
  expect(box.height).toBeCloseTo(inches(152), 3)
  expect(box.centerX).toBeCloseTo(inches(305), 3)
  expect(box.centerY).toBeCloseTo(inches(260), 3)
  expect(box.width / box.height).toBeCloseTo(242 / 152, 3)
})

test('paint-only slide frame background ignores overflowing children in its visual bounds', async () => {
  const graph = makeGraph()
  const frame = graph.createNode('FRAME', pageId(graph), {
    name: 'Gradient Slide',
    width: 1280,
    height: 720,
    clipsContent: false,
    fills: [gradientFill()]
  })
  graph.createNode('RECTANGLE', frame.id, {
    name: 'Overflowing Child',
    x: 1200,
    y: 100,
    width: 200,
    height: 100,
    fills: [solidFill(1, 0, 0)]
  })

  const data = await renderNodesToPPTX(graph, pageId(graph), [frame.id], {
    rasterize: stubRasterize
  })
  expect(data).not.toBeNull()
  if (!data) return

  const box = picBox(slideXML(unzipPPTX(data), 1))
  expect(box.rot).toBeNull()
  expect(box.x).toBeCloseTo(0, 3)
  expect(box.y).toBeCloseTo(0, 3)
  expect(box.width).toBeCloseTo(inches(1280), 3)
  expect(box.height).toBeCloseTo(inches(720), 3)
})
