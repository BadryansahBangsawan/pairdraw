import { expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { SceneGraph } from '@pairdraw/scene-graph'

test('a component description and link edit as one undo step', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('Missing page')
  const component = graph.createNode('COMPONENT', page.id, { name: 'Button' })
  const editor = createEditor({ graph, skipInitialGraphSetup: true })

  editor.updateNodeWithUndo(
    component.id,
    {
      symbolDescription: 'The primary action on a page.',
      symbolLinks: [{ uri: 'https://example.com/button' }]
    },
    'Edit component documentation'
  )
  expect(graph.getNode(component.id)).toMatchObject({
    symbolDescription: 'The primary action on a page.',
    symbolLinks: [{ uri: 'https://example.com/button' }]
  })

  editor.undo.undo()
  expect(graph.getNode(component.id)?.symbolDescription).toBe('')
  expect(graph.getNode(component.id)?.symbolLinks).toEqual([])

  editor.undo.redo()
  expect(graph.getNode(component.id)?.symbolDescription).toBe('The primary action on a page.')
})
