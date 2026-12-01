import { expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import { SceneGraph } from '@pairdraw/scene-graph'
import { recordInstanceOverride } from '@pairdraw/scene-graph/instances'

import { expectDefined } from '#core-tests/helpers/assert'

import { populateFigInternalPages } from '#core/kiwi/fig/session/document-state'

const fill = (r: number) => [
  { type: 'SOLID' as const, color: { r, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }
]

function setup() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('Missing page')
  const component = graph.createNode('COMPONENT', page.id, {
    name: 'Card',
    width: 100,
    height: 100
  })
  const child = graph.createNode('RECTANGLE', component.id, {
    name: 'Background',
    width: 100,
    height: 100,
    fills: fill(1)
  })
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  editor.select([child.id])
  const style = expectDefined(editor.createStyleFromSelection('fill', 'Accent'), 'fill style')
  const instance = expectDefined(
    graph.createInstance(component.id, page.id),
    'instance'
  )
  const linked = graph.createNode('RECTANGLE', page.id, {
    name: 'Linked',
    width: 20,
    height: 20,
    fills: fill(1),
    fillStyleId: style.source.id
  })
  const local = graph.createNode('RECTANGLE', page.id, {
    name: 'Local',
    width: 20,
    height: 20,
    fills: fill(0.5)
  })
  return { graph, editor, style, component, child, instance, linked, local }
}

test('an edited fill definition updates linked layers, an instance, and undoes once', () => {
  const { graph, editor, style, child, instance, linked, local } = setup()
  const copy = expectDefined(
    graph.getChildren(instance.id).find((node) => node.name === 'Background'),
    'instance child'
  )
  expect(child.fills[0]?.color).toMatchObject({ r: 1 })

  editor.updateSharedStyle(expectDefined(style.source.id, 'style id'), 'fill', { fills: fill(0) })

  expect(child.fills[0]?.color).toMatchObject({ r: 0 })
  expect(copy.fills[0]?.color).toMatchObject({ r: 0 })
  expect(linked.fills[0]?.color).toMatchObject({ r: 0 })
  expect(linked.fillStyleId).toBe(style.source.id)
  expect(local.fills[0]?.color).toMatchObject({ r: 0.5 })
  expect(local.fillStyleId).toBeNull()

  editor.undo.undo()
  expect(child.fills[0]?.color).toMatchObject({ r: 1 })
  expect(copy.fills[0]?.color).toMatchObject({ r: 1 })
  expect(linked.fills[0]?.color).toMatchObject({ r: 1 })
  expect(graph.getNode(style.id)?.fills[0]?.color).toMatchObject({ r: 1 })
})

test('a rename leaves linked layers their own names and descriptions', () => {
  const { graph, editor, style, child, linked } = setup()

  editor.updateSharedStyle(expectDefined(style.source.id, 'style id'), 'fill', {
    name: 'Brand/Accent',
    symbolDescription: 'Primary brand fill.',
    fills: fill(0)
  })

  expect(graph.getNode(style.id)?.name).toBe('Brand/Accent')
  expect(child.name).toBe('Background')
  expect(linked.name).toBe('Linked')
  expect(linked.fills[0]?.color).toMatchObject({ r: 0 })
})

test('an explicit instance fill override keeps its value while a rename and other fields land', () => {
  const { graph, editor, style, child, instance, linked } = setup()
  const copy = expectDefined(
    graph.getChildren(instance.id).find((node) => node.name === 'Background'),
    'instance child'
  )
  graph.updateNode(copy.id, { fills: fill(0.25) })
  recordInstanceOverride(graph, copy.id, ['fills'])
  expect(copy.fills[0]?.color).toMatchObject({ r: 0.25 })

  editor.updateSharedStyle(expectDefined(style.source.id, 'style id'), 'fill', { name: 'Brand/Accent', fills: fill(0) })

  expect(copy.name).toBe('Background')
  expect(copy.fills[0]?.color).toMatchObject({ r: 0.25 })
  expect(child.fills[0]?.color).toMatchObject({ r: 0 })
  expect(linked.fills[0]?.color).toMatchObject({ r: 0 })

  editor.undo.undo()
  expect(graph.getNode(style.id)?.name).toBe('Accent')
  expect(copy.fills[0]?.color).toMatchObject({ r: 0.25 })
  expect(child.fills[0]?.color).toMatchObject({ r: 1 })
  expect(linked.fills[0]?.color).toMatchObject({ r: 1 })
})

test('an overridden text field stays while the style’s other fields reach the copy', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('Missing page')
  const component = graph.createNode('COMPONENT', page.id, { name: 'Label card', width: 100, height: 40 })
  const text = graph.createNode('TEXT', component.id, {
    name: 'Label',
    text: 'Hello',
    width: 80,
    height: 20,
    fontSize: 16,
    lineHeight: { unit: 'PIXELS', value: 20 },
    fontFamily: 'Inter'
  })
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  editor.select([text.id])
  const style = expectDefined(editor.createStyleFromSelection('text', 'Label style'), 'text style')
  const instance = expectDefined(graph.createInstance(component.id, page.id), 'instance')
  const copy = expectDefined(
    graph.getChildren(instance.id).find((node) => node.name === 'Label'),
    'instance text'
  )
  graph.updateNode(copy.id, { fontSize: 30 })
  recordInstanceOverride(graph, copy.id, ['fontSize'])

  editor.updateSharedStyle(expectDefined(style.source.id, 'style id'), 'text', {
    fontSize: 24,
    lineHeight: { unit: 'PIXELS', value: 32 }
  })

  expect(copy.fontSize).toBe(30)
  expect(copy.lineHeight).toEqual({ unit: 'PIXELS', value: 32 })
  expect(text.fontSize).toBe(24)
  expect(text.lineHeight).toEqual({ unit: 'PIXELS', value: 32 })

  editor.undo.undo()
  expect(copy.fontSize).toBe(30)
  expect(copy.lineHeight).toEqual({ unit: 'PIXELS', value: 20 })
  expect(text.fontSize).toBe(16)
  expect(text.lineHeight).toEqual({ unit: 'PIXELS', value: 20 })
})

