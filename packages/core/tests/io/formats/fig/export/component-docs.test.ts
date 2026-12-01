import { expect, test } from 'bun:test'

import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import { SceneGraph } from '@pairdraw/scene-graph'

test('a component description and documentation link survive a fresh parse', async () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('Missing page')
  graph.createNode('COMPONENT', page.id, {
    name: 'Button',
    symbolDescription: 'The primary action on a page.',
    symbolLinks: [{ uri: 'https://example.com/button' }]
  })

  const reopened = await parseFigFile((await exportFigFile(graph)).slice().buffer)
  const component = [...reopened.nodes.values()].find((node) => node.name === 'Button')
  expect(component?.symbolDescription).toBe('The primary action on a page.')
  expect(component?.symbolLinks).toEqual([{ uri: 'https://example.com/button' }])
})
