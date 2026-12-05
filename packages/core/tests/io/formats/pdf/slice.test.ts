import { expect, test } from 'bun:test'
import { inflateSync } from 'node:zlib'

import { expectDefined } from '#core-tests/helpers/assert'

import { pdfFormat } from '@pairdraw/core/io/formats'
import { planPDFPages } from '@pairdraw/core/io/formats/pdf'
import { SceneGraph } from '@pairdraw/scene-graph'

const red = [
  { type: 'SOLID' as const, color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }
]

test('page and single PDF plans ignore top-level slices when planning a whole page', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const board = graph.createNode('RECTANGLE', page.id, {
    name: 'Board',
    x: 0,
    y: 0,
    width: 50,
    height: 50,
    fills: red
  })
  const slice = graph.createNode('SLICE', page.id, {
    name: 'Cut',
    x: -100,
    y: 0,
    width: 20,
    height: 20
  })

  expect(planPDFPages(graph, { mode: 'pages', currentPageId: page.id })).toEqual([
    { pageId: page.id, nodeIds: [board.id], label: page.name }
  ])
  expect(planPDFPages(graph, { mode: 'single', currentPageId: page.id })).toEqual([
    { pageId: page.id, nodeIds: [board.id] }
  ])
  expect(planPDFPages(graph, { mode: 'single', ids: [slice.id], currentPageId: page.id })).toEqual([
    {
      pageId: page.id,
      nodeIds: [board.id, slice.id],
      clip: { minX: -100, minY: 0, maxX: -80, maxY: 20 },
      label: 'Cut'
    }
  ])
})

test('single-page PDF export on a selected slice exports the clipped region beneath it', async () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  graph.createNode('RECTANGLE', page.id, {
    name: 'Board',
    x: 0,
    y: 0,
    width: 100,
    height: 100,
    fills: red
  })
  const slice = graph.createNode('SLICE', page.id, {
    name: 'Cut',
    x: 10,
    y: 10,
    width: 20,
    height: 20
  })

  const single = expectDefined(
    await pdfFormat.exportContent?.(
      { graph, target: { scope: 'selection', nodeIds: [slice.id] } },
      { pages: 'single' }
    ),
    'pdf slice'
  )
  if (!(single.data instanceof Uint8Array)) throw new Error('expected bytes')
  const raw = Buffer.from(single.data)
  const text = raw.toString('latin1')
  expect(text).toMatch(/\/MediaBox \[0 0 20\.? 20\.?\]/)
  const start = raw.indexOf('stream\n') + 7
  const end = raw.indexOf('\nendstream', start)
  const content =
    start >= 7 && end > start ? inflateSync(raw.subarray(start, end)).toString('latin1') : ''
  expect(content).toContain('0. 0. 20. 20. re')
  expect(content).toContain('1. 0. 0. rg')
})

test('planPDFPages computes rotated clip bounds for a slice inside a 90° rotated frame', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const frame = graph.createNode('FRAME', page.id, {
    name: 'Card',
    x: 100,
    y: 100,
    width: 200,
    height: 100,
    rotation: 90
  })
  const slice = graph.createNode('SLICE', frame.id, {
    name: 'RotatedCut',
    x: 10,
    y: 20,
    width: 60,
    height: 30
  })

  const plans = planPDFPages(graph, { mode: 'single', ids: [slice.id], currentPageId: page.id })
  expect(plans).toHaveLength(1)
  expect(plans[0]?.pageId).toBe(page.id)
  expect(plans[0]?.nodeIds).toEqual([frame.id])
  expect(plans[0]?.label).toBe('RotatedCut')
  expect(plans[0]?.clip?.minX).toBeCloseTo(200, 6)
  expect(plans[0]?.clip?.minY).toBeCloseTo(60, 6)
  expect(plans[0]?.clip?.maxX).toBeCloseTo(230, 6)
  expect(plans[0]?.clip?.maxY).toBeCloseTo(120, 6)
})
