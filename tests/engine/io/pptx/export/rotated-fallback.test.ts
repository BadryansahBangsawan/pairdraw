import { expect, test } from 'bun:test'

import { renderNodesToPPTX } from '@pairdraw/core/io'

import { makeGraph, makeSlideFrame, pageId, slideXML, stubRasterize, unzipPPTX } from './helpers'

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
    fills: [
      {
        type: 'GRADIENT_LINEAR',
        opacity: 1,
        visible: true,
        gradientStops: [
          { position: 0, color: { r: 1, g: 0, b: 0, a: 1 } },
          { position: 1, color: { r: 0, g: 0, b: 1, a: 1 } }
        ]
      }
    ]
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
