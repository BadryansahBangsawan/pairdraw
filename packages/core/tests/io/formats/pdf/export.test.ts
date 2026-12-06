import { expect, test } from 'bun:test'
import { join } from 'node:path'
import { inflateSync } from 'node:zlib'

import { expectDefined } from '#core-tests/helpers/assert'
import { FIXTURES } from '#core-tests/helpers/paths'
import { toUint8Array } from 'js-base64'

import { SceneGraph, type SceneNode } from '@pairdraw/scene-graph'
import { getWorldMatrix } from '@pairdraw/scene-graph/coordinate'
import { computeImageHash } from '@pairdraw/scene-graph/images'
import Matrix from '@pairdraw/scene-graph/matrix'

import { exportPDFDocument } from '#core/io/formats/pdf'
import { computeContentBounds } from '#core/io/formats/raster'
import { fontManager } from '#core/text/font/manager'

/** A page with a red square and a gradient, drawn without a browser DOM, as the CLI exports. */
function card() {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const frame = graph.createNode('FRAME', pageId, { name: 'Card', width: 120, height: 80 })
  graph.createNode('RECTANGLE', frame.id, {
    width: 40,
    height: 40,
    fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }]
  })
  graph.createNode('ELLIPSE', frame.id, {
    x: 60,
    width: 40,
    height: 40,
    fills: [
      {
        type: 'GRADIENT_LINEAR',
        color: { r: 0, g: 0, b: 0, a: 1 },
        opacity: 1,
        visible: true,
        gradientStops: [
          { position: 0, color: { r: 0, g: 0, b: 1, a: 1 } },
          { position: 1, color: { r: 0, g: 1, b: 0, a: 1 } }
        ],
        gradientTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
      }
    ]
  })
  return { graph, spec: { pageId, nodeIds: [frame.id], label: 'Card' } }
}

test('exports a PDF without a browser DOM, and leaves no DOM behind', async () => {
  const { graph, spec } = card()
  const result = await exportPDFDocument(graph, [spec], { embedFonts: false })
  expect(new TextDecoder().decode(result?.data.slice(0, 5))).toBe('%PDF-')
  expect(result?.pages).toEqual([{ label: 'Card', width: 120, height: 80 }])
  expect('document' in globalThis).toBe(false)
  expect('CSSStyleSheet' in globalThis).toBe(false)
})

test('embeds an image fill without a browser Image, and leaves none behind', async () => {
  // A 2×3 red PNG.
  const png =
    'iVBORw0KGgoAAAANSUhEUgAAAAIAAAADCAYAAAC56t6BAAAABHNCSVQICAgIfAhkiAAAAAFzUkdCAK7OHOkAAAAWSURBVAiZY/zPwPCfgYGBgYkBCuAMADE7AgSJG//xAAAAAElFTkSuQmCC'
  const bytes = toUint8Array(png)
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const hash = computeImageHash(bytes)
  graph.images.set(hash, bytes)
  const image = graph.createNode('RECTANGLE', pageId, {
    width: 40,
    height: 40,
    fills: [
      {
        type: 'IMAGE',
        color: { r: 0, g: 0, b: 0, a: 1 },
        opacity: 1,
        visible: true,
        imageHash: hash,
        imageScaleMode: 'FILL'
      }
    ]
  })

  const result = await exportPDFDocument(graph, [{ pageId, nodeIds: [image.id] }], {
    embedFonts: false
  })

  const pdf = new TextDecoder('latin1').decode(result?.data)
  expect(pdf).toContain('/Subtype /Image')
  expect('Image' in globalThis).toBe(false)
})

test('exports several PDFs at once', async () => {
  const exports = Array.from({ length: 3 }, () => {
    const { graph, spec } = card()
    return exportPDFDocument(graph, [spec], { embedFonts: false })
  })
  const results = await Promise.all(exports)
  expect(results.map((result) => result?.pages.length)).toEqual([1, 1, 1])
  expect('document' in globalThis).toBe(false)
})

