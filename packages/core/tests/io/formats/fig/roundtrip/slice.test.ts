import { expect, test } from 'bun:test'

import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import { SceneGraph } from '@pairdraw/scene-graph'

test('a slice node and its export settings survive save and reopen', async () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('missing page')
  graph.createNode('SLICE', page.id, {
    name: 'Hero slice',
    x: 10,
    y: 20,
    width: 100,
    height: 80,
    exportSettings: [{ format: 'png', scale: 2 }]
  })

  const reopened = await parseFigFile((await exportFigFile(graph)).slice().buffer)
  const slice = [...reopened.nodes.values()].find((node) => node.name === 'Hero slice')
  expect(slice?.type).toBe('SLICE')
  expect(slice).toMatchObject({ x: 10, y: 20, width: 100, height: 80 })
  expect(slice?.exportSettings).toEqual([{ format: 'png', scale: 2 }])
})
