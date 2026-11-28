import { describe, expect, test } from 'bun:test'

import { SceneGraph, type SceneNode } from '@pairdraw/scene-graph'
import { dropDuplicateSlotContentAssignments } from '@pairdraw/scene-graph/slots'

function twoOwners(graph: SceneGraph, page: SceneNode) {
  const component = graph.createNode('COMPONENT', page.id, {
    name: 'Card',
    componentPropertyDefinitions: [
      { id: 'slot:content', name: 'Content', type: 'SLOT', defaultValue: '' }
    ]
  })
  const content = graph.createNode('FRAME', page.id, { name: 'Content', width: 40, height: 40 })
  const instance = (name: string) =>
    graph.createNode('INSTANCE', page.id, {
      name,
      width: 100,
      height: 100,
      componentId: component.id,
      componentPropertyAssignments: { 'slot:content': content.id }
    })
  return { content, first: instance('First'), second: instance('Second') }
}

/** A crafted file may name one slot-content frame from two instances. */
describe('dropDuplicateSlotContentAssignments', () => {
  test('keeps the first owner and clears the later assignment', () => {
    const graph = new SceneGraph()
    const { content, first, second } = twoOwners(graph, graph.getPages()[0])
    expect(dropDuplicateSlotContentAssignments(graph)).toEqual([
      { instanceId: second.id, propertyId: 'slot:content', frameId: content.id }
    ])
    expect(graph.getNode(first.id)?.componentPropertyAssignments).toEqual({
      'slot:content': content.id
    })
    expect(graph.getNode(second.id)?.componentPropertyAssignments).toEqual({})
  })

  test('clears the assignment without marking the instance edited', () => {
    const graph = new SceneGraph()
    const { second } = twoOwners(graph, graph.getPages()[0])
    dropDuplicateSlotContentAssignments(graph)
    expect(graph.getNode(second.id)?.source.editedFields).not.toContain(
      'componentPropertyAssignments'
    )
  })

  test('leaves assignments that no frame resolves to alone', () => {
    const graph = new SceneGraph()
    const { first, second } = twoOwners(graph, graph.getPages()[0])
    for (const id of [first.id, second.id]) {
      graph.updateNode(id, { componentPropertyAssignments: { 'slot:content': '' } })
    }
    expect(dropDuplicateSlotContentAssignments(graph)).toEqual([])
    expect(graph.getNode(second.id)?.componentPropertyAssignments).toEqual({ 'slot:content': '' })
  })
})
