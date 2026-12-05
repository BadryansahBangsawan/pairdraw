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
