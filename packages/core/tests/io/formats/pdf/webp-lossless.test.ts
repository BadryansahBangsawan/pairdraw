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

// 37x21 lossless WebP (RIFF....WEBPVP8L...).
const LOSSLESS_WEBP_37X21 = toUint8Array('UklGRhwAAABXRUJQVlA4TA8AAAAvJAAFAAcQ/Y/+ByKi/wEA')

function exportSingleImagePDF(bytes: Uint8Array) {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const hash = computeImageHash(bytes)
  graph.images.set(hash, bytes)
  graph.createNode('RECTANGLE', pageId, {
    width: 40,
    height: 40,
    fills: [
      {
        type: 'IMAGE',
        color: { r: 0, g: 0, b: 0, a: 1 },
        imageHash: hash,
        imageScaleMode: 'FILL',
        opacity: 1,
        visible: true
      }
    ]
  })
  const specs = planPDFPages(graph, { mode: 'single', currentPageId: pageId })
  return renderPagesToPDFDetailed(graph, specs)
}

test('embeds a non-1x1 lossless WebP (VP8L) with its decoded pixel dimensions', async () => {
  const result = await exportSingleImagePDF(LOSSLESS_WEBP_37X21)
  expect(result).not.toBeNull()
  const pdfText = new TextDecoder('latin1').decode(result?.data)
  expect(pdfText).toContain('/Subtype /Image')
  expect(pdfText).toContain('/Width 37')
  expect(pdfText).toContain('/Height 21')
})

test('fails loudly instead of silently dropping an unreadable WebP chunk', async () => {
  const unknownChunkWebp = new TextEncoder().encode(
    'RIFF\x18\x00\x00\x00WEBPXXXX\x0c\x00\x00\x00123456789012'
  )
  await expect(exportSingleImagePDF(unknownChunkWebp)).rejects.toThrow(/WebP/i)
  expect('Image' in globalThis).toBe(false)
})

test('fails loudly on a VP8L WebP with an invalid signature byte', async () => {
  const badSignature = new Uint8Array(LOSSLESS_WEBP_1X1)
  badSignature[20] = 0x00
  await expect(exportSingleImagePDF(badSignature)).rejects.toThrow(/WebP/i)
})

test('fails loudly on a truncated VP8L WebP header', async () => {
  const truncated = LOSSLESS_WEBP_1X1.slice(0, 24)
  await expect(exportSingleImagePDF(truncated)).rejects.toThrow(/WebP/i)
})

test('fails loudly when a WebP has a valid VP8L header but unreadable payload', async () => {
  const corruptedPayload = new Uint8Array(LOSSLESS_WEBP_37X21)
  corruptedPayload.fill(0xff, 25)
  await expect(exportSingleImagePDF(corruptedPayload)).rejects.toThrow()
})
