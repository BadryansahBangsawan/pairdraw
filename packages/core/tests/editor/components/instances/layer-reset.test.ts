import { beforeAll, describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'
import { registerTestFont, solidFill } from '#core-tests/helpers/figma-api'

import { createEditor } from '@pairdraw/core'
import { instanceOverrides } from '#core/figma-api/overrides'
import { FigmaAPI, type FigmaNodeProxy } from '@pairdraw/core/figma-api'
import { exportFigFile, parseFigFile } from '@pairdraw/core/io/formats/fig'
import { parseFigBuffer } from '@pairdraw/fig'
import { symbolOverridesOf } from '@pairdraw/fig/instance-overrides'
import type { NodeChange } from '@pairdraw/kiwi/fig/codec'
import { SceneGraph } from '@pairdraw/scene-graph'
import { recordInstanceOverride } from '@pairdraw/scene-graph/instances'
import {
  cloneInstanceOverrideState,
  setInstanceOverride
} from '@pairdraw/scene-graph/instances/overrides'

beforeAll(() => registerTestFont())

/** A component holding a rectangle and a text layer, and an instance showing it. */
function setup() {
  const graph = new SceneGraph()
  const figma = new FigmaAPI(graph)
  const component = figma.createComponent()
  component.name = 'Card'
  component.resize(120, 80)
  const box = expectDefined(figma.createRectangle(), 'rectangle')
  box.name = 'Box'
  box.fills = [solidFill({ r: 0, g: 1, b: 0, a: 1 })]
  component.appendChild(box)
  const label = expectDefined(figma.createText(), 'text')
  label.name = 'Label'
  label.characters = 'Main'
  component.appendChild(label)
  const instance = expectDefined(component.createInstance(), 'instance')
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  const [copyBox, copyLabel] = instance.children as FigmaNodeProxy[]
  return { editor, instance, copyBox, copyLabel }
}

const fillColor = (node: FigmaNodeProxy) => {
  const fills = node.fills
  if (!Array.isArray(fills)) return undefined
  const [fill] = fills as { color?: { r: number; g: number; b: number } }[]
  return fill?.color
}

describe('resetting the changes on one layer of an instance', () => {
  test('reports which layers carry their own changes', () => {
    const { editor, copyBox, copyLabel } = setup()
    expect(editor.layerHasOverrides(copyLabel.id)).toBe(false)
    copyLabel.characters = 'Changed'
    expect(editor.layerHasOverrides(copyLabel.id)).toBe(true)
    expect(editor.layerHasOverrides(copyBox.id)).toBe(false)
  })

  test('gives one layer back its component value and leaves the other changes', () => {
    const { editor, instance, copyBox, copyLabel } = setup()
    copyBox.fills = [solidFill({ r: 1, g: 0, b: 0, a: 1 })]
    copyLabel.characters = 'Changed'

    editor.resetLayerOverrides(copyLabel.id)

    expect(copyLabel.characters).toBe('Main')
    expect(fillColor(copyBox)).toEqual({ r: 1, g: 0, b: 0 })
    expect(editor.instanceHasOverrides(instance.id)).toBe(true)
    expect(editor.layerHasOverrides(copyLabel.id)).toBe(false)

    editor.undoAction()
    expect(copyLabel.characters).toBe('Changed')
  })
})

/** A card whose Content slot the instance fills with a rectangle of its own. */
function slotSetup() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const component = graph.createNode('COMPONENT', page.id, {
    name: 'Card',
    componentPropertyDefinitions: [
      { id: 'slot:content', name: 'Content', type: 'SLOT', defaultValue: '' }
    ]
  })
  const placeholder = graph.createNode('FRAME', component.id, {
    name: 'Slot',
    width: 100,
    height: 100,
    componentPropertyReferences: [{ field: 'SLOT_CONTENT', propertyId: 'slot:content' }]
  })
  const instance = expectDefined(graph.createInstance(component.id, page.id), 'instance')
  const instanceSlot = expectDefined(
    [...graph.nodes.values()].find(
      (node) => node.name === 'Slot' && node.id !== placeholder.id && node.parentId === instance.id
    ),
    'slot on the instance'
  )
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  const content = graph.createNode('RECTANGLE', instanceSlot.id, {
    name: 'Content',
    width: 30,
    height: 30
  })
  return { editor, graph, instance, instanceSlot, content, placeholder }
}

