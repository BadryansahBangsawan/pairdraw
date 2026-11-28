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
