import { expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'
import { parseColor } from '@pairdraw/scene-graph/color'
import {
  ownInstanceOverrides,
  setInstanceOverride
} from '@pairdraw/scene-graph/instances/overrides'

import { createEditor } from '#core/editor'

test('switching a variant preserves non-overridden bindings and modes through undo and redo', () => {
  const graph = new SceneGraph()
  const editor = createEditor({ graph })
  const pageId = editor.state.currentPageId

  const colors = graph.createCollection('Colors')
  const brand = graph.createVariable('brand', 'COLOR', colors.id, parseColor('#3B82F6'))
  const sizes = graph.createCollection('Sizes')
  const radiusMd = graph.createVariable('radius/md', 'FLOAT', sizes.id, 8)
  const theme = graph.createCollection('Theme')
  const darkModeId = 'dark'
  graph.addMode(theme.id, darkModeId, 'Dark')
  const density = graph.createCollection('Density')
  const compactModeId = 'compact'
  graph.addMode(density.id, compactModeId, 'Compact')

  const set = graph.createNode('COMPONENT_SET', pageId, {
    name: 'Button',
    componentPropertyDefinitions: [
      {
        id: 'state',
        name: 'State',
        type: 'VARIANT',
        defaultValue: 'Default',
        variantOptions: ['Default', 'Hover']
      }
    ]
  })
  const variantA = graph.createNode('COMPONENT', set.id, {
    name: 'State=Default',
    componentPropertyValues: { State: 'Default' }
  })
  const bgA = graph.createNode('RECTANGLE', variantA.id, {
    name: 'Bg',
    width: 100,
    height: 40,
    fills: [{ type: 'SOLID', color: parseColor('#EEEEEE'), opacity: 1, visible: true }],
    variableModes: { [density.id]: compactModeId }
  })
  graph.bindVariable(bgA.id, 'cornerRadius', radiusMd.id)

  const variantB = graph.createNode('COMPONENT', set.id, {
    name: 'State=Hover',
    componentPropertyValues: { State: 'Hover' }
  })
  const bgB = graph.createNode('RECTANGLE', variantB.id, {
    name: 'Bg',
    width: 100,
    height: 40,
    fills: [{ type: 'SOLID', color: parseColor('#DDDDDD'), opacity: 1, visible: true }],
    variableModes: { [density.id]: compactModeId }
  })
  graph.bindVariable(bgB.id, 'cornerRadius', radiusMd.id)

  const instance = graph.createInstance(variantA.id, pageId)
  if (!instance) throw new Error('Expected instance')
  const bgCopy = graph.getChildren(instance.id).find((c) => c.name === 'Bg')
  if (!bgCopy) throw new Error('Expected Bg copy')

  graph.bindVariable(bgCopy.id, 'fills/0/color', brand.id)
  graph.updateNode(bgCopy.id, {
    variableModes: { ...bgCopy.variableModes, [theme.id]: darkModeId }
  })
  const overrides = ownInstanceOverrides(instance)
  setInstanceOverride(overrides, instance.id, bgCopy.id, 'boundVariables/fills/0/color')
  setInstanceOverride(overrides, instance.id, bgCopy.id, `variableModes/${theme.id}`)

  const expectPreserved = (expectedComponentId: string) => {
    const live = graph.getNode(instance.id)
    expect(live?.componentId).toBe(expectedComponentId)
    const bg = graph.getChildren(instance.id).find((c) => c.name === 'Bg')
    expect(bg?.boundVariables['fills/0/color']).toBe(brand.id)
    expect(bg?.boundVariables.cornerRadius).toBe(radiusMd.id)
    expect(bg?.variableModes[theme.id]).toBe(darkModeId)
    expect(bg?.variableModes[density.id]).toBe(compactModeId)
  }

  expect(editor.switchInstanceVariant(instance.id, 'State', 'Hover')).toMatchObject({
    kind: 'changed'
  })
  expectPreserved(variantB.id)

  editor.undo.undo()
  expectPreserved(variantA.id)

  editor.undo.redo()
  expectPreserved(variantB.id)
})

test('switching a variant keeps a binding and a mode removed on the instance removed through undo and redo', () => {
  const graph = new SceneGraph()
  const editor = createEditor({ graph })
  const pageId = editor.state.currentPageId

  const sizes = graph.createCollection('Sizes')
  const radiusMd = graph.createVariable('radius/md', 'FLOAT', sizes.id, 8)
  const density = graph.createCollection('Density')
  const compactModeId = 'compact'
  graph.addMode(density.id, compactModeId, 'Compact')

  const set = graph.createNode('COMPONENT_SET', pageId, {
    name: 'Button',
    componentPropertyDefinitions: [
      {
        id: 'state',
        name: 'State',
        type: 'VARIANT',
        defaultValue: 'Default',
        variantOptions: ['Default', 'Hover']
      }
    ]
  })
  const variants = ['Default', 'Hover'].map((state) => {
    const variant = graph.createNode('COMPONENT', set.id, {
      name: `State=${state}`,
      componentPropertyValues: { State: state }
    })
    const bg = graph.createNode('RECTANGLE', variant.id, {
      name: 'Bg',
      width: 100,
      height: 40,
      variableModes: { [density.id]: compactModeId }
    })
    graph.bindVariable(bg.id, 'cornerRadius', radiusMd.id)
    return variant
  })

  const instance = graph.createInstance(variants[0].id, pageId)
  if (!instance) throw new Error('Expected instance')
  const bgCopy = graph.getChildren(instance.id).find((c) => c.name === 'Bg')
  if (!bgCopy) throw new Error('Expected Bg copy')
  graph.unbindVariable(bgCopy.id, 'cornerRadius')
  graph.updateNode(bgCopy.id, { variableModes: {} })
  const overrides = ownInstanceOverrides(instance)
  setInstanceOverride(overrides, instance.id, bgCopy.id, 'boundVariables/cornerRadius')
  setInstanceOverride(overrides, instance.id, bgCopy.id, `variableModes/${density.id}`)

  const expectRemoved = (expectedComponentId: string) => {
    expect(graph.getNode(instance.id)?.componentId).toBe(expectedComponentId)
    const bg = graph.getChildren(instance.id).find((c) => c.name === 'Bg')
    expect(bg?.boundVariables.cornerRadius).toBeUndefined()
    expect(bg?.variableModes[density.id]).toBeUndefined()
  }
  expectRemoved(variants[0].id)

  expect(editor.switchInstanceVariant(instance.id, 'State', 'Hover')).toMatchObject({
    kind: 'changed'
  })
  expectRemoved(variants[1].id)
  editor.undo.undo()
  expectRemoved(variants[0].id)
  editor.undo.redo()
  expectRemoved(variants[1].id)
})

test('switching a variant draws a kept fill binding in its own colour through undo and redo', () => {
  const graph = new SceneGraph()
  const editor = createEditor({ graph })
  const pageId = editor.state.currentPageId

  const colors = graph.createCollection('Colors')
  const red = graph.createVariable('red', 'COLOR', colors.id, parseColor('#FF0000'))
  const brand = graph.createVariable('brand', 'COLOR', colors.id, parseColor('#0000FF'))

  const set = graph.createNode('COMPONENT_SET', pageId, {
    name: 'Button',
    componentPropertyDefinitions: [
      {
        id: 'state',
        name: 'State',
        type: 'VARIANT',
        defaultValue: 'Default',
        variantOptions: ['Default', 'Hover']
      }
    ]
  })
  const variants = ['Default', 'Hover'].map((state) => {
    const variant = graph.createNode('COMPONENT', set.id, {
      name: `State=${state}`,
      componentPropertyValues: { State: state }
    })
    const bg = graph.createNode('RECTANGLE', variant.id, {
      name: 'Bg',
      width: 100,
      height: 40,
      fills: [{ type: 'SOLID', color: parseColor('#FF0000'), opacity: 1, visible: true }]
    })
    graph.bindVariable(bg.id, 'fills/0/color', red.id)
    return variant
  })

  const instance = graph.createInstance(variants[0].id, pageId)
  if (!instance) throw new Error('Expected instance')
  const bgCopy = graph.getChildren(instance.id).find((c) => c.name === 'Bg')
  if (!bgCopy) throw new Error('Expected Bg copy')
  graph.bindVariable(bgCopy.id, 'fills/0/color', brand.id)
  graph.updateNode(bgCopy.id, {
    fills: [{ type: 'SOLID', color: parseColor('#0000FF'), opacity: 1, visible: true }]
  })
  setInstanceOverride(
    ownInstanceOverrides(instance),
    instance.id,
    bgCopy.id,
    'boundVariables/fills/0/color'
  )

  const expectBrand = (expectedComponentId: string) => {
    expect(graph.getNode(instance.id)?.componentId).toBe(expectedComponentId)
    const bg = graph.getChildren(instance.id).find((c) => c.name === 'Bg')
    expect(bg?.boundVariables['fills/0/color']).toBe(brand.id)
    const fill = bg?.fills[0]
    expect(fill?.type === 'SOLID' ? fill.color : undefined).toEqual(parseColor('#0000FF'))
  }

  editor.switchInstanceVariant(instance.id, 'State', 'Hover')
  expectBrand(variants[1].id)
  editor.undo.undo()
  expectBrand(variants[0].id)
  editor.undo.redo()
  expectBrand(variants[1].id)
})

test('switching a variant keeps a fill colour written over a bound fill', () => {
  const graph = new SceneGraph()
  const editor = createEditor({ graph })
  const pageId = editor.state.currentPageId

  const colors = graph.createCollection('Colors')
  const red = graph.createVariable('red', 'COLOR', colors.id, parseColor('#FF0000'))

  const set = graph.createNode('COMPONENT_SET', pageId, {
    name: 'Button',
    componentPropertyDefinitions: [
      {
        id: 'state',
        name: 'State',
        type: 'VARIANT',
        defaultValue: 'Default',
        variantOptions: ['Default', 'Hover']
      }
    ]
  })
  const variants = ['Default', 'Hover'].map((state) => {
    const variant = graph.createNode('COMPONENT', set.id, {
      name: `State=${state}`,
      componentPropertyValues: { State: state }
    })
    const bg = graph.createNode('RECTANGLE', variant.id, {
      name: 'Bg',
      width: 100,
      height: 40,
      fills: [{ type: 'SOLID', color: parseColor('#FF0000'), opacity: 1, visible: true }]
    })
    graph.bindVariable(bg.id, 'fills/0/color', red.id)
    return variant
  })

  const instance = graph.createInstance(variants[0].id, pageId)
  if (!instance) throw new Error('Expected instance')
  const bgCopy = graph.getChildren(instance.id).find((c) => c.name === 'Bg')
  if (!bgCopy) throw new Error('Expected Bg copy')
  graph.updateNode(bgCopy.id, {
    fills: [{ type: 'SOLID', color: parseColor('#00FF00'), opacity: 1, visible: true }]
  })
  setInstanceOverride(ownInstanceOverrides(instance), instance.id, bgCopy.id, 'fills')

  const expectWritten = (expectedComponentId: string) => {
    expect(graph.getNode(instance.id)?.componentId).toBe(expectedComponentId)
    const bg = graph.getChildren(instance.id).find((c) => c.name === 'Bg')
    expect(bg?.boundVariables['fills/0/color']).toBe(red.id)
    const fill = bg?.fills[0]
    expect(fill?.type === 'SOLID' ? fill.color : undefined).toEqual(parseColor('#00FF00'))
  }

  editor.switchInstanceVariant(instance.id, 'State', 'Hover')
  expectWritten(variants[1].id)
  editor.undo.undo()
  expectWritten(variants[0].id)
  editor.undo.redo()
  expectWritten(variants[1].id)
})

function childSolidFill(graph: SceneGraph, instanceId: string, name: string) {
  const child = graph.getChildren(instanceId).find((c) => c.name === name)
  if (!child) throw new Error(`Expected ${name}`)
  const fill = child.fills[0]
  return { child, color: fill?.type === 'SOLID' ? fill.color : undefined }
}

test('undoing a variant switch restores an override when variants name their layers differently', () => {
  const graph = new SceneGraph()
  const editor = createEditor({ graph })
  const pageId = editor.state.currentPageId

  const set = graph.createNode('COMPONENT_SET', pageId, {
    name: 'Card',
    componentPropertyDefinitions: [
      {
        id: 'state',
        name: 'State',
        type: 'VARIANT',
        defaultValue: 'A',
        variantOptions: ['A', 'B']
      }
    ]
  })
  const variantA = graph.createNode('COMPONENT', set.id, {
    name: 'State=A',
    componentPropertyValues: { State: 'A' }
  })
  const defaultFillA = parseColor('#EEEEEE')
  const defaultFillB = parseColor('#DDDDDD')
  const overrideFill = parseColor('#10B981')
  graph.createNode('RECTANGLE', variantA.id, {
    name: 'Bg',
    width: 100,
    height: 40,
    fills: [{ type: 'SOLID', color: defaultFillA, opacity: 1, visible: true }]
  })

  const variantB = graph.createNode('COMPONENT', set.id, {
    name: 'State=B',
    componentPropertyValues: { State: 'B' }
  })
  graph.createNode('RECTANGLE', variantB.id, {
    name: 'Background',
    width: 100,
    height: 40,
    fills: [{ type: 'SOLID', color: defaultFillB, opacity: 1, visible: true }]
  })

  const instance = graph.createInstance(variantA.id, pageId)
  if (!instance) throw new Error('Expected instance')
  const { child: bgCopy } = childSolidFill(graph, instance.id, 'Bg')

  editor.updateNodeWithUndo(
    bgCopy.id,
    { fills: [{ type: 'SOLID', color: overrideFill, opacity: 1, visible: true }] },
    'Fill'
  )
  expect(
    graph.getNode(instance.id)?.instanceOverrides.descendants.get(bgCopy.id)?.has('fills')
  ).toBe(true)

  expect(editor.switchInstanceVariant(instance.id, 'State', 'B')).toMatchObject({
    kind: 'changed'
  })
  expect(graph.getNode(instance.id)?.componentId).toBe(variantB.id)
  expect(childSolidFill(graph, instance.id, 'Background').color).toEqual(defaultFillB)
  expect(graph.getNode(instance.id)?.instanceOverrides.descendants.size).toBe(0)

  editor.undo.undo()
  const afterUndo = graph.getNode(instance.id)
  expect(afterUndo?.componentId).toBe(variantA.id)
  const restored = childSolidFill(graph, instance.id, 'Bg')
  expect(restored.color).toEqual(overrideFill)
  expect(afterUndo?.instanceOverrides.descendants.get(restored.child.id)?.has('fills')).toBe(true)

  editor.undo.redo()
  const afterRedo = graph.getNode(instance.id)
  expect(afterRedo?.componentId).toBe(variantB.id)
  expect(childSolidFill(graph, instance.id, 'Background').color).toEqual(defaultFillB)
  expect(afterRedo?.instanceOverrides.descendants.size).toBe(0)
})

test('switching variants with matching layer names keeps fill override through switch, undo, and redo', () => {
  const graph = new SceneGraph()
  const editor = createEditor({ graph })
  const pageId = editor.state.currentPageId

  const set = graph.createNode('COMPONENT_SET', pageId, {
    name: 'Card',
    componentPropertyDefinitions: [
      {
        id: 'state',
        name: 'State',
        type: 'VARIANT',
        defaultValue: 'A',
        variantOptions: ['A', 'B']
      }
    ]
  })
  const defaultFillA = parseColor('#EEEEEE')
  const defaultFillB = parseColor('#DDDDDD')
  const overrideFill = parseColor('#10B981')

  const variantA = graph.createNode('COMPONENT', set.id, {
    name: 'State=A',
    componentPropertyValues: { State: 'A' }
  })
  graph.createNode('RECTANGLE', variantA.id, {
    name: 'Bg',
    width: 100,
    height: 40,
    fills: [{ type: 'SOLID', color: defaultFillA, opacity: 1, visible: true }]
  })

  const variantB = graph.createNode('COMPONENT', set.id, {
    name: 'State=B',
    componentPropertyValues: { State: 'B' }
  })
  graph.createNode('RECTANGLE', variantB.id, {
    name: 'Bg',
    width: 100,
    height: 40,
    fills: [{ type: 'SOLID', color: defaultFillB, opacity: 1, visible: true }]
  })

  const instance = graph.createInstance(variantA.id, pageId)
  if (!instance) throw new Error('Expected instance')
  const bgCopy = graph.getChildren(instance.id).find((c) => c.name === 'Bg')
  if (!bgCopy) throw new Error('Expected Bg copy')

  editor.updateNodeWithUndo(
    bgCopy.id,
    { fills: [{ type: 'SOLID', color: overrideFill, opacity: 1, visible: true }] },
    'Fill'
  )

  const expectOverride = (expectedComponentId: string) => {
    const live = graph.getNode(instance.id)
    expect(live?.componentId).toBe(expectedComponentId)
    const bg = graph.getChildren(instance.id).find((c) => c.name === 'Bg')
    if (!bg) throw new Error('Expected Bg')
    expect(bg.fills[0]?.type === 'SOLID' ? bg.fills[0].color : undefined).toEqual(overrideFill)
    expect(live?.instanceOverrides.descendants.get(bg.id)?.has('fills')).toBe(true)
  }

  expect(editor.switchInstanceVariant(instance.id, 'State', 'B')).toMatchObject({
    kind: 'changed'
  })
  expectOverride(variantB.id)

  editor.undo.undo()
  expectOverride(variantA.id)

  editor.undo.redo()
  expectOverride(variantB.id)
})
