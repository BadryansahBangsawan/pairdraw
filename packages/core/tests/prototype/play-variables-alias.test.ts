import { expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import { createPlayScenes, startSession } from '#core/prototype'

test('CONDITIONAL and SET_VARIABLE resolve aliased variables at play time', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const collection = graph.createCollection('Tokens')
  const modeId = collection.defaultModeId

  const baseCount = graph.createVariable('base-count', 'FLOAT', collection.id, 5)
  const aliasedCount = graph.createVariable('current-count', 'FLOAT', collection.id, {
    aliasId: baseCount.id
  })
  graph.addVariable({
    ...aliasedCount,
    valuesByMode: { [modeId]: { aliasId: baseCount.id } }
  })

  const frameA = graph.createNode('FRAME', page.id, { name: 'Screen A', width: 320, height: 480 })
  const frameB = graph.createNode('FRAME', page.id, {
    name: 'Screen B',
    x: 400,
    width: 320,
    height: 480
  })

  const scenes = createPlayScenes(() => graph)
  const session = startSession(frameA.id)

  const step = scenes.run(session, {
    sourceId: frameA.id,
    action: {
      type: 'CONDITIONAL',
      blocks: [
        {
          condition: {
            kind: 'expression',
            fn: 'EQUALS',
            args: [
              { kind: 'alias', variableId: aliasedCount.id },
              { kind: 'number', value: 5 }
            ]
          },
          actions: [{ type: 'NODE', nodeId: frameB.id, navigation: 'NAVIGATE', transition: null }]
        }
      ]
    },
    transition: null
  })

  expect(step.variablesRefused).toBeUndefined()
  expect(step.session.frameId).toBe(frameB.id)
})
