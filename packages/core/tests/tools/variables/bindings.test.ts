import { expect, test } from 'bun:test'

import { runTool, setupToolTest } from '#core-tests/helpers/tools'

test('binds a colour variable to a shadow colour and a number variable to a grid gap', async () => {
  const { figma, graph } = setupToolTest()
  const collection = graph.createCollection('Tokens')
  const color = graph.createVariable('Shadow', 'COLOR', collection.id, {
    r: 0,
    g: 0,
    b: 0,
    a: 0.5
  })
  const gap = graph.createVariable('Gap', 'FLOAT', collection.id, 8)
  const frame = figma.createFrame()
  frame.resize(200, 100)
  frame.effects = [
    {
      type: 'DROP_SHADOW',
      color: { r: 0, g: 0, b: 0, a: 0.5 },
      offset: { x: 0, y: 2 },
      radius: 4,
      spread: 0,
      visible: true,
      blendMode: 'NORMAL'
    }
  ]
  frame.layoutGrids = [
    { pattern: 'COLUMNS', alignment: 'STRETCH', count: 2, gutterSize: 10, offset: 0, visible: true }
  ]

  await runTool(figma, 'bind_variable', {
    node_id: frame.id,
    field: 'effects/0/color',
    variable_id: color.id
  })
  await runTool(figma, 'bind_variable', {
    node_id: frame.id,
    field: 'layoutGrids/0/gutterSize',
    variable_id: gap.id
  })

  expect(graph.getNode(frame.id)?.boundVariables).toMatchObject({
    'effects/0/color': color.id,
    'layoutGrids/0/gutterSize': gap.id
  })
})
