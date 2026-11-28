import { describe, expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import { gridListEdit } from '@/components/properties/layout/guides/grid-list-edit'

function boundNode() {
  const graph = new SceneGraph()
  const node = graph.createNode('FRAME', graph.getPages()[0].id, {
    width: 100,
    height: 100,
    layoutGrids: [
      { pattern: 'GRID', alignment: 'STRETCH', gutterSize: 10 },
      { pattern: 'GRID', alignment: 'STRETCH', gutterSize: 10 }
    ]
  })
  const collection = graph.createCollection('Tokens')
  const gutter = graph.createVariable('Gutter', 'FLOAT', collection.id, 10)
  const count = graph.createVariable('Count', 'FLOAT', collection.id, 4)
  graph.bindVariable(node.id, 'layoutGrids/0/gutterSize', gutter.id)
  graph.bindVariable(node.id, 'layoutGrids/1/count', count.id)
  return { node, grids: node.layoutGrids }
}

const grid = () => ({ pattern: 'GRID' as const, alignment: 'STRETCH' as const, gutterSize: 10 })

describe('adding and removing a layout grid with bindings', () => {
  test('adds a grid without moving existing bindings', () => {
    const { node, grids } = boundNode()
    const edit = gridListEdit(node, [...grids, grid()], [0, 1, null])
    expect(edit.layoutGrids).toHaveLength(grids.length + 1)
    expect(Object.keys(edit.boundVariables)).toEqual([
      'layoutGrids/0/gutterSize',
      'layoutGrids/1/count'
    ])
  })

  test('moves a binding with its grid when one before it is removed', () => {
    const { node, grids } = boundNode()
    const second = grids[1]
    if (!second) throw new Error('fixture has fewer than two grids')
    const edit = gridListEdit(node, [second], [1])
    expect(edit.layoutGrids).toHaveLength(1)
    expect(Object.keys(edit.boundVariables)).toEqual(['layoutGrids/0/count'])
  })

  test('drops the removed grid binding', () => {
    const { node, grids } = boundNode()
    expect(Object.keys(gridListEdit(node, grids, [0]).boundVariables)).toEqual([
      'layoutGrids/0/gutterSize'
    ])
  })
})
