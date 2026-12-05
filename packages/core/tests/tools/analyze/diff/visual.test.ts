import { beforeAll, describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { FigmaAPI } from '@pairdraw/core/figma-api'
import {
  createCanvasKitRasterCodec,
  headlessRenderNodes,
  initCanvasKit
} from '@pairdraw/core/io/formats/raster'
import { ALL_TOOLS } from '@pairdraw/core/tools'
import { SceneGraph } from '@pairdraw/scene-graph'
import type { Color, Rect } from '@pairdraw/scene-graph/primitives'

type VisualDiff = {
  error?: string
  mimeType?: string
  width?: number
  height?: number
  changedPixels?: number
  changedRatio?: number
  changedBounds?: Rect | null
}

let codec: ReturnType<typeof createCanvasKitRasterCodec>

beforeAll(async () => {
  codec = createCanvasKitRasterCodec(await initCanvasKit())
})

const WHITE: Color = { r: 1, g: 1, b: 1, a: 1 }
const BLUE: Color = { r: 0, g: 0, b: 1, a: 1 }

function setup() {
  const graph = new SceneGraph()
  const figma = new FigmaAPI(graph)
  figma.exportImage = (ids, options) =>
    headlessRenderNodes(graph, options.pageId ?? figma.currentPageId, ids, options)
  figma.rasterCodec = codec

  const card = figma.createFrame()
  card.resize(100, 60)
  card.fills = [{ type: 'SOLID', color: WHITE, opacity: 1, visible: true }]
  const swatch = figma.createRectangle()
  swatch.x = 60
  swatch.y = 20
  swatch.resize(20, 20)
  swatch.fills = [{ type: 'SOLID', color: BLUE, opacity: 1, visible: true }]
  card.appendChild(swatch)
  return { figma, card }
}

async function visualDiff(figma: FigmaAPI, args: Record<string, unknown>) {
  const tool = expectDefined(ALL_TOOLS.find((candidate) => candidate.name === 'diff_visual'))
  return (await tool.execute(figma, args)) as VisualDiff
}

describe('diff_visual', () => {
  test('reports no changed pixels for an identical copy', async () => {
    const { figma, card } = setup()
    const copy = card.clone()
    copy.x = 300

    const result = await visualDiff(figma, { from: card.id, to: copy.id })
    expect(result.error).toBeUndefined()
    expect(result.mimeType).toBe('image/png')
    expect(result.changedPixels).toBe(0)
    expect(result.changedBounds).toBeNull()
  })

  test('locates a fill change in source-node coordinates', async () => {
    const { figma, card } = setup()
    const copy = card.clone()
    copy.x = 300
    const copiedSwatch = expectDefined(copy.children[0], 'copied swatch')
    copiedSwatch.fills = [{ type: 'SOLID', color: { r: 1, g: 0, b: 0 }, opacity: 1, visible: true }]

    const result = await visualDiff(figma, { from: card.id, to: copy.id, scale: 2 })
    expect(result.width).toBe(200)
    expect(result.changedPixels).toBeGreaterThan(0)
    expect(result.changedRatio).toBeCloseTo((40 * 40) / (200 * 120), 2)
    expect(result.changedBounds).toEqual({ x: 60, y: 20, width: 20, height: 20 })
  })

  test('applies the same max-edge bound as export_image', async () => {
    const { figma, card } = setup()
    const copy = card.clone()

    const result = await visualDiff(figma, { from: card.id, to: copy.id, scale: 4, maxEdge: 64 })
    expect(result.width).toBe(64)
  })

  test('locates a fill change on a non-square child inside a 90° rotated parent', async () => {
    const graph = new SceneGraph()
    const figma = new FigmaAPI(graph)
    figma.exportImage = (ids, options) =>
      headlessRenderNodes(graph, options.pageId ?? figma.currentPageId, ids, options)
    figma.rasterCodec = codec

    const outer = figma.createFrame()
    const card = figma.createFrame()
    const swatch = figma.createRectangle()
    outer.appendChild(card)
    card.appendChild(swatch)

    outer.resize(200, 100)
    outer.x = 100
    outer.y = 100
    outer.rotation = 90
    card.resize(60, 20)
    card.x = 10
    card.y = 20
    card.fills = [{ type: 'SOLID', color: WHITE, opacity: 1, visible: true }]
    swatch.resize(20, 10)
    swatch.x = 30
    swatch.y = 5
    swatch.fills = [{ type: 'SOLID', color: BLUE, opacity: 1, visible: true }]

    const copyOuter = outer.clone()
    copyOuter.x = 400
    const copyCard = expectDefined(copyOuter.children[0], 'copied card')
    if (copyCard.type !== 'FRAME') throw new Error('Expected frame child')
    const copiedSwatch = expectDefined(copyCard.children[0], 'copied swatch')
    if (copiedSwatch.type !== 'RECTANGLE') throw new Error('Expected rectangle swatch')
    copiedSwatch.fills = [{ type: 'SOLID', color: { r: 1, g: 0, b: 0 }, opacity: 1, visible: true }]

    const result = await visualDiff(figma, { from: card.id, to: copyCard.id })
    expect(result.width).toBe(20)
    expect(result.height).toBe(60)
    expect(result.changedBounds).toEqual({ x: 5, y: -50, width: 10, height: 20 })
  })
})