describe('slot content inside an instance', () => {
  test('keeps its edit through a sync, though no reset offers to undo it', () => {
    const { editor, graph, instance, content } = slotSetup()
    editor.updateNode(content.id, {
      fills: [solidFill({ r: 1, g: 0, b: 0, a: 1 })] as never
    })
    // The edit is recorded so the sync re-derives the layer with it, but Figma lists no
    // slot-content layer as an override.
    expect(instance.instanceOverrides.descendants.get(content.id)?.has('fills')).toBe(true)
    expect(instanceOverrides(graph, instance).map((entry) => entry.id)).not.toContain(content.id)
    graph.syncInstance(instance.id)
    expect(
      (graph.getNode(content.id)?.fills[0] as { color?: { r: number } })?.color
    ).toMatchObject({ r: 1, g: 0, b: 0 })
  })

  test('does not read as an override of its own, and neither reset changes it', () => {
    const { editor, graph, instance, content } = slotSetup()
    editor.updateNode(content.id, {
      fills: [solidFill({ r: 1, g: 0, b: 0, a: 1 })] as never
    })
    const fill = () => (graph.getNode(content.id)?.fills[0] as { color?: { r: number } })?.color

    expect(editor.layerHasOverrides(content.id)).toBe(false)
    expect(editor.overriddenFields(content.id)).toEqual(new Set())
    expect(editor.instanceHasOverrides(instance.id)).toBe(false)

    editor.resetLayerOverrides(content.id)
    expect(fill()).toMatchObject({ r: 1, g: 0, b: 0 })
    editor.resetInstanceOverrides(instance.id)
    expect(fill()).toMatchObject({ r: 1, g: 0, b: 0 })
    expect(graph.getNode(content.id)).toBeDefined()
  })

  test('ignores an assignment an older file saved for slot content', () => {
    const { editor, graph, instance, content } = slotSetup()
    // An older file can carry a saved entry for a slot-content layer; it must not offer a reset.
    const state = cloneInstanceOverrideState(instance.instanceOverrides)
    setInstanceOverride(state, instance.id, content.id, 'fills', [
      solidFill({ r: 1, g: 0, b: 0, a: 1 })
    ] as never)
    graph.updateNode(instance.id, { instanceOverrides: state })

    expect(editor.layerHasOverrides(content.id)).toBe(false)
    expect(editor.overriddenFields(content.id)).toEqual(new Set())
    expect(editor.instanceHasOverrides(instance.id)).toBe(false)
  })

  test('keeps the slot frame itself an override the layer reset can restore', () => {
    const { editor, graph, instanceSlot } = slotSetup()
    editor.updateNode(instanceSlot.id, {
      fills: [solidFill({ r: 0, g: 1, b: 0, a: 1 })] as never
    })
    expect(editor.layerHasOverrides(instanceSlot.id)).toBe(true)
    editor.resetLayerOverrides(instanceSlot.id)
    expect(
      (graph.getNode(instanceSlot.id)?.fills[0] as { color?: { r: number } })?.color?.r
    ).not.toBe(0)
  })
})

