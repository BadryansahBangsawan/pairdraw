import { expect, test } from 'bun:test'

import { SceneGraph } from '#scene-graph/graph'
import { parseColor } from '#scene-graph/color'
import { ownInstanceOverrides, setInstanceOverride } from '#scene-graph/instances/overrides'

test('swapping an instance variant preserves non-overridden variable bindings and modes from the new variant', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]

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

  const set = graph.createNode('COMPONENT_SET', page.id, { name: 'Button' })
  const variantA = graph.createNode('COMPONENT', set.id, { name: 'State=Default' })
  const bgA = graph.createNode('RECTANGLE', variantA.id, {
    name: 'Bg',
    width: 100,
    height: 40,
    fills: [{ type: 'SOLID', color: parseColor('#EEEEEE'), opacity: 1, visible: true }],
    variableModes: { [density.id]: compactModeId }
  })
  graph.bindVariable(bgA.id, 'cornerRadius', radiusMd.id)

  const variantB = graph.createNode('COMPONENT', set.id, { name: 'State=Hover' })
  const bgB = graph.createNode('RECTANGLE', variantB.id, {
    name: 'Bg',
    width: 100,
    height: 40,
    fills: [{ type: 'SOLID', color: parseColor('#DDDDDD'), opacity: 1, visible: true }],
    variableModes: { [density.id]: compactModeId }
  })
  graph.bindVariable(bgB.id, 'cornerRadius', radiusMd.id)

  const instance = graph.createInstance(variantA.id, page.id)
  if (!instance) throw new Error('Expected instance')
  const bgCopy = graph.getChildren(instance.id).find((c) => c.name === 'Bg')
  if (!bgCopy) throw new Error('Expected Bg copy')

  // Override ONLY fill color binding and Theme mode on Bg; leave cornerRadius binding and Density mode un-overridden.
  graph.bindVariable(bgCopy.id, 'fills/0/color', brand.id)
  graph.updateNode(bgCopy.id, {
    variableModes: { ...bgCopy.variableModes, [theme.id]: darkModeId }
  })
  const overrides = ownInstanceOverrides(instance)
  setInstanceOverride(overrides, instance.id, bgCopy.id, 'boundVariables/fills/0/color')
  setInstanceOverride(overrides, instance.id, bgCopy.id, `variableModes/${theme.id}`)

  graph.swapInstanceComponent(instance.id, variantB.id)

  const swappedBg = graph.getChildren(instance.id).find((c) => c.name === 'Bg')
  expect(swappedBg?.boundVariables['fills/0/color']).toBe(brand.id)
  expect(swappedBg?.boundVariables.cornerRadius).toBe(radiusMd.id)
  expect(swappedBg?.variableModes[theme.id]).toBe(darkModeId)
  expect(swappedBg?.variableModes[density.id]).toBe(compactModeId)
})
