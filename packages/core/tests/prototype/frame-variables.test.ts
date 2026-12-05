import { describe, expect, test } from 'bun:test'

import { createPlayScenes, startSession } from '@pairdraw/core/prototype'
import { SceneGraph, type PrototypeNodeAction } from '@pairdraw/scene-graph'
import type { Color } from '@pairdraw/scene-graph/primitives'

import { resolveFillColor, resolveStrokeColor } from '#core/canvas/renderer/colors'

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

describe('prototype bound paint refresh after Change to variant swap', () => {
  const RED: Color = { r: 1, g: 0, b: 0, a: 1 }
  const GREEN: Color = { r: 0, g: 1, b: 0, a: 1 }
  const BLUE: Color = { r: 0, g: 0, b: 1, a: 1 }
  const GRAY: Color = { r: 0.5, g: 0.5, b: 0.5, a: 1 }

  function boundVariantDocument() {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const theme = graph.createCollection('Theme')
    const lightModeId = theme.defaultModeId
    const darkModeId = 'dark'
    graph.addMode(theme.id, darkModeId, 'Dark')

    const col = graph.createVariable('col', 'COLOR', theme.id, RED)
    graph.addVariable({
      ...col,
      valuesByMode: { [lightModeId]: RED, [darkModeId]: GREEN }
    })
    const aliased = graph.createVariable('aliased', 'COLOR', theme.id, { aliasId: col.id })
    graph.addVariable({
      ...aliased,
      valuesByMode: {
        [lightModeId]: { aliasId: col.id },
        [darkModeId]: { aliasId: col.id }
      }
    })

    const set = graph.createNode('COMPONENT_SET', page.id, { name: 'Button', y: 400 })
    const rest = graph.createNode('COMPONENT', set.id, {
      name: 'State=Rest',
      width: 100,
      height: 40
    })
    const hover = graph.createNode('COMPONENT', set.id, {
      name: 'State=Hover',
      x: 120,
      width: 100,
      height: 40
    })
    const bg = graph.createNode('RECTANGLE', hover.id, {
      name: 'Bg',
      width: 100,
      height: 40,
      fills: [{ type: 'SOLID', color: GRAY, opacity: 1, visible: true }],
      strokes: [
        { type: 'SOLID', color: GRAY, weight: 2, opacity: 1, visible: true, align: 'CENTER' }
      ]
    })
    graph.bindVariable(bg.id, 'fills/0/color', col.id)
    graph.bindVariable(bg.id, 'strokes/0/color', aliased.id)

    const screen = graph.createNode('FRAME', page.id, { name: 'Screen', width: 320, height: 480 })
    const instance = graph.createInstance(rest.id, screen.id)
    if (!instance) throw new Error('missing instance')
    const staticBox = graph.createNode('RECTANGLE', screen.id, {
      name: 'Static',
      y: 60,
      width: 40,
      height: 40,
      fills: [{ type: 'SOLID', color: GRAY, opacity: 1, visible: true }]
    })
    graph.bindVariable(staticBox.id, 'fills/0/color', col.id)

    return {
      graph,
      theme,
      lightModeId,
      darkModeId,
      col,
      aliased,
      rest,
      hover,
      screen,
      instance,
      staticBox
    }
  }

  function changeToAction(nodeId: string): PrototypeNodeAction {
    return {
      type: 'NODE',
      nodeId,
      navigation: 'CHANGE_TO',
      transition: { type: 'INSTANT', duration: 0 },
      overlayPosition: 'CENTER'
    }
  }

  test('Change to variant then Set variable mode updates bound fills and strokes on the swapped instance', () => {
    const { graph, theme, darkModeId, hover, screen, instance, staticBox } = boundVariantDocument()
    const scenes = createPlayScenes(() => graph)
    const session = startSession(screen.id)

    scenes.run(session, {
      sourceId: instance.id,
      action: changeToAction(hover.id),
      transition: null
    })
    scenes.run(session, {
      sourceId: screen.id,
      action: { type: 'SET_VARIABLE_MODE', collectionId: theme.id, modeId: darkModeId },
      transition: null
    })

    const played = scenes.graphFor(screen.id)
    const bg = played.getChildren(instance.id).find((node) => node.name === 'Bg')
    const fill = bg?.fills.at(0)
    const stroke = bg?.strokes.at(0)
    if (!bg || !fill || !stroke) throw new Error('missing paint on Bg')

    expect(resolveFillColor(fill, 0, bg, played)).toEqual(GREEN)
    expect(resolveStrokeColor(stroke, 0, bg, played)).toEqual(GREEN)

    const untouched = played.getNode(staticBox.id)
    const untouchedFill = untouched?.fills.at(0)
    if (!untouched || !untouchedFill) throw new Error('missing staticBox')
    expect(resolveFillColor(untouchedFill, 0, untouched, played)).toEqual(GREEN)
  })

  test('In Dark mode, Change to variant then Set variable (color) updates bound fills and strokes on the swapped instance', () => {
    const { graph, theme, darkModeId, col, hover, screen, instance, staticBox } =
      boundVariantDocument()
    const scenes = createPlayScenes(() => graph)
    const session = startSession(screen.id)

    scenes.run(session, {
      sourceId: screen.id,
      action: { type: 'SET_VARIABLE_MODE', collectionId: theme.id, modeId: darkModeId },
      transition: null
    })
    scenes.run(session, {
      sourceId: instance.id,
      action: changeToAction(hover.id),
      transition: null
    })

    // Immediately after swap in Dark mode, Bg draws Green.
    const beforeSet = scenes.graphFor(screen.id)
    const bgBefore = beforeSet.getChildren(instance.id).find((node) => node.name === 'Bg')
    const bgBeforeFill = bgBefore?.fills.at(0)
    if (!bgBefore || !bgBeforeFill) throw new Error('missing Bg before Set variable')
    expect(resolveFillColor(bgBeforeFill, 0, bgBefore, beforeSet)).toEqual(GREEN)

    // Now Set variable `col` to BLUE.
    scenes.run(session, {
      sourceId: screen.id,
      action: { type: 'SET_VARIABLE', variableId: col.id, value: { kind: 'color', value: BLUE } },
      transition: null
    })

    const played = scenes.graphFor(screen.id)
    const bg = played.getChildren(instance.id).find((node) => node.name === 'Bg')
    const fill = bg?.fills.at(0)
    const stroke = bg?.strokes.at(0)
    if (!bg || !fill || !stroke) throw new Error('missing paint on Bg')

    expect(resolveFillColor(fill, 0, bg, played)).toEqual(BLUE)
    expect(resolveStrokeColor(stroke, 0, bg, played)).toEqual(BLUE)

    const untouched = played.getNode(staticBox.id)
    const untouchedFill = untouched?.fills.at(0)
    if (!untouched || !untouchedFill) throw new Error('missing staticBox')
    expect(resolveFillColor(untouchedFill, 0, untouched, played)).toEqual(BLUE)
  })

  test('Set variable (color) updates swapped instances on other cached frames and non-color Set variable rewrites no layer', () => {
    const { graph, theme, col, hover, screen, instance } = boundVariantDocument()
    const count = graph.createVariable('count', 'FLOAT', theme.id, 0)
    const other = graph.createNode('FRAME', graph.getPages()[0].id, {
      name: 'Other',
      x: 400,
      width: 320,
      height: 480
    })

    const scenes = createPlayScenes(() => graph)
    scenes.run(startSession(screen.id), {
      sourceId: instance.id,
      action: changeToAction(hover.id),
      transition: null
    })

    // Non-color Set variable must not rewrite any layer on the swapped scene.
    let updates = 0
    const stop = scenes.graphFor(screen.id).onNodeEvents({ updated: () => (updates += 1) })
    scenes.run(startSession(other.id), {
      sourceId: other.id,
      action: { type: 'SET_VARIABLE', variableId: count.id, value: { kind: 'number', value: 3 } },
      transition: null
    })
    stop()
    expect(updates).toBe(0)

    // Color Set variable from Other refreshes the swapped instance cached on Screen.
    scenes.run(startSession(other.id), {
      sourceId: other.id,
      action: { type: 'SET_VARIABLE', variableId: col.id, value: { kind: 'color', value: BLUE } },
      transition: null
    })
    const played = scenes.graphFor(screen.id)
    const bg = played.getChildren(instance.id).find((node) => node.name === 'Bg')
    const bgFill = bg?.fills.at(0)
    if (!bg || !bgFill) throw new Error('missing Bg on cached Screen')
    expect(resolveFillColor(bgFill, 0, bg, played)).toEqual(BLUE)
  })

  test('Set variable (number) updates a swapped bound paint whose color is computed from it', () => {
    const { graph, theme, col, hover, screen, instance } = boundVariantDocument()
    const amount = graph.createVariable('amount', 'FLOAT', theme.id, 100)
    const derived = graph.createVariable('derived', 'COLOR', theme.id, {
      expression: 'COMPOSE_COLOR',
      color: { aliasId: col.id },
      opacity: { aliasId: amount.id }
    })
    const hoverBg = graph.getChildren(hover.id).find((node) => node.name === 'Bg')
    if (!hoverBg) throw new Error('missing Bg on Hover')
    graph.bindVariable(hoverBg.id, 'strokes/0/color', derived.id)
    const scenes = createPlayScenes(() => graph)
    const session = startSession(screen.id)

    scenes.run(session, {
      sourceId: instance.id,
      action: changeToAction(hover.id),
      transition: null
    })
    scenes.run(session, {
      sourceId: screen.id,
      action: { type: 'SET_VARIABLE', variableId: amount.id, value: { kind: 'number', value: 50 } },
      transition: null
    })

    const played = scenes.graphFor(screen.id)
    const bg = played.getChildren(instance.id).find((node) => node.name === 'Bg')
    const stroke = bg?.strokes.at(0)
    if (!bg || !stroke) throw new Error('missing stroke on Bg')
    // Binding keeps the variable's alpha as the paint's opacity.
    expect(stroke.opacity).toBeCloseTo(0.5)
  })
})
