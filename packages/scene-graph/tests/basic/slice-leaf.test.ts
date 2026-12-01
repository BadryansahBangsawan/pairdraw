import { expect, test } from 'bun:test'

import { assertChildPlacement, assertGroupPlacement } from '#scene-graph/slots/content'

import { SceneGraph } from '@pairdraw/scene-graph'
import { computeDescendantVisualBounds } from '@pairdraw/scene-graph/geometry'

test('a slice takes no children through create, move, or a second parent', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const slice = graph.createNode('SLICE', page.id, { name: 'Cut', width: 10, height: 10 })
  const rect = graph.createNode('RECTANGLE', page.id, { name: 'R', width: 10, height: 10 })
  expect(() => graph.createNode('RECTANGLE', slice.id, { name: 'Child' })).toThrow(
    /Cannot add a layer to a slice/
  )
  expect(() => graph.reparentNode(rect.id, slice.id)).toThrow(/Cannot add a layer to a slice/)
  expect(() => graph.insertChildAt(rect.id, slice.id, 0)).toThrow(/Cannot add a layer to a slice/)
  expect(() => assertChildPlacement(graph, slice.id, 'test')).toThrow(
    /Cannot add a layer to a slice/
  )
  expect(() => assertGroupPlacement(graph, slice.id, [rect.id], 'test')).toThrow(
    /Cannot add a layer to a slice/
  )
  expect(graph.getChildren(slice.id)).toEqual([])
})

test('descendant visual bounds skip nested slices but keep a slice as root target', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const frame = graph.createNode('FRAME', page.id, {
    name: 'Board',
    x: 10,
    y: 10,
    width: 40,
    height: 40
  })
  const slice = graph.createNode('SLICE', frame.id, {
    name: 'Overhang',
    x: -20,
    y: 0,
    width: 100,
    height: 40
  })
  const abs = (id: string) => graph.getAbsolutePosition(id)
  const get = (id: string) => graph.getNode(id)

  expect(computeDescendantVisualBounds([frame.id], get, abs)).toEqual({
    minX: 10,
    minY: 10,
    maxX: 50,
    maxY: 50
  })
  expect(computeDescendantVisualBounds([slice.id], get, abs)).toEqual({
    minX: -10,
    minY: 10,
    maxX: 90,
    maxY: 50
  })
})
