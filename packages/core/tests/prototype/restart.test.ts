import { expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import { createPlayScenes, startSession } from '#core/prototype'

test('clearing play scenes on restart resets prototype variable values and modes', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const collection = graph.createCollection('Theme')
  const lightModeId = collection.defaultModeId
  const darkModeId = 'dark'
  graph.addMode(collection.id, darkModeId, 'Dark')
  const count = graph.createVariable('count', 'FLOAT', collection.id, 1)
  graph.addVariable({
    ...count,
    valuesByMode: { [lightModeId]: 1, [darkModeId]: 10 }
  })

  const frame = graph.createNode('FRAME', page.id, { name: 'Screen', width: 320, height: 480 })
  const scenes = createPlayScenes(() => graph)
  const session = startSession(frame.id)

  scenes.run(session, {
    sourceId: frame.id,
    action: {
      type: 'SET_VARIABLE',
      variableId: count.id,
      value: { kind: 'number', value: 99 }
    },
    transition: null
  })
  scenes.run(session, {
    sourceId: frame.id,
    action: {
      type: 'SET_VARIABLE_MODE',
      collectionId: collection.id,
      modeId: darkModeId
    },
    transition: null
  })
  expect(scenes.hasVariables()).toBe(true)

  // Restarting or stopping Play calls clear(); variable values and modes must reset.
  scenes.clear()

  expect(scenes.hasVariables()).toBe(false)
  expect(scenes.graphFor(frame.id).resolveNumberVariableForNode(frame.id, count.id)).toBe(1)
  expect(scenes.graphFor(frame.id).getNode(frame.id)?.variableModes[collection.id]).toBeUndefined()
})
