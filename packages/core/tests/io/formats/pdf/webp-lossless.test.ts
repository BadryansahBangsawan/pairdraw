import { expect, test } from 'bun:test'

import { toUint8Array } from 'js-base64'

import { SceneGraph } from '@pairdraw/scene-graph'
import { computeImageHash } from '@pairdraw/scene-graph/images'

import { planPDFPages, renderPagesToPDFDetailed } from '#core/io/formats/pdf'

// Minimal valid 1x1 lossless WebP (RIFF....WEBPVP8L...).
const LOSSLESS_WEBP_1X1 = toUint8Array('UklGRh4AAABXRUJQVlA4TBEAAAAvAAAAAAfQ//73v/+BiOh/AAA=')

test('exports a PDF containing a lossless WebP (VP8L) image fill', async () => {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const hash = computeImageHash(LOSSLESS_WEBP_1X1)
  graph.images.set(hash, LOSSLESS_WEBP_1X1)
  graph.createNode('RECTANGLE', pageId, {
    width: 40,
    height: 40,
    fills: [{ type: 'IMAGE', imageHash: hash, imageScaleMode: 'FILL', opacity: 1, visible: true }]
  })

  const specs = planPDFPages(graph, { mode: 'single', currentPageId: pageId })
  const result = await renderPagesToPDFDetailed(graph, specs)
  expect(result).not.toBeNull()
  const pdfText = new TextDecoder('latin1').decode(result?.data)
  expect(pdfText).toContain('/Subtype /Image')
})
