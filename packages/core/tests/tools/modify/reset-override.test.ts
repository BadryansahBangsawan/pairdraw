import { expect, test } from 'bun:test'

import { PairdrawAPI } from '#core/pairdraw-api'
import { resetOverrideFields } from '#core/tools/modify'

import { registerTestFont } from '#core-tests/helpers/figma-api'
import { runTool, setupToolTest } from '#core-tests/helpers/tools'

function required<T>(value: T | null | undefined, what: string): T {
  if (value === null || value === undefined) throw new Error(`missing ${what}`)
  return value
}

function red() {
  return [
    { type: 'SOLID' as const, color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }
  ]
}

function blue() {
  return [
    { type: 'SOLID' as const, color: { r: 0, g: 0, b: 1, a: 1 }, opacity: 1, visible: true }
  ]
}

function instanceWithChild(fill: ReturnType<typeof blue>) {
  const { figma, graph } = setupToolTest()
  const component = figma.createComponent()
  const child = figma.createRectangle()
  child.resize(20, 20)
  child.fills = fill
  component.appendChild(child)
  const instance = component.createInstance()
  const copy = required(figma.getNodeById(graph.getChildren(instance.id)[0].id), 'instance child')
  return { figma, graph, instance, copy }
}

test('resets one field on a layer inside an instance', async () => {
  const { figma, graph, instance, copy } = instanceWithChild(blue())
  copy.fills = red()
  const result = await runTool(figma, 'reset_override_fields', {
    id: copy.id,
    fields: ['fills']
  })

  expect(result).toEqual({ id: copy.id, fields: ['fills'] })
  expect(graph.getNode(instance.id)?.instanceOverrides.descendants.get(copy.id)?.has('fills') ?? false).toBe(
    false
  )
  expect(graph.getNode(copy.id)?.fills[0]).toMatchObject({ color: { r: 0, g: 0, b: 1 } })
})

test('resets an override on the instance itself', async () => {
  const { figma, graph, instance } = instanceWithChild(blue())
  instance.opacity = 0.5
  const result = await runTool(figma, 'reset_override_fields', {
    id: instance.id,
    fields: ['opacity']
  })

  expect(result).toEqual({ id: instance.id, fields: ['opacity'] })
  expect(graph.getNode(instance.id)?.instanceOverrides.self.has('opacity')).toBe(false)
  expect(graph.getNode(instance.id)?.opacity).toBe(1)
})

test('a marker name clears the fields it stands for', async () => {
  const { figma, graph, instance, copy } = instanceWithChild(blue())
  copy.strokes = [
    { type: 'SOLID', color: { r: 0, g: 0, b: 0 }, opacity: 1, visible: true }
  ]
  copy.strokeWeight = 4
  await runTool(figma, 'reset_override_fields', { id: copy.id, fields: ['strokes'] })

  const state = graph.getNode(instance.id)?.instanceOverrides.descendants.get(copy.id)
  expect(state?.has('strokes') ?? false).toBe(false)
  expect(state?.has('strokeWeight') ?? false).toBe(false)
})

test('refuses slot content and unknown fields', async () => {
  await registerTestFont()
  const { figma, graph } = setupToolTest()
  const pairdraw = new PairdrawAPI(figma)
  const component = figma.createComponent()
  const slotFrame = figma.createFrame()
  component.appendChild(slotFrame)
  const label = figma.createText()
  label.characters = 'default'
  slotFrame.appendChild(label)
  pairdraw.createSlot(slotFrame)
  const instance = component.createInstance()
  const content = graph.getChildren(instance.id)[0]
  const text = required(figma.getNodeById(graph.getChildren(content.id)[0].id), 'slot text')
  text.characters = 'edited'

  const refused = await runTool(figma, 'reset_override_fields', {
    id: text.id,
    fields: ['text']
  })
  expect(refused).toMatchObject({ error: expect.stringContaining('slot content') })
  expect(graph.getNode(text.id)?.text).toBe('edited')

  const plainComponent = figma.createComponent()
  plainComponent.appendChild(figma.createRectangle())
  const plainInstance = plainComponent.createInstance()
  const plainChild = graph.getChildren(plainInstance.id)[0]
  const unknown = await runTool(figma, 'reset_override_fields', {
    id: plainChild.id,
    fields: ['nope']
  })
  expect(unknown).toMatchObject({ error: expect.stringContaining('nope') })
})

test('the tool is extended, not part of the AI-chat core set', async () => {
  expect(resetOverrideFields.name).toBe('reset_override_fields')
})