/** An inner component shown inside an outer one, whose instance holds both layers. */
function nestedSetup() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const inner = graph.createNode('COMPONENT', page.id, { name: 'Inner' })
  graph.createNode('TEXT', inner.id, { name: 'Label', text: 'Inner' })
  const outer = graph.createNode('COMPONENT', page.id, { name: 'Outer' })
  const box = graph.createNode('RECTANGLE', outer.id, {
    name: 'Box',
    width: 20,
    height: 20,
    fills: [solidFill({ r: 0, g: 1, b: 0, a: 1 })] as never
  })
  graph.createInstance(inner.id, outer.id)
  const instance = expectDefined(graph.createInstance(outer.id, page.id), 'outer instance')
  const editor = createEditor({ graph, skipInitialGraphSetup: true })
  const nested = expectDefined(
    [...graph.nodes.values()].find(
      (node) => node.type === 'INSTANCE' && node.id !== instance.id && node.parentId === instance.id
    ),
    'nested instance'
  )
  const text = expectDefined(
    [...graph.nodes.values()].find(
      (node) =>
        node.type === 'TEXT' && node.parentId && graph.isDescendant(node.parentId, nested.id)
    ),
    'nested text'
  )
  const copyBox = expectDefined(
    [...graph.nodes.values()].find(
      (node) => node.name === 'Box' && node.id !== box.id && node.parentId === instance.id
    ),
    'box copy'
  )
  return { editor, graph, instance, nested, text, copyBox }
}

describe('layers inside a nested instance', () => {
  test('resets the layer without touching the sibling or the outer instance', () => {
    const { editor, graph, nested, text, copyBox } = nestedSetup()
    graph.updateNode(text.id, { text: 'Edited' })
    recordInstanceOverride(graph, text.id, ['text'])
    graph.updateNode(copyBox.id, { fills: [solidFill({ r: 1, g: 0, b: 0, a: 1 })] as never })
    recordInstanceOverride(graph, copyBox.id, ['fills'])

    expect(editor.layerHasOverrides(text.id)).toBe(true)
    editor.resetLayerOverrides(text.id)

    expect(graph.getNode(text.id)?.text).toBe('Inner')
    expect((graph.getNode(copyBox.id)?.fills[0] as { color?: { r: number } })?.color).toMatchObject(
      {
        r: 1,
        g: 0,
        b: 0
      }
    )
    expect(editor.layerHasOverrides(text.id)).toBe(false)
    void nested
  })

  test('resets the nested instance itself, keeping its link and layers', () => {
    const { editor, graph, nested, text } = nestedSetup()
    graph.updateNode(text.id, { text: 'Edited' })
    recordInstanceOverride(graph, text.id, ['text'])
    const componentId = graph.getNode(nested.id)?.componentId
    expect(editor.layerHasOverrides(nested.id)).toBe(true)

    editor.resetLayerOverrides(nested.id)

    expect(graph.getNode(text.id)?.text).toBe('Inner')
    expect(graph.getNode(nested.id)?.componentId).toBe(componentId)
    expect(graph.getNode(nested.id)?.childIds).toHaveLength(1)
    expect(editor.layerHasOverrides(nested.id)).toBe(false)
  })
})

