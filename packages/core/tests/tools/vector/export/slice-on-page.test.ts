import { expect, test } from 'bun:test'

import { FigmaAPI } from '@pairdraw/core/figma-api'
import { ALL_TOOLS } from '@pairdraw/core/tools'
import { SceneGraph } from '@pairdraw/scene-graph'

const exportImage = ALL_TOOLS.find((tool) => tool.name === 'export_image')
if (!exportImage) throw new Error('export_image tool missing')

test('export_image without ids ignores SLICE nodes on the page', async () => {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  graph.createNode('RECTANGLE', pageId, {
    x: 0,
    y: 0,
    width: 100,
    height: 100,
    fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }]
  })
  graph.createNode('SLICE', pageId, {
    x: 500,
    y: 500,
    width: 100,
    height: 100
  })

  const captured: string[][] = []
  const figma = new FigmaAPI(graph)
  figma.exportImage = async (ids) => {
    captured.push(ids)
    return new Uint8Array([0x89, 0x50, 0x4e, 0x47])
  }

  const result = (await exportImage.execute(figma, {})) as {
    width?: number
    height?: number
    error?: string
  }
  expect(result.error).toBeUndefined()
  expect(captured[0]).toHaveLength(1)
  expect(result.width).toBe(100)
  expect(result.height).toBe(100)
})

test('export_image with an explicit slice id exports that slice region', async () => {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  graph.createNode('RECTANGLE', pageId, {
    x: 0,
    y: 0,
    width: 100,
    height: 100,
    fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }]
  })
  const slice = graph.createNode('SLICE', pageId, {
    x: 500,
    y: 500,
    width: 120,
    height: 80
  })

  const captured: string[][] = []
  const figma = new FigmaAPI(graph)
  figma.exportImage = async (ids) => {
    captured.push(ids)
    return new Uint8Array([0x89, 0x50, 0x4e, 0x47])
  }

  const result = (await exportImage.execute(figma, { ids: [slice.id] })) as {
    width?: number
    height?: number
    error?: string
  }
  expect(result.error).toBeUndefined()
  expect(captured[0]).toEqual([slice.id])
  expect(result.width).toBe(120)
  expect(result.height).toBe(80)
})

test('export_image without ids refuses a page that only has a SLICE node', async () => {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  graph.createNode('SLICE', pageId, {
    x: 0,
    y: 0,
    width: 100,
    height: 100
  })

  const figma = new FigmaAPI(graph)
  figma.exportImage = async () => new Uint8Array([0x89, 0x50, 0x4e, 0x47])

  const result = (await exportImage.execute(figma, {})) as {
    width?: number
    height?: number
    error?: string
  }
  expect(result.error).toBe('No visible nodes to export')
})