test('embeds the fallback font that draws characters the text’s own font lacks', async () => {
  const cjk = await Bun.file(join(FIXTURES, 'fonts', 'NotoSansSC-Regular.ttf')).arrayBuffer()
  await fontManager.markLoaded('PDF Test CJK', 'Regular', cjk)
  fontManager.setCJKFallbackFamily('PDF Test CJK')
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const text = graph.createNode('TEXT', pageId, {
    text: 'Hello 中文',
    fontFamily: 'Inter',
    fontSize: 32,
    textAutoResize: 'WIDTH_AND_HEIGHT'
  })
  // Offline, so the fallback is the one loaded here and not a web font.
  const providers = fontManager.enabledOnlineFontProviders()
  fontManager.setOnlineFontProviders({})
  try {
    const result = await exportPDFDocument(graph, [{ pageId, nodeIds: [text.id], label: 'Text' }], {
      embedFonts: true,
      layOutPages: true
    })
    // Inter has no Chinese, which the canvas draws in a CJK fallback, the one loaded here or one
    // another test loaded first; the PDF embeds that face too.
    const embedded = result?.fonts?.embedded ?? []
    expect(embedded).toHaveLength(2)
    expect(embedded.filter((face) => !face.startsWith('Inter '))).toHaveLength(1)
    expect(result?.fonts?.fallback).toEqual([])
  } finally {
    fontManager.setOnlineFontProviders(
      Object.fromEntries(providers.map((provider) => [provider, true]))
    )
  }
})

test('embeds each file of a split web font the text draws from', async () => {
  const family = 'PDF Test Split'
  const files = {
    'https://fonts.gstatic.com/s/test/pdf-latin.ttf': {
      range: 'U+0000-00FF',
      data: await Bun.file(join(FIXTURES, 'fonts', 'InterVariable-Latin.ttf')).arrayBuffer()
    },
    'https://fonts.gstatic.com/s/test/pdf-han.ttf': {
      range: 'U+4E00-9FFF',
      data: await Bun.file(join(FIXTURES, 'fonts', 'NotoSansSC-Regular.ttf')).arrayBuffer()
    }
  }
  const providers = fontManager.enabledOnlineFontProviders()
  fontManager.setOnlineFontProviders({ google: true })
  fontManager.setWebFontFetch(async (url) => {
    if (url.startsWith('https://fonts.google.com/metadata/fonts'))
      return Response.json({ familyMetadataList: [{ family, fonts: { '400': {} }, axes: [] }] })
    if (url.startsWith('https://fonts.google.com/metadata/icons'))
      return new Response(`)]}'\n${JSON.stringify({ families: [] })}`)
    if (url.startsWith('https://fonts.googleapis.com/css2'))
      return new Response(
        Object.entries(files)
          .map(
            ([src, { range }]) =>
              `@font-face { font-family: '${family}'; font-weight: 400; src: url(${src}) format('truetype'); unicode-range: ${range}; }`
          )
          .join('\n')
      )
    const file = Object.entries(files).find(([src]) => src === url)?.[1]
    return file ? new Response(file.data.slice(0)) : new Response(null, { status: 404 })
  })
  try {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0].id
    const text = graph.createNode('TEXT', pageId, {
      text: 'Split 中文',
      fontFamily: family,
      fontSize: 32,
      textAutoResize: 'WIDTH_AND_HEIGHT'
    })
    const result = await exportPDFDocument(graph, [{ pageId, nodeIds: [text.id], label: 'Text' }], {
      embedFonts: true,
      layOutPages: true
    })
    // The Chinese is in the family's second file, which the canvas draws it from. The first is
    // variable, so it is embedded as the instance the text draws.
    expect(result?.fonts?.embedded.toSorted()).toEqual([
      `${family} Regular (file 2)`,
      `${family} Regular (opsz 32, wght 400)`
    ])
  } finally {
    fontManager.setWebFontFetch(null)
    fontManager.setOnlineFontProviders(
      Object.fromEntries(providers.map((provider) => [provider, true]))
    )
  }
})

