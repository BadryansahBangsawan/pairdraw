import { expect, test } from 'bun:test'

import { exportPDFDocument, planPDFPages } from '@pairdraw/core/io/formats/pdf'
import { renderNodesToSVG } from '@pairdraw/core/io/formats/svg'
import { SceneGraph } from '@pairdraw/scene-graph'

const red = [{ type: 'SOLID' as const, color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }]

test('a slice SVG and PDF page are the page region under its box', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const frame = graph.createNode('FRAME', page.id, { name: 'Board', x: 100, y: 0, width: 50, height: 50 })
  graph.createNode('RECTANGLE', frame.id, { name: 'Under', x: 0, y: 0, width: 50, height: 50, fills: red })
  graph.createNode('RECTANGLE', page.id, { name: 'Page under', x: 100, y: 0, width: 50, height: 50, fills: red })
  const slice = graph.createNode('SLICE', frame.id, { name: 'Cut', x: 10, y: 10, width: 20, height: 20 })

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
  const frame = graph.createNode('FRAME', page.id, { name: 'Board', x: 100, y: 0, width: 50, height: 50 })
  graph.createNode('RECTANGLE', frame.id, { name: 'Under', width: 50, height: 50, fills: red })
  const slice = graph.createNode('SLICE', frame.id, { name: 'Cut', x: 10, y: 10, width: 20, height: 20 })
  const [spec] = planPDFPages(graph, { mode: 'frames', ids: [slice.id], currentPageId: page.id })
  if (!spec) throw new Error('missing spec')
  const result = await exportPDFDocument(graph, [spec], { embedFonts: false })
  expect(new TextDecoder().decode(result?.data.slice(0, 5))).toBe('%PDF-')
  expect(result?.pages).toEqual([{ label: 'Cut', width: 20, height: 20 }])
})
