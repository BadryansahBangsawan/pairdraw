import { expect, test } from 'bun:test'

import { FigmaAPI } from '@pairdraw/core/figma-api'
import { SceneGraph } from '@pairdraw/scene-graph'

test('createSlice creates a SLICE layer on the current page and enforces leaf semantics', () => {
  const figma = new FigmaAPI(new SceneGraph())
  const slice = figma.createSlice()
  expect(slice.type).toBe('SLICE')
  expect(figma.currentPage.children.map((child) => child.id)).toContain(slice.id)
  expect(slice.children).toEqual([])

  slice.x = 12
  slice.y = 24
  slice.resize(80, 40)
  slice.exportSettings = [{ format: 'PNG', constraint: { type: 'SCALE', value: 2 }, suffix: '@2x' }]

  expect(figma.graph.getNode(slice.id)).toMatchObject({
    type: 'SLICE',
    x: 12,
    y: 24,
    width: 80,
    height: 40
  })

  const rect = figma.createRectangle()
  expect(() => slice.appendChild(rect)).toThrow(/Cannot add a layer to a slice/)
})