test('asks a web font for the forms jsPDF writes Arabic letters in', async () => {
  const family = 'PDF Test Arabic'
  const fontURL = 'https://fonts.gstatic.com/s/test/pdf-arabic.ttf'
  const naskh = await Bun.file(join(FIXTURES, 'fonts', 'NotoNaskhArabic-Regular.ttf')).arrayBuffer()
  const asked: string[] = []
  const providers = fontManager.enabledOnlineFontProviders()
  fontManager.setOnlineFontProviders({ google: true })
  fontManager.setWebFontFetch(async (url) => {
    if (url.startsWith('https://fonts.google.com/metadata/fonts'))
      return Response.json({ familyMetadataList: [{ family, fonts: { '400': {} }, axes: [] }] })
    if (url.startsWith('https://fonts.google.com/metadata/icons'))
      return new Response(`)]}'\n${JSON.stringify({ families: [] })}`)
    if (url.startsWith('https://fonts.googleapis.com/css2')) {
      asked.push(new URL(url).searchParams.get('text') ?? '')
      return new Response(
        `@font-face { font-family: '${family}'; font-weight: 400; src: url(${fontURL}) format('truetype'); }`
      )
    }
    return url === fontURL ? new Response(naskh.slice(0)) : new Response(null, { status: 404 })
  })
  try {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0].id
    const text = graph.createNode('TEXT', pageId, {
      text: 'مرحبا',
      fontFamily: family,
      fontSize: 32,
      textAutoResize: 'WIDTH_AND_HEIGHT'
    })
    await exportPDFDocument(graph, [{ pageId, nodeIds: [text.id], label: 'Text' }], {
      embedFonts: true,
      layOutPages: true
    })
    // jsPDF writes مرحبا as ﻣﺮﺣﺒﺎ, so a font subset to the typed letters alone would draw nothing.
    expect(
      asked.some((characters) => [...'ﻣﺮﺣﺒﺎ'].every((form) => characters.includes(form)))
    ).toBe(true)
  } finally {
    fontManager.setWebFontFetch(null)
    fontManager.setOnlineFontProviders(
      Object.fromEntries(providers.map((provider) => [provider, true]))
    )
  }
})

function decompressedPDFContent(pdf: Uint8Array): string {
  const latin = new TextDecoder('latin1').decode(pdf)
  let content = ''
  let index = 0
  while ((index = latin.indexOf('stream', index)) !== -1) {
    let start = index + 'stream'.length
    if (latin[start] === '\r') start++
    if (latin[start] === '\n') start++
    const end = latin.indexOf('endstream', start)
    if (end === -1) break
    try {
      content += `${inflateSync(pdf.subarray(start, end)).toString('latin1')}\n`
      // oxlint-disable-next-line pairdraw/no-silent-catch -- Not a Flate stream.
    } catch {
      // Not a Flate stream.
    }
    index = end + 1
  }
  return content
}

function mulPDFMatrix(m: number[], n: number[]): number[] {
  return [
    m[0] * n[0] + m[1] * n[2],
    m[0] * n[1] + m[1] * n[3],
    m[2] * n[0] + m[3] * n[2],
    m[2] * n[1] + m[3] * n[3],
    m[4] * n[0] + m[5] * n[2] + n[4],
    m[4] * n[1] + m[5] * n[3] + n[5]
  ]
}

/** Filled path vertices from a PDF content stream, mapped to top-down [0..width, 0..height]. */
function filledPDFVertices(stream: string, pageHeight: number): Array<[number, number]> {
  const stack: number[][] = []
  let ctm = [1, 0, 0, 1, 0, 0]
  let current: Array<[number, number]> = []
  const filled: Array<[number, number]> = []

  for (const rawLine of stream.split(/\r?\n/)) {
    const line = rawLine.trim()
    if (!line) continue
    if (line === 'q') {
      stack.push(ctm.slice())
      continue
    }
    if (line === 'Q') {
      ctm = stack.pop() ?? [1, 0, 0, 1, 0, 0]
      continue
    }
    const tokens = line.split(/\s+/)
    const op = tokens.at(-1)
    if (op === 'cm' && tokens.length === 7) {
      ctm = mulPDFMatrix(tokens.slice(0, 6).map(Number), ctm)
    } else if ((op === 'm' || op === 'l') && tokens.length === 3) {
      if (op === 'm') current = []
      const [x, y] = [Number(tokens[0]), Number(tokens[1])]
      current.push([
        ctm[0] * x + ctm[2] * y + ctm[4],
        pageHeight - (ctm[1] * x + ctm[3] * y + ctm[5])
      ])
    } else if (op === 'f' || op === 'f*') {
      filled.push(...current)
      current = []
    } else if (op === 'n') {
      current = []
    }
  }
  return filled
}

function expectedPDFCorners(
  graph: SceneGraph,
  node: SceneNode,
  minX: number,
  minY: number
): Array<[number, number]> {
  const mapped = Matrix.mapPoints(getWorldMatrix(node, graph), [
    0,
    0,
    node.width,
    0,
    node.width,
    node.height,
    0,
    node.height
  ])
  const corners: Array<[number, number]> = []
  for (let i = 0; i < mapped.length; i += 2) {
    corners.push([(mapped[i] ?? 0) - minX, (mapped[i + 1] ?? 0) - minY])
  }
  return corners.sort((a, b) => a[0] - b[0] || a[1] - b[1])
}

