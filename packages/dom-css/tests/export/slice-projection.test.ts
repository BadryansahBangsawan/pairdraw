import { expect, test } from 'bun:test'

import { sceneNodeToDesignDocument, sceneNodesToTailwindJSX } from '#dom-css/export'

import { sceneNodeToJSX } from '@pairdraw/design-jsx'
import { SceneGraph } from '@pairdraw/scene-graph'

test('design exports skip a slice', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  const frame = graph.createNode('FRAME', page.id, { name: 'Board', width: 100, height: 100 })
  graph.createNode('RECTANGLE', frame.id, { name: 'R', width: 10, height: 10 })
  const slice = graph.createNode('SLICE', frame.id, { name: 'Cut', width: 20, height: 20 })

  const document = sceneNodeToDesignDocument(graph, frame.id)
  const names = JSON.stringify(document)
  expect(names).not.toContain('Cut')
  expect(sceneNodeToDesignDocument(graph, slice.id).children).toEqual([])
  expect(sceneNodesToTailwindJSX(graph, [frame.id])).not.toContain('Slice')
  expect(sceneNodeToJSX(slice.id, graph)).toBe('')
})
