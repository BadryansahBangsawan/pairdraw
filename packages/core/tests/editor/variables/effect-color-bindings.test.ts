import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { SceneGraph } from '@pairdraw/scene-graph'

const shadow = () => ({
  type: 'DROP_SHADOW' as const,
  color: { r: 0, g: 0, b: 0, a: 0.2 },
  offset: { x: 1, y: 1 },
  radius: 3,
  spread: 0,
  visible: true
})

function setup(alpha: number) {
  const graph = new SceneGraph()
  const collection = graph.createCollection('Tokens')
  const color = graph.createVariable('Shadow', 'COLOR', collection.id, {
    r: 1,
    g: 0,
    b: 0,
    a: alpha
  })
  const node = graph.createNode('RECTANGLE', graph.getPages()[0].id, { effects: [shadow()] })
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  return { graph, editor, node, color, collection }
}

describe('a colour variable on a shadow', () => {
  test('takes the variable colour and alpha, replacing the shadow colour', () => {
    const { graph, editor, node, color } = setup(0.4)
    editor.bindVariable(node.id, 'effects/0/color', color.id)

    expect(graph.getNode(node.id)?.boundVariables['effects/0/color']).toBe(color.id)
    expect(graph.getNode(node.id)?.effects[0]).toMatchObject({
      color: { r: 1, g: 0, b: 0, a: 0.4 }
    })
  })

  test('follows a variable value change', () => {
    const { graph, editor, node, color } = setup(0.4)
    editor.bindVariable(node.id, 'effects/0/color', color.id)
    const collection = graph.variableCollections.get(color.collectionId)
    if (!collection) throw new Error('colour variable lost its collection')
    const mode = collection.defaultModeId
    editor.updateVariableValue(color.id, mode, { r: 0, g: 0, b: 1, a: 0.8 })

    expect(graph.getNode(node.id)?.effects[0]).toMatchObject({
      color: { r: 0, g: 0, b: 1, a: 0.8 }
    })
  })

  test('re-resolves on an instance copy during sync after a mode change', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const collection = graph.createCollection('Tokens')
    const color = graph.createVariable('Shadow', 'COLOR', collection.id, {
      r: 1,
      g: 0,
      b: 0,
      a: 0.4
    })
    const component = graph.createNode('COMPONENT', page.id, { effects: [shadow()] })
    graph.bindVariable(component.id, 'effects/0/color', color.id)
    const instance = graph.createInstance(component.id, page.id)
    if (!instance) throw new Error('component made no instance')
    graph.syncInstance(instance.id)
    expect(graph.getNode(instance.id)?.effects[0]).toMatchObject({
      color: { r: 1, g: 0, b: 0, a: 0.4 }
    })

    const loaded = graph.variableCollections.get(collection.id)
    if (!loaded) throw new Error('colour variable lost its collection')
    const mode = loaded.defaultModeId
    createEditor({ graph, skipInitialGraphSetup: true }).updateVariableValue(color.id, mode, {
      r: 0,
      g: 0,
      b: 1,
      a: 0.8
    })
    graph.syncInstance(instance.id)
    expect(graph.getNode(instance.id)?.effects[0]).toMatchObject({
      color: { r: 0, g: 0, b: 1, a: 0.8 }
    })
  })
})
