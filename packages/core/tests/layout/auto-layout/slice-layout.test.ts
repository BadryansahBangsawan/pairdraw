import { expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import { computeLayout } from '#core/layout'

test('a slice takes no part in auto layout', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const frame = graph.createNode('FRAME', page.id, {
    name: 'Row',
    width: 200,
    height: 100,
    layoutMode: 'HORIZONTAL',
    itemSpacing: 10
  })
  const slice = graph.createNode('SLICE', frame.id, { name: 'Cut', width: 40, height: 40 })
  const rect = graph.createNode('RECTANGLE', frame.id, { name: 'R', width: 30, height: 30 })
  computeLayout(graph, frame.id)
  expect(graph.getNode(rect.id)?.x).toBe(0)
  expect(graph.getNode(slice.id)?.x).toBe(0)
})

test('a slice with constraints stays put when a hug auto-layout frame shrinks', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const frame = graph.createNode('FRAME', page.id, {
    name: 'HugRow',
    width: 200,
    height: 100,
    layoutMode: 'HORIZONTAL',
    primaryAxisSizing: 'HUG',
    counterAxisSizing: 'HUG'
  })
  graph.createNode('RECTANGLE', frame.id, { name: 'R', width: 30, height: 30 })
  const slice = graph.createNode('SLICE', frame.id, {
    name: 'Cut',
    x: 50,
    y: 10,
    width: 20,
    height: 20,
    horizontalConstraint: 'MAX',
    verticalConstraint: 'STRETCH'
  })

  computeLayout(graph, frame.id)
  expect(graph.getNode(frame.id)?.width).toBe(30)
  expect(graph.getNode(slice.id)).toMatchObject({ x: 50, y: 10, width: 20, height: 20 })
})

test('a slice inside a nested grid frame does not shift sibling grid cells', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const flex = graph.createNode('FRAME', page.id, {
    name: 'Flex',
    width: 300,
    height: 200,
    layoutMode: 'HORIZONTAL'
  })
  const grid = graph.createNode('FRAME', flex.id, {
    name: 'Grid',
    width: 200,
    height: 100,
    layoutMode: 'GRID',
    gridTemplateColumns: [
      { sizing: 'FIXED', value: 100 },
      { sizing: 'FIXED', value: 100 }
    ],
    gridTemplateRows: [{ sizing: 'FIXED', value: 100 }]
  })
  const slice = graph.createNode('SLICE', grid.id, {
    name: 'GridSlice',
    x: 5,
    y: 5,
    width: 20,
    height: 20
  })
  const first = graph.createNode('RECTANGLE', grid.id, { name: 'First', width: 40, height: 40 })
  const second = graph.createNode('RECTANGLE', grid.id, { name: 'Second', width: 40, height: 40 })

  computeLayout(graph, flex.id)
  expect(graph.getNode(slice.id)).toMatchObject({ x: 5, y: 5 })
  expect(graph.getNode(first.id)).toMatchObject({ x: 0, y: 0 })
  expect(graph.getNode(second.id)).toMatchObject({ x: 100, y: 0 })
})