test('places a selected child inside a 30° rotated frame and a 90° rotated + flipX frame inside the PDF page', async () => {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id

  // 1. 100x40 with drop shadow (30, 10) inside 30° rotated frame
  const rotatedFrame = graph.createNode('FRAME', pageId, {
    x: 100,
    y: 100,
    width: 200,
    height: 200,
    rotation: 30
  })
  const shadowedChild = graph.createNode('RECTANGLE', rotatedFrame.id, {
    x: 20,
    y: 30,
    width: 100,
    height: 40,
    fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }],
    effects: [
      {
        type: 'DROP_SHADOW',
        color: { r: 0, g: 0, b: 0, a: 1 },
        offset: { x: 30, y: 10 },
        radius: 0,
        spread: 0,
        visible: true,
        blendMode: 'NORMAL',
        showShadowBehindNode: true
      }
    ]
  })

  // 2. Child with own 15° rotation inside 90° rotated + flipX frame
  const flippedRotatedFrame = graph.createNode('FRAME', pageId, {
    x: 400,
    y: 100,
    width: 200,
    height: 120,
    rotation: 90,
    flipX: true
  })
  const turnedChild = graph.createNode('RECTANGLE', flippedRotatedFrame.id, {
    x: 15,
    y: 25,
    width: 80,
    height: 30,
    rotation: 15,
    fills: [{ type: 'SOLID', color: { r: 0, g: 0, b: 1, a: 1 }, opacity: 1, visible: true }]
  })

  for (const node of [shadowedChild, turnedChild]) {
    const bounds = expectDefined(computeContentBounds(graph, [node.id]), 'content bounds')
    const result = expectDefined(
      await exportPDFDocument(graph, [{ pageId, nodeIds: [node.id] }], { embedFonts: false }),
      'pdf result'
    )
    const page = expectDefined(result.pages[0], 'pdf page')
    expect(page.width).toBeCloseTo(bounds.maxX - bounds.minX, 2)
    expect(page.height).toBeCloseTo(bounds.maxY - bounds.minY, 2)

    const vertices = filledPDFVertices(decompressedPDFContent(result.data), page.height).sort(
      (a, b) => a[0] - b[0] || a[1] - b[1]
    )
    const expected = expectedPDFCorners(graph, node, bounds.minX, bounds.minY)
    expect(vertices).toHaveLength(4)
    for (let i = 0; i < 4; i++) {
      expect(vertices[i]?.[0]).toBeGreaterThanOrEqual(-0.1)
      expect(vertices[i]?.[0]).toBeLessThanOrEqual(page.width + 0.1)
      expect(vertices[i]?.[1]).toBeGreaterThanOrEqual(-0.1)
      expect(vertices[i]?.[1]).toBeLessThanOrEqual(page.height + 0.1)
      expect(vertices[i]?.[0]).toBeCloseTo(expected[i]?.[0] ?? 0, 1)
      expect(vertices[i]?.[1]).toBeCloseTo(expected[i]?.[1] ?? 0, 1)
    }
  }
})

test('a stroked vector mask clips the PDF to its stroke band', async () => {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const frame = graph.createNode('FRAME', pageId, { width: 200, height: 200, fills: [] })
  graph.createNode('ELLIPSE', frame.id, {
    x: 40,
    y: 60,
    width: 120,
    height: 80,
    rotation: 30,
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
  graph.createNode('RECTANGLE', frame.id, {
    width: 200,
    height: 200,
    fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }]
  })

  const result = await exportPDFDocument(graph, [{ pageId, nodeIds: [frame.id], label: 'Mask' }], {
    embedFonts: false
  })
  expect(result?.pages).toEqual([{ label: 'Mask', width: 200, height: 200 }])
  const content = decompressedPDFContent(expectDefined(result).data)
  // The band is a ring: two closed curves before the clip op that keeps what follows inside it.
  // A stroke drawn as an SVG stroke would be one contour of four curves instead.
  const clipOp = [...content.matchAll(/\bW\*?\b/g)].at(-1)
  expect(clipOp?.index).toBeGreaterThan(0)
  const clipped = content.slice(0, clipOp?.index)
  expect((clipped.match(/\bc\b/g) ?? []).length).toBeGreaterThanOrEqual(8)
  expect((clipped.match(/\bm\b/g) ?? []).length).toBeGreaterThanOrEqual(2)
})