describe('saving after a per-layer reset', () => {
  test('drops exactly that layer from the instance record and keeps its sibling', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const component = graph.createNode('COMPONENT', page.id, { name: 'Card' })
    const box = graph.createNode('RECTANGLE', component.id, {
      name: 'Box',
      width: 20,
      height: 20,
      fills: [solidFill({ r: 0, g: 1, b: 0, a: 1 })] as never
    })
    graph.createNode('TEXT', component.id, { name: 'Label', text: 'Main' })
    const instance = expectDefined(graph.createInstance(component.id, page.id), 'instance')
    const copyBox = expectDefined(
      [...graph.nodes.values()].find((node) => node.name === 'Box' && node.id !== box.id),
      'box copy'
    )
    const copyText = expectDefined(
      [...graph.nodes.values()].find(
        (node) => node.type === 'TEXT' && node.parentId === instance.id
      ),
      'text copy'
    )
    graph.updateNode(copyBox.id, { fills: [solidFill({ r: 1, g: 0, b: 0, a: 1 })] as never })
    recordInstanceOverride(graph, copyBox.id, ['fills'])
    graph.updateNode(copyText.id, { text: 'Edited' })
    recordInstanceOverride(graph, copyText.id, ['text'])

    const saved = await exportFigFile(graph)
    const reopened = await parseFigFile(saved.slice().buffer)
    const editor = createEditor({ graph: reopened, skipInitialGraphSetup: true })
    const reopenedText = expectDefined(
      [...reopened.nodes.values()].find((node) => node.type === 'TEXT' && node.text === 'Edited'),
      'edited text'
    )
    editor.resetLayerOverrides(reopenedText.id)
    const patched = await exportFigFile(reopened)

    const records = parseFigBuffer(patched.slice().buffer).nodeChanges as NodeChange[]
    const instanceRecord = expectDefined(
      records.find((record) => record.type === 'INSTANCE'),
      'instance record'
    )
    expect(symbolOverridesOf(instanceRecord)).toHaveLength(1)

    const back = await parseFigFile(patched.slice().buffer)
    expect(
      [...back.nodes.values()].filter((node) => node.type === 'TEXT').map((node) => node.text)
    ).toEqual(['Main', 'Main'])
    expect(
      [...back.nodes.values()]
        .filter((node) => node.name === 'Box')
        .map((node) => (node.fills[0] as { color?: { r: number } })?.color?.r)
    ).toEqual([0, 1])
  })
})

describe('reading and resetting one overridden property', () => {
  test('reports the fields a layer changed, and none for slot content', () => {
    const { editor, copyBox, copyLabel } = setup()
    expect(editor.overriddenFields(copyBox.id)).toEqual(new Set())

    copyBox.fills = [solidFill({ r: 1, g: 0, b: 0, a: 1 })]
    copyLabel.characters = 'Changed'

    expect(editor.overriddenFields(copyBox.id)).toEqual(new Set(['fills']))
    // Retyping a text layer also moves its box, so the size override is real, not noise.
    expect(editor.overriddenFields(copyLabel.id)).toEqual(new Set(['text', 'width']))
  })

  test('resets one property and leaves the others, in one undo step', () => {
    const { editor, copyBox, copyLabel } = setup()
    copyBox.fills = [solidFill({ r: 1, g: 0, b: 0, a: 1 })]
    copyLabel.characters = 'Changed'

    editor.resetLayerOverrideFields(copyBox.id, ['fills'])

    expect(editor.overriddenFields(copyBox.id)).toEqual(new Set())
    expect(copyLabel.characters).toBe('Changed')

    editor.undoAction()
    expect(editor.overriddenFields(copyBox.id)).toEqual(new Set(['fills']))
    expect(fillColor(copyBox)).toEqual({ r: 1, g: 0, b: 0 })
    expect(editor.graph.getNode(copyLabel.id)?.text).toBe('Changed')
  })
})

describe('resetting one field on an instance', () => {
  test('leaves the same field on a child layer', () => {
    const { editor, instance, copyBox, copyLabel } = setup()
    copyBox.fills = [solidFill({ r: 1, g: 0, b: 0, a: 1 })]
    copyLabel.characters = 'Changed'
    instance.fills = [solidFill({ r: 0, g: 0, b: 1, a: 1 })]

    expect(editor.overriddenFields(instance.id)).toEqual(new Set(['fills']))
    editor.resetLayerOverrideFields(instance.id, ['fills'])

    expect(editor.overriddenFields(instance.id)).toEqual(new Set())
    expect(editor.overriddenFields(copyBox.id)).toEqual(new Set(['fills']))
    expect(editor.overriddenFields(copyLabel.id)).toEqual(new Set(['text', 'width']))
  })

  test('the reverse: resetting a child leaves the instance’s own field', () => {
    const { editor, instance, copyBox } = setup()
    copyBox.fills = [solidFill({ r: 1, g: 0, b: 0, a: 1 })]
    instance.fills = [solidFill({ r: 0, g: 0, b: 1, a: 1 })]

    editor.resetLayerOverrideFields(copyBox.id, ['fills'])

    expect(editor.overriddenFields(copyBox.id)).toEqual(new Set())
    expect(editor.overriddenFields(instance.id)).toEqual(new Set(['fills']))
  })
})

