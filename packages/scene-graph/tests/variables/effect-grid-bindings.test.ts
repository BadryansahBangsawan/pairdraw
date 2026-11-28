import { describe, expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'
import {
  effectBindingTarget,
  layoutGridBindingTarget,
  listBindingsAfterEdit,
  resolvedNumericBindings
} from '@pairdraw/scene-graph/variables'

function fixture() {
  const graph = new SceneGraph()
  const collection = graph.createCollection('Tokens')
  const radius = graph.createVariable('Radius', 'FLOAT', collection.id, 24)
  const gutter = graph.createVariable('Gutter', 'FLOAT', collection.id, 32)
  const count = graph.createVariable('Count', 'FLOAT', collection.id, 4)
  const node = graph.createNode('RECTANGLE', graph.getPages()[0].id, {
    effects: [
      {
        type: 'DROP_SHADOW',
        color: { r: 0, g: 0, b: 0, a: 0.5 },
        offset: { x: 1, y: 2 },
        radius: 3,
        spread: 0,
        visible: true
      }
    ],
    layoutGrids: [
      {
        pattern: 'GRID',
        alignment: 'STRETCH',
        count: 2,
        gutterSize: 10,
        offset: 0,
        sectionSize: 10
      }
    ]
  })
  return { graph, node, radius, gutter, count }
}

describe('effect and layout-grid binding paths', () => {
  test('read the addressed effect field', () => {
    expect(effectBindingTarget('effects/1/radius')).toEqual({ index: 1, field: 'radius' })
    expect(effectBindingTarget('effects/0/offsetX')).toEqual({ index: 0, field: 'offsetX' })
    expect(effectBindingTarget('effects/0/spread')).toEqual({ index: 0, field: 'spread' })
    expect(effectBindingTarget('effects/0/colour')).toBeNull()
    expect(effectBindingTarget('fills/0/color')).toBeNull()
  })

  test('read the addressed grid field', () => {
    expect(layoutGridBindingTarget('layoutGrids/2/gutterSize')).toEqual({
      index: 2,
      field: 'gutterSize'
    })
    expect(layoutGridBindingTarget('layoutGrids/0/count')).toEqual({ index: 0, field: 'count' })
    expect(layoutGridBindingTarget('layoutGrids/0/pattern')).toBeNull()
  })

  test('resolves an effect radius into the effect list', () => {
    const { graph, node, radius } = fixture()
    graph.bindVariable(node.id, 'effects/0/radius', radius.id)

    expect(resolvedNumericBindings(graph, graph.getNode(node.id) ?? node)).toMatchObject({
      effects: [{ radius: 24 }]
    })
  })

  test('resolves grid gutter and count, rounding the count up to one', () => {
    const { graph, node, gutter, count } = fixture()
    graph.bindVariable(node.id, 'layoutGrids/0/gutterSize', gutter.id)
    graph.bindVariable(node.id, 'layoutGrids/0/count', count.id)

    expect(resolvedNumericBindings(graph, graph.getNode(node.id) ?? node)).toMatchObject({
      layoutGrids: [{ gutterSize: 32, count: 4 }]
    })
  })

  test('ignores a binding whose item is gone', () => {
    const { graph, node, radius } = fixture()
    graph.bindVariable(node.id, 'effects/3/radius', radius.id)
    expect(resolvedNumericBindings(graph, graph.getNode(node.id) ?? node)).toEqual({})
  })
})

describe('bindings follow a list edit', () => {
  test('moves effect bindings with their effect and drops a removed one', () => {
    expect(
      listBindingsAfterEdit(
        { 'effects/0/radius': 'a', 'effects/1/radius': 'b', opacity: 'c' },
        'effects',
        [1, 0]
      )
    ).toEqual({ 'effects/0/radius': 'b', 'effects/1/radius': 'a', opacity: 'c' })
    expect(
      listBindingsAfterEdit({ 'effects/0/radius': 'a', 'effects/1/radius': 'b' }, 'effects', [0])
    ).toEqual({ 'effects/0/radius': 'a' })
  })

  test('moves layout-grid bindings with their grid', () => {
    expect(
      listBindingsAfterEdit(
        { 'layoutGrids/0/gutterSize': 'a', 'layoutGrids/1/count': 'b' },
        'layoutGrids',
        [1, 0]
      )
    ).toEqual({ 'layoutGrids/0/count': 'b', 'layoutGrids/1/gutterSize': 'a' })
    expect(
      listBindingsAfterEdit({ 'layoutGrids/0/gutterSize': 'a' }, 'layoutGrids', [])
    ).toEqual({})
  })
})
