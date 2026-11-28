import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { SceneGraph } from '@pairdraw/scene-graph'

function setup(values: { radius?: number; spread?: number; count?: number; gutter?: number }) {
  const graph = new SceneGraph()
  const collection = graph.createCollection('Tokens')
  const variable = (name: string, value: number) =>
    graph.createVariable(name, 'FLOAT', collection.id, value)
  const radius = variable('Radius', values.radius ?? 12)
  const spread = variable('Spread', values.spread ?? 0)
  const count = variable('Count', values.count ?? 2)
  const gutter = variable('Gutter', values.gutter ?? 8)
  const node = graph.createNode('RECTANGLE', graph.getPages()[0].id, {
    effects: [
      {
        type: 'DROP_SHADOW',
        color: { r: 0, g: 0, b: 0, a: 1 },
        offset: { x: 1, y: 1 },
        radius: 3,
        spread: 0,
        visible: true
      }
    ],
    layoutGrids: [
      { pattern: 'GRID', alignment: 'STRETCH', count: 2, gutterSize: 4, offset: 0, sectionSize: 10 }
    ]
  })
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  return { graph, editor, node, radius, spread, count, gutter }
}

describe('effect and grid binding values', () => {
  test('rejects a blur-only effect for a spread binding and allows its radius', () => {
    const graph = new SceneGraph()
    const collection = graph.createCollection('Tokens')
    const radius = graph.createVariable('Radius', 'FLOAT', collection.id, 12)
    const blur = graph.createNode('RECTANGLE', graph.getPages()[0].id, {
      effects: [
        {
          type: 'LAYER_BLUR',
          color: { r: 0, g: 0, b: 0, a: 1 },
          offset: { x: 0, y: 0 },
          radius: 4,
          spread: 0,
          visible: true
        }
      ]
    })

    expect(() => graph.bindVariable(blur.id, 'effects/0/radius', radius.id)).not.toThrow()
    expect(() => graph.bindVariable(blur.id, 'effects/0/spread', radius.id)).toThrow(
      /Cannot bind spread on a LAYER_BLUR effect/
    )
    expect(() => graph.bindVariable(blur.id, 'effects/0/offsetX', radius.id)).toThrow()
  })

  test('clamps a negative radius and keeps a signed spread', () => {
    const { graph, editor, node, radius, spread } = setup({ radius: -6, spread: -4 })
    editor.bindVariable(node.id, 'effects/0/radius', radius.id)
    editor.bindVariable(node.id, 'effects/0/spread', spread.id)
    expect(graph.getNode(node.id)?.effects[0]).toMatchObject({ radius: 0, spread: -4 })
  })

  test('rounds a count to at least one and clamps the grid sizes at zero', () => {
    const { graph, editor, node, count, gutter } = setup({ count: 0, gutter: -2 })
    editor.bindVariable(node.id, 'layoutGrids/0/count', count.id)
    editor.bindVariable(node.id, 'layoutGrids/0/gutterSize', gutter.id)
    expect(graph.getNode(node.id)?.layoutGrids[0]).toMatchObject({ count: 1, gutterSize: 0 })

    const rounded = setup({ count: 1.6 })
    rounded.editor.bindVariable(rounded.node.id, 'layoutGrids/0/count', rounded.count.id)
    expect(rounded.graph.getNode(rounded.node.id)?.layoutGrids[0]).toMatchObject({ count: 2 })
  })

  test('resolves the same fields for FIXED and STRETCH grids', () => {
    const { graph, editor, node, gutter } = setup({ gutter: 8 })
    const fixed = graph.createNode('FRAME', graph.getPages()[0].id, {
      layoutGrids: [
        { pattern: 'COLUMNS', alignment: 'FIXED', count: 3, gutterSize: 2, offset: 0, sectionSize: 10 }
      ]
    })
    editor.bindVariable(fixed.id, 'layoutGrids/0/gutterSize', gutter.id)
    expect(graph.getNode(fixed.id)?.layoutGrids[0]).toMatchObject({
      alignment: 'FIXED',
      gutterSize: 8
    })
    editor.bindVariable(node.id, 'layoutGrids/0/gutterSize', gutter.id)
    expect(graph.getNode(node.id)?.layoutGrids[0]).toMatchObject({
      alignment: 'STRETCH',
      gutterSize: 8
    })
  })

  test('bind, unbind, undo and redo keep the value and the binding together', () => {
    const { graph, editor, node, radius } = setup({ radius: 18 })
    const before = graph.getNode(node.id)?.effects[0]

    editor.bindVariable(node.id, 'effects/0/radius', radius.id)
    expect(graph.getNode(node.id)?.boundVariables['effects/0/radius']).toBe(radius.id)
    expect(graph.getNode(node.id)?.effects[0]).toMatchObject({ radius: 18 })

    editor.unbindVariable(node.id, 'effects/0/radius')
    expect(graph.getNode(node.id)?.boundVariables['effects/0/radius']).toBeUndefined()
    expect(graph.getNode(node.id)?.effects[0]).toMatchObject({ radius: 18 })

    editor.undo.undo()
    expect(graph.getNode(node.id)?.boundVariables['effects/0/radius']).toBe(radius.id)
    expect(graph.getNode(node.id)?.effects[0]).toMatchObject({ radius: 18 })

    editor.undo.redo()
    expect(graph.getNode(node.id)?.boundVariables['effects/0/radius']).toBeUndefined()
    expect(graph.getNode(node.id)?.effects[0]).toMatchObject({ radius: 18 })
    expect(before).toMatchObject({ radius: 3 })
  })

  test('a mode change re-resolves an instance copy during sync', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const collection = graph.createCollection('Tokens')
    const radius = graph.createVariable('Radius', 'FLOAT', collection.id, 10)
    const component = graph.createNode('COMPONENT', page.id, {
      effects: [
        {
          type: 'DROP_SHADOW',
          color: { r: 0, g: 0, b: 0, a: 1 },
          offset: { x: 1, y: 1 },
          radius: 3,
          spread: 0,
          visible: true
        }
      ]
    })
    graph.bindVariable(component.id, 'effects/0/radius', radius.id)
    const instance = graph.createInstance(component.id, page.id)
    if (!instance) throw new Error('component made no instance')
    graph.syncInstance(instance.id)
    expect(graph.getNode(instance.id)?.effects[0]).toMatchObject({ radius: 10 })

    const loaded = graph.variableCollections.get(collection.id)
    if (!loaded) throw new Error('variable lost its collection')
    const mode = loaded.defaultModeId
    createEditor({ graph, skipInitialGraphSetup: true }).updateVariableValue(radius.id, mode, 30)
    graph.syncInstance(instance.id)
    expect(graph.getNode(instance.id)?.effects[0]).toMatchObject({ radius: 30 })
  })
})
