import { describe, expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import { createPlayScenes, startSession } from '#core/prototype'

describe('prototype variable updates across cached frames and explicit frame modes', () => {
  test('SET_VARIABLE updates already-cached scenes for other frames', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const collection = graph.createCollection('State')
    const count = graph.createVariable('count', 'FLOAT', collection.id, 0)

    const frameA = graph.createNode('FRAME', page.id, { name: 'Screen A', width: 320, height: 480 })
    const frameB = graph.createNode('FRAME', page.id, {
      name: 'Screen B',
      x: 400,
      width: 320,
      height: 480
    })

    const scenes = createPlayScenes(() => graph)
    const sessionA = startSession(frameA.id)

    // Cache Screen A's scene with count = 1.
    scenes.run(sessionA, {
      sourceId: frameA.id,
      action: { type: 'SET_VARIABLE', variableId: count.id, value: { kind: 'number', value: 1 } },
      transition: null
    })
    expect(scenes.graphFor(frameA.id).resolveNumberVariableForNode(frameA.id, count.id)).toBe(1)

    // Navigate to Screen B and update count = 2.
    const nav = scenes.run(sessionA, {
      sourceId: frameA.id,
      action: {
        type: 'NODE',
        nodeId: frameB.id,
        navigation: 'NAVIGATE',
        transition: { type: 'INSTANT', duration: 0 },
        overlayPosition: 'CENTER'
      },
      transition: null
    })
    scenes.run(nav.session, {
      sourceId: frameB.id,
      action: { type: 'SET_VARIABLE', variableId: count.id, value: { kind: 'number', value: 2 } },
      transition: null
    })

    // Screen A's cached scene must reflect count = 2 when returning to it.
    expect(scenes.graphFor(frameA.id).resolveNumberVariableForNode(frameA.id, count.id)).toBe(2)
  })

  test('SET_VARIABLE updates the active mode of a frame pinned to a non-default variable mode', () => {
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

    const darkFrame = graph.createNode('FRAME', page.id, {
      name: 'Dark Screen',
      width: 320,
      height: 480,
      variableModes: { [collection.id]: darkModeId }
    })
    const label = graph.createNode('TEXT', darkFrame.id, { name: 'Label', text: '10' })

    const scenes = createPlayScenes(() => graph)
    const session = startSession(darkFrame.id)

    scenes.run(session, {
      sourceId: darkFrame.id,
      action: { type: 'SET_VARIABLE', variableId: count.id, value: { kind: 'number', value: 42 } },
      transition: null
    })

    expect(scenes.graphFor(darkFrame.id).resolveNumberVariableForNode(label.id, count.id)).toBe(42)
  })

  test('SET_VARIABLE shows its value in every mode a frame uses, also on a layer pinned to another', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const collection = graph.createCollection('Theme')
    const lightModeId = collection.defaultModeId
    const darkModeId = 'dark'
    graph.addMode(collection.id, darkModeId, 'Dark')
    const count = graph.createVariable('count', 'FLOAT', collection.id, 1)
    graph.addVariable({ ...count, valuesByMode: { [lightModeId]: 1, [darkModeId]: 10 } })

    const frame = graph.createNode('FRAME', page.id, {
      name: 'Light Screen',
      width: 320,
      height: 480
    })
    const label = graph.createNode('TEXT', frame.id, { name: 'Label', text: '1' })
    const card = graph.createNode('FRAME', frame.id, {
      name: 'Dark Card',
      width: 100,
      height: 100,
      variableModes: { [collection.id]: darkModeId }
    })
    const cardLabel = graph.createNode('TEXT', card.id, { name: 'Card label', text: '10' })

    const scenes = createPlayScenes(() => graph)
    const session = startSession(frame.id)
    scenes.run(session, {
      sourceId: frame.id,
      action: { type: 'SET_VARIABLE', variableId: count.id, value: { kind: 'number', value: 42 } },
      transition: null
    })

    const played = scenes.graphFor(frame.id)
    expect(played.resolveNumberVariableForNode(label.id, count.id)).toBe(42)
    expect(played.resolveNumberVariableForNode(cardLabel.id, count.id)).toBe(42)
  })

  test('once a mode is set, Set variable rewrites no layer and setting the same mode again none', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const collection = graph.createCollection('Theme')
    const darkModeId = 'dark'
    graph.addMode(collection.id, darkModeId, 'Dark')
    const count = graph.createVariable('count', 'FLOAT', collection.id, 1)
    const frameA = graph.createNode('FRAME', page.id, { name: 'A', width: 320, height: 480 })
    const frameB = graph.createNode('FRAME', page.id, {
      name: 'B',
      x: 400,
      width: 320,
      height: 480
    })
    for (const frame of [frameA, frameB])
      for (let index = 0; index < 5; index++)
        graph.createNode('RECTANGLE', frame.id, { name: `Layer ${index}`, width: 10, height: 10 })

    const scenes = createPlayScenes(() => graph)
    const setMode = (frameId: string) =>
      scenes.run(startSession(frameId), {
        sourceId: frameId,
        action: { type: 'SET_VARIABLE_MODE', collectionId: collection.id, modeId: darkModeId },
        transition: null
      })
    setMode(frameA.id)
    setMode(frameB.id)

    let updates = 0
    const stops = [frameA, frameB].map((frame) =>
      scenes.graphFor(frame.id).onNodeEvents({ updated: () => (updates += 1) })
    )
    scenes.run(startSession(frameA.id), {
      sourceId: frameA.id,
      action: { type: 'SET_VARIABLE', variableId: count.id, value: { kind: 'number', value: 7 } },
      transition: null
    })
    expect(updates).toBe(0)
    setMode(frameA.id)
    expect(updates).toBe(0)
    for (const stop of stops) stop()

    expect(scenes.graphFor(frameB.id).resolveNumberVariableForNode(frameB.id, count.id)).toBe(7)
    expect(scenes.graphFor(frameB.id).getNode(frameB.id)?.variableModes[collection.id]).toBe(
      darkModeId
    )
  })
})