test('a text definition rename, description, and face change apply to the style and its text', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('Missing page')
  const text = graph.createNode('TEXT', page.id, {
    name: 'Label',
    text: 'Hello',
    width: 80,
    height: 20,
    fontSize: 16,
    fontFamily: 'Inter'
  })
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  editor.select([text.id])
  const style = expectDefined(
    editor.createStyleFromSelection('text', 'Label style'),
    'text style'
  )
  editor.updateSharedStyle(expectDefined(style.source.id, 'style id'), 'text', {
    name: 'Body/Label',
    symbolDescription: 'Used for form labels.',
    fontSize: 24,
    lineHeight: { unit: 'PIXELS', value: 32 }
  })
  expect(graph.getNode(style.id)).toMatchObject({
    name: 'Body/Label',
    symbolDescription: 'Used for form labels.',
    fontSize: 24
  })
  expect(text.fontSize).toBe(24)
  expect(text.lineHeight).toEqual({ unit: 'PIXELS', value: 32 })
})

test('a style definition and its linked layer survive a fresh .fig parse', async () => {
  const { graph, editor, style, linked } = setup()
  editor.updateSharedStyle(expectDefined(style.source.id, 'style id'), 'fill', {
    name: 'Brand/Accent',
    symbolDescription: 'Primary brand fill.',
    fills: fill(0)
  })
  const reopened = await parseFigFile((await exportFigFile(graph)).slice().buffer)
  populateFigInternalPages(reopened)
  const styleNode = [...reopened.nodes.values()].find(
    (node) => node.sharedStyleType !== null && node.name === 'Brand/Accent'
  )
  expect(styleNode).toMatchObject({
    name: 'Brand/Accent',
    symbolDescription: 'Primary brand fill.'
  })
  expect(styleNode?.fills[0]?.color).toMatchObject({ r: 0 })
  const layer = [...reopened.nodes.values()].find((node) => node.name === linked.name)
  expect(layer?.fills[0]?.color).toMatchObject({ r: 0 })
  const detached = [...reopened.nodes.values()].find((node) => node.name === 'Local')
  expect(detached?.fillStyleId ?? null).toBeNull()
})