describe('reset fields stand for the keys they are mapped from', () => {
  test('resets a styled-range override from the typography row', () => {
    const { editor, instance, copyLabel } = setup()
    const owner = expectDefined(editor.graph.getNode(instance.id), 'instance')
    const state = cloneInstanceOverrideState(owner.instanceOverrides)
    setInstanceOverride(state, instance.id, copyLabel.id, 'styleRuns', [])
    editor.graph.updateNode(instance.id, { instanceOverrides: state })
    expect(editor.overriddenFields(copyLabel.id)).toEqual(new Set(['text']))

    editor.resetLayerOverrideFields(copyLabel.id, ['text'])

    expect(editor.overriddenFields(copyLabel.id)).toEqual(new Set())
    expect(
      editor.graph.getNode(instance.id)?.instanceOverrides.descendants.get(copyLabel.id)
    ).toBeUndefined()
  })

  test('resets a style id through the row that owns it', () => {
    const { editor, instance, copyBox } = setup()
    const owner = expectDefined(editor.graph.getNode(instance.id), 'instance')
    const state = cloneInstanceOverrideState(owner.instanceOverrides)
    setInstanceOverride(state, instance.id, copyBox.id, 'fillStyleId', 'style:1')
    editor.graph.updateNode(instance.id, { instanceOverrides: state })
    expect(editor.overriddenFields(copyBox.id)).toEqual(new Set(['fills']))

    editor.resetLayerOverrideFields(copyBox.id, ['fills'])

    expect(editor.overriddenFields(copyBox.id)).toEqual(new Set())
  })
})

describe('overrides recorded on a nested instance', () => {
  test('are read and reset on the instance that owns them', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const inner = graph.createNode('COMPONENT', page.id, { name: 'Inner', width: 100, height: 100 })
    const innerBox = graph.createNode('RECTANGLE', inner.id, { width: 40, height: 40 })
    const outer = graph.createNode('COMPONENT', page.id, { name: 'Outer', width: 120, height: 120 })
    expectDefined(graph.createInstance(inner.id, outer.id), 'nested instance')
    const instance = expectDefined(graph.createInstance(outer.id, page.id), 'outer instance')
    const editor = createEditor({ graph, skipInitialGraphSetup: true })
    const nested = expectDefined(
      [...graph.nodes.values()].find(
        (node) => node.type === 'INSTANCE' && node.parentId === instance.id
      ),
      'nested copy'
    )
    const copy = expectDefined(
      graph.getChildren(nested.id).find((child) => child.type === 'RECTANGLE'),
      'nested rectangle'
    )
    void innerBox

    editor.updateNode(copy.id, { fills: [solidFill({ r: 1, g: 0, b: 0, a: 1 })] as never })

    expect(editor.overriddenFields(copy.id)).toEqual(new Set(['fills']))
    editor.resetLayerOverrideFields(copy.id, ['fills'])
    expect(editor.overriddenFields(copy.id)).toEqual(new Set())
  })
})

describe('a property reset', () => {
  test('returns with redo after an undo', () => {
    const { editor, copyBox } = setup()
    copyBox.fills = [solidFill({ r: 1, g: 0, b: 0, a: 1 })]
    editor.resetLayerOverrideFields(copyBox.id, ['fills'])
    expect(editor.overriddenFields(copyBox.id)).toEqual(new Set())

    editor.undoAction()
    expect(editor.overriddenFields(copyBox.id)).toEqual(new Set(['fills']))
    editor.redoAction()
    expect(editor.overriddenFields(copyBox.id)).toEqual(new Set())
  })
})
