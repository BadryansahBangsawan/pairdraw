import { expect, test } from 'bun:test'

import { FigmaAPI } from '#core/figma-api'
import { exportFigFile, parseFigFile } from '#core/io/formats/fig'
import { SceneGraph } from '@pairdraw/scene-graph'

test('a boolean operation switched after creation survives save and reopen', async () => {
  const figma = new FigmaAPI(new SceneGraph())
  const first = figma.createRectangle()
  const second = figma.createEllipse()
  const boolean = figma.union([first, second], figma.currentPage)
  boolean.booleanOperation = 'SUBTRACT'

  const bytes = await exportFigFile(figma.graph)
  const reopened = await parseFigFile(new Uint8Array(bytes))
  const shown = [...reopened.nodes.values()].find((node) => node.type === 'BOOLEAN_OPERATION')
  expect(shown?.booleanOperation).toBe('SUBTRACT')
  expect(shown?.childIds).toHaveLength(2)
})
