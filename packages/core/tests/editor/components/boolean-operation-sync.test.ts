import { expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { SceneGraph } from '@pairdraw/scene-graph'

function documentWithUnion() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const component = graph.createNode('COMPONENT', page.id, { name: 'Badge', width: 100, height: 40 })
  const operation = graph.createNode('BOOLEAN_OPERATION', component.id, {
    name: 'Merged',
    width: 100,
    height: 40,
    booleanOperation: 'UNION'
  })
  graph.createNode('RECTANGLE', operation.id, { name: 'Left', width: 60, height: 40 })
  graph.createNode('ELLIPSE', operation.id, { name: 'Right', x: 40, width: 60, height: 40 })
  const instance = graph.createInstance(component.id, page.id)
  if (!instance) throw new Error('missing instance')
  const copy = graph.getChildren(instance.id).find((node) => node.name === 'Merged')
  if (!copy) throw new Error('missing boolean copy')
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  return { graph, editor, component, operation, instance, copy }
}

test("an instance follows its main component's boolean operation", () => {
  const { graph, editor, operation, instance, copy } = documentWithUnion()
  expect(copy.booleanOperation).toBe('UNION')

  editor.updateNode(operation.id, { booleanOperation: 'SUBTRACT' })
  graph.syncInstance(instance.id)

  const updated = graph.getNode(copy.id)
  expect(updated?.booleanOperation).toBe('SUBTRACT')
})

test('undo restores the main and copy operation together', () => {
  const { graph, editor, operation, instance, copy } = documentWithUnion()
  editor.updateNodeWithUndo(operation.id, { booleanOperation: 'EXCLUDE' }, 'Change operation')
  graph.syncInstance(instance.id)
  expect(graph.getNode(copy.id)?.booleanOperation).toBe('EXCLUDE')

  editor.undo.undo()
  graph.syncInstance(instance.id)
  expect(graph.getNode(operation.id)?.booleanOperation).toBe('UNION')
  expect(graph.getNode(copy.id)?.booleanOperation).toBe('UNION')
})
