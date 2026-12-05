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
          actions: [
            {
              type: 'NODE',
              nodeId: frameB.id,
              navigation: 'NAVIGATE',
              transition: { type: 'INSTANT', duration: 0 },
              overlayPosition: 'CENTER'
            }
          ]
        }
      ]
    },
    transition: null
  })

  expect(step.variablesRefused).toBeUndefined()
  expect(step.session.frameId).toBe(frameB.id)
})

test('SET_VARIABLE reads an alias chain, and an alias cycle has no value', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const collection = graph.createCollection('Tokens')
  const modeId = collection.defaultModeId
  const base = graph.createVariable('base', 'FLOAT', collection.id, 5)
  const middle = graph.createVariable('middle', 'FLOAT', collection.id, 0)
  graph.addVariable({ ...middle, valuesByMode: { [modeId]: { aliasId: base.id } } })
  const top = graph.createVariable('top', 'FLOAT', collection.id, 0)
  graph.addVariable({ ...top, valuesByMode: { [modeId]: { aliasId: middle.id } } })
  const loopA = graph.createVariable('loop-a', 'FLOAT', collection.id, 0)
  const loopB = graph.createVariable('loop-b', 'FLOAT', collection.id, 0)
  graph.addVariable({ ...loopA, valuesByMode: { [modeId]: { aliasId: loopB.id } } })
  graph.addVariable({ ...loopB, valuesByMode: { [modeId]: { aliasId: loopA.id } } })
  const target = graph.createVariable('target', 'FLOAT', collection.id, 0)
  const frame = graph.createNode('FRAME', page.id, { name: 'Screen', width: 320, height: 480 })

  const scenes = createPlayScenes(() => graph)
  const session = startSession(frame.id)
  const set = scenes.run(session, {
    sourceId: frame.id,
    action: {
      type: 'SET_VARIABLE',
      variableId: target.id,
      value: {
        kind: 'expression',
        fn: 'ADDITION',
        args: [
          { kind: 'alias', variableId: top.id },
          { kind: 'number', value: 1 }
        ]
      }
    },
    transition: null
  })
  expect(set.variablesRefused).toBeUndefined()
  expect(scenes.graphFor(frame.id).resolveNumberVariableForNode(frame.id, target.id)).toBe(6)

  const cycle = scenes.run(session, {
    sourceId: frame.id,
    action: {
      type: 'SET_VARIABLE',
      variableId: target.id,
      value: { kind: 'alias', variableId: loopA.id }
    },
    transition: null
  })
  expect(cycle.variablesRefused).toBe(`Variable ${loopA.id} has no value here`)
})
