import { expect, test } from 'bun:test'

import { renderNodesToPPTX } from '@pairdraw/core/io'
import type { Fill, SceneGraph } from '@pairdraw/scene-graph'

import {
  inches,
  makeGraph,
  makeSlideFrame,
  pageId,
  placements,
  slideXML,
  unzipPPTX
} from './helpers'

// These exports rasterize for real (no stub), so the PNG's pixel size shows the raster window.

const gradient: Fill = {
  type: 'GRADIENT_LINEAR',
  color: { r: 0, g: 0, b: 0, a: 1 },
  opacity: 1,
  visible: true,
  gradientStops: [
    { position: 0, color: { r: 1, g: 0, b: 0, a: 1 } },
    { position: 1, color: { r: 0, g: 0, b: 1, a: 1 } }
  ]
}

/** A 120x60 gradient rectangle at 50,40 inside a 300x200 group frame at 200,100 on a slide. */
async function exportNested(parent: { rotation?: number; flipX?: boolean }) {
  const graph: SceneGraph = makeGraph()
  const slide = makeSlideFrame(graph, 'Slide')
  const group = graph.createNode('FRAME', slide.id, {
    name: 'Turned Parent',
    x: 200,
    y: 100,
    width: 300,
    height: 200,
    fills: [],
    ...parent
  })
  graph.createNode('RECTANGLE', group.id, {
    name: 'Gradient',
    x: 50,
    y: 40,
    width: 120,
    height: 60,
    fills: [gradient]
  })
  const data = await renderNodesToPPTX(graph, pageId(graph), [slide.id])
  expect(data).not.toBeNull()
  const files = unzipPPTX(data ?? new Uint8Array())
  const xml = slideXML(files, 1)
  const pictures = xml.match(/<p:pic>[\s\S]*?<\/p:pic>/g) ?? []
  expect(pictures).toHaveLength(1)
  // pptxgenjs indents a picture's transform; `placements` reads it without whitespace.
  const [box] = placements(pictures[0].replace(/>\s+</g, '><'))
  const media = Object.entries(files).filter(
    ([name]) => name.startsWith('ppt/media/') && name.endsWith('.png')
  )
  expect(media).toHaveLength(1)
  const png = new DataView(media[0][1].buffer, media[0][1].byteOffset)
  return { box, pngWidth: png.getUint32(16), pngHeight: png.getUint32(20) }
}

test('a fallback inside a rotated parent is rasterized and placed at its world bounds', async () => {
  // Parent turned 30 degrees about its center (350,200): the child's world box is
  // 120cos30 + 60sin30 = 133.92 wide, 120sin30 + 60cos30 = 111.96 tall, centered at 330.36,154.02.
  const { box, pngWidth, pngHeight } = await exportNested({ rotation: 30 })
  expect(box.rot).toBe(0)
  expect(box.width).toBeCloseTo(inches(133.923), 3)
  expect(box.height).toBeCloseTo(inches(111.962), 3)
  expect(box.centerX).toBeCloseTo(inches(330.359), 3)
  expect(box.centerY).toBeCloseTo(inches(154.019), 3)
  // Rendered at the default fallback scale of 2.
  expect(pngWidth).toBe(268)
  expect(pngHeight).toBe(224)
})

test('a fallback inside a horizontally flipped parent is rasterized and placed mirrored', async () => {
  // Mirrored across the parent's vertical center line (x = 350): the child spans 330..450.
  const { box, pngWidth, pngHeight } = await exportNested({ flipX: true })
  expect(box.rot).toBe(0)
  expect(box.width).toBeCloseTo(inches(120), 3)
  expect(box.height).toBeCloseTo(inches(60), 3)
  expect(box.centerX).toBeCloseTo(inches(390), 3)
  expect(box.centerY).toBeCloseTo(inches(170), 3)
  expect(pngWidth).toBe(240)
  expect(pngHeight).toBe(120)
})
