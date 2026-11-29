import { describe, expect, test } from 'bun:test'

import { SceneGraph, type GridChildAlign } from '@pairdraw/scene-graph'

import { computeAllLayouts } from '#core/layout'

const CELL = { sizing: 'FIXED', value: 100 } as const

function aligned(horizontal: GridChildAlign, vertical: GridChildAlign) {
  const graph = new SceneGraph()
  const frame = graph.createNode('FRAME', graph.getPages()[0].id, {
    width: 100,
    height: 100,
    layoutMode: 'GRID',
    gridTemplateColumns: [CELL],
    gridTemplateRows: [CELL]
  })
  const child = graph.createNode('RECTANGLE', frame.id, {
    width: 20,
    height: 20,
    gridChildHorizontalAlign: horizontal,
    gridChildVerticalAlign: vertical
  })
  computeAllLayouts(graph)
  return [child.x, child.y]
}

describe('a grid child smaller than its cell', () => {
  test('sits at the cell start when the alignment is AUTO', () => {
    expect(aligned('AUTO', 'AUTO')).toEqual([0, 0])
  })

  test('centres when both axes are CENTER', () => {
    expect(aligned('CENTER', 'CENTER')).toEqual([40, 40])
  })

  test('ends the cell when both axes are MAX', () => {
    expect(aligned('MAX', 'MAX')).toEqual([80, 80])
  })

  test('takes each axis from its own alignment', () => {
    expect(aligned('MAX', 'CENTER')).toEqual([80, 40])
    expect(aligned('CENTER', 'MIN')).toEqual([40, 0])
  })
})

function placedGrid() {
  const graph = new SceneGraph()
  const frame = graph.createNode('FRAME', graph.getPages()[0].id, {
    width: 210,
    height: 210,
    layoutMode: 'GRID',
    gridTemplateColumns: [
      { sizing: 'FIXED', value: 100 },
      { sizing: 'FIXED', value: 100 }
    ],
    gridTemplateRows: [
      { sizing: 'FIXED', value: 100 },
      { sizing: 'FIXED', value: 100 }
    ],
    gridColumnGap: 10,
    gridRowGap: 10
  })
  return { graph, frame }
}

test('keeps the explicit column and row of a centred child', () => {
  const { graph, frame } = placedGrid()
  const child = graph.createNode('RECTANGLE', frame.id, {
    width: 20,
    height: 20,
    gridPosition: { column: 2, row: 1, columnSpan: 1, rowSpan: 1 },
    gridChildHorizontalAlign: 'CENTER',
    gridChildVerticalAlign: 'CENTER'
  })
  computeAllLayouts(graph)
  expect([child.x, child.y]).toEqual([150, 40])
})

test('keeps the span of a centred child', () => {
  const { graph, frame } = placedGrid()
  const child = graph.createNode('RECTANGLE', frame.id, {
    width: 20,
    height: 20,
    gridPosition: { column: 1, row: 1, columnSpan: 2, rowSpan: 1 },
    gridChildHorizontalAlign: 'CENTER',
    gridChildVerticalAlign: 'CENTER'
  })
  computeAllLayouts(graph)
  expect([child.x, child.y]).toEqual([95, 40])
})

test('an auto-placed sibling after an aligned child keeps its own cell', () => {
  const { graph, frame } = placedGrid()
  graph.createNode('RECTANGLE', frame.id, {
    width: 20,
    height: 20,
    gridPosition: { column: 1, row: 2, columnSpan: 1, rowSpan: 1 },
    gridChildHorizontalAlign: 'CENTER',
    gridChildVerticalAlign: 'CENTER'
  })
  const sibling = graph.createNode('RECTANGLE', frame.id, { width: 20, height: 20 })
  computeAllLayouts(graph)
  expect([sibling.x, sibling.y]).toEqual([0, 0])
})

test('a hug track is the aligned child own size', () => {
  const graph = new SceneGraph()
  const frame = graph.createNode('FRAME', graph.getPages()[0].id, {
    layoutMode: 'GRID',
    primaryAxisSizing: 'HUG',
    counterAxisSizing: 'HUG',
    gridTemplateColumns: [{ sizing: 'AUTO', value: 0 }],
    gridTemplateRows: [{ sizing: 'AUTO', value: 0 }]
  })
  const child = graph.createNode('RECTANGLE', frame.id, {
    width: 20,
    height: 20,
    gridChildHorizontalAlign: 'CENTER',
    gridChildVerticalAlign: 'CENTER'
  })
  computeAllLayouts(graph)
  expect([frame.width, frame.height, child.x, child.y]).toEqual([20, 20, 0, 0])
})
