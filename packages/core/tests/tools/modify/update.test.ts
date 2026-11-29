import { beforeAll, describe, expect, test } from 'bun:test'

import { registerTestFont } from '#core-tests/helpers/figma-api'

import { FigmaAPI } from '@pairdraw/core/figma-api'
import { SceneGraph } from '@pairdraw/scene-graph'

import { updateNode } from '#core/tools/modify/update'

// Text edits need the text's font loaded, as in Figma; this file must not rely on another's.
beforeAll(() => registerTestFont())

describe('update_node', () => {
  test('does not report a size it could not set on a layer inside an instance', async () => {
    const figma = new FigmaAPI(new SceneGraph())
    const component = figma.createComponent()
    const rect = figma.createRectangle()
    rect.resize(30, 30)
    component.appendChild(rect)
    const layer = component.createInstance().children[0]

    const result = await updateNode.execute(figma, { id: layer.id, width: 60, name: 'Badge' })

    expect(result).toEqual({ id: layer.id, updated: ['name'] })
    expect(layer.width).toBe(30)
  })

  // Figma 126: a resize to the size a layer has changes nothing; a new width fixes only the width.
  test('reports what a width-only resize changes on an auto layout frame', async () => {
    const figma = new FigmaAPI(new SceneGraph())
    const stack = figma.createFrame()
    stack.layoutMode = 'VERTICAL'
    stack.primaryAxisSizingMode = 'AUTO'
    stack.counterAxisSizingMode = 'AUTO'
    const item = figma.createRectangle()
    item.resize(40, 20)
    stack.appendChild(item)

    const same = await updateNode.execute(figma, { id: stack.id, width: stack.width })
    expect(same).toEqual({ id: stack.id, updated: [] })
    const wider = await updateNode.execute(figma, { id: stack.id, width: stack.width + 20 })

    expect(wider).toEqual({ id: stack.id, updated: ['size', 'layoutSizingHorizontal'] })
    expect([stack.layoutSizingHorizontal, stack.layoutSizingVertical]).toEqual(['FIXED', 'HUG'])
  })

  test('reports what a width-only resize changes on an auto-width text', async () => {
    const figma = new FigmaAPI(new SceneGraph())
    const text = figma.createText()
    text.characters = 'Label'

    const same = await updateNode.execute(figma, { id: text.id, width: text.width })
    expect(same).toEqual({ id: text.id, updated: [] })
    const wider = await updateNode.execute(figma, { id: text.id, width: text.width + 20 })

    expect(wider).toEqual({ id: text.id, updated: ['size', 'textAutoResize'] })
    expect(text.textAutoResize).toBe('HEIGHT')
  })

  test('sets the overflow scrolling of a frame, and refuses it on a layer that cannot scroll', async () => {
    const figma = new FigmaAPI(new SceneGraph())
    const list = figma.createFrame()
    const rect = figma.createRectangle()

    const result = await updateNode.execute(figma, { id: list.id, overflow_direction: 'VERTICAL' })
    expect(result).toEqual({ id: list.id, updated: ['overflowDirection'] })
    expect(list.overflowDirection).toBe('VERTICAL')

    const refused = await updateNode.execute(figma, {
      id: rect.id,
      name: 'Kept',
      overflow_direction: 'BOTH'
    })
    expect(refused).toEqual({
      error: 'Only a frame, component or instance scrolls; RECTANGLE "Rectangle" cannot.'
    })
    expect(rect.name).toBe('Rectangle')
  })

  test('sets how a layer moves while its parent scrolls', async () => {
    const figma = new FigmaAPI(new SceneGraph())
    const list = figma.createFrame()
    const nav = figma.createRectangle()

    const result = await updateNode.execute(figma, { id: nav.id, scroll_behavior: 'FIXED' })
    expect(result).toEqual({ id: nav.id, updated: ['scrollBehavior'] })
    expect(nav.scrollBehavior).toBe('FIXED')

    await updateNode.execute(figma, { id: nav.id, scroll_behavior: 'STICKY_SCROLLS' })
    expect(nav.scrollBehavior).toBe('STICKY_SCROLLS')
    await updateNode.execute(figma, { id: nav.id, scroll_behavior: 'SCROLLS' })
    expect(nav.scrollBehavior).toBe('SCROLLS')
    expect(list.scrollBehavior).toBe('SCROLLS')
  })
})

test('changes a boolean operation and refuses the field on another layer', async () => {
  const figma = new FigmaAPI(new SceneGraph())
  const first = figma.createRectangle()
  const second = figma.createRectangle()
  const boolean = figma.union([first, second], figma.currentPage)
  const changed = await updateNode.execute(figma, { id: boolean.id, boolean_operation: 'SUBTRACT' })
  expect(changed).toEqual({ id: boolean.id, updated: ['booleanOperation'] })
  expect(boolean.booleanOperation).toBe('SUBTRACT')

  const refusal = await updateNode.execute(figma, { id: first.id, boolean_operation: 'UNION' })
  expect(refusal).toMatchObject({ error: expect.stringContaining('Only a boolean operation') })
})
