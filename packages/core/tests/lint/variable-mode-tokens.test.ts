import { expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'
import { parseColor } from '@pairdraw/scene-graph/color'

import { applyLintFixes, createLinter, graphFixTarget, safeFixes } from '#core/lint'

test('no-hardcoded-colors resolves variables in the node’s explicit variable mode', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const collection = graph.createCollection('Theme')
  const lightModeId = collection.defaultModeId
  const darkModeId = 'dark'
  graph.addMode(collection.id, darkModeId, 'Dark')
  const surface = graph.createVariable('surface', 'COLOR', collection.id, parseColor('#FFFFFF'))
  graph.addVariable({
    ...surface,
    valuesByMode: {
      [lightModeId]: parseColor('#FFFFFF'),
      [darkModeId]: parseColor('#111111')
    }
  })

  const darkFrame = graph.createNode('FRAME', page.id, {
    name: 'Dark Screen',
    width: 300,
    height: 200,
    variableModes: { [collection.id]: darkModeId }
  })
  // Matches Dark mode's `surface` (#111111): should be flagged and fixable.
  const darkBg = graph.createNode('RECTANGLE', darkFrame.id, {
    name: 'Dark Surface',
    width: 100,
    height: 100,
    fills: [{ type: 'SOLID', color: parseColor('#111111'), opacity: 1, visible: true }]
  })
  // Matches Light mode's `surface` (#FFFFFF), NOT Dark mode's: must not emit an un-applicable fix.
  const whiteCard = graph.createNode('RECTANGLE', darkFrame.id, {
    name: 'White Badge',
    width: 100,
    height: 100,
    fills: [{ type: 'SOLID', color: parseColor('#FFFFFF'), opacity: 1, visible: true }]
  })

  const result = createLinter({
    rules: ['no-hardcoded-colors'],
    config: { rules: { 'no-hardcoded-colors': 'warning' } }
  }).lintGraph(graph, [page.id])

  const fixes = safeFixes(result.messages)
  expect(result.messages.map((m) => m.nodeId)).toEqual([darkBg.id])
  expect(applyLintFixes(graphFixTarget(graph), fixes)).toBe(1)
  expect(graph.getNode(whiteCard.id)?.boundVariables['fills/0/color']).toBeUndefined()
})

test('an empty mode on a layer inherits its parent mode when matching tokens', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const collection = graph.createCollection('Theme')
  const lightModeId = collection.defaultModeId
  graph.addMode(collection.id, 'dark', 'Dark')
  const surface = graph.createVariable('surface', 'COLOR', collection.id, parseColor('#FFFFFF'))
  graph.addVariable({
    ...surface,
    valuesByMode: { [lightModeId]: parseColor('#FFFFFF'), dark: parseColor('#111111') }
  })
  const solid = (hex: string) => [
    { type: 'SOLID' as const, color: parseColor(hex), opacity: 1, visible: true }
  ]
  // An empty mode id sets no mode: this frame uses the default (Light) mode.
  const light = graph.createNode('FRAME', page.id, {
    name: 'Light Screen',
    variableModes: { [collection.id]: '' }
  })
  const lightCard = graph.createNode('RECTANGLE', light.id, { fills: solid('#FFFFFF') })
  // Inside a Dark frame, an empty mode id keeps Dark: #111111 is `surface` here.
  const dark = graph.createNode('FRAME', page.id, {
    name: 'Dark Screen',
    variableModes: { [collection.id]: 'dark' }
  })
  const section = graph.createNode('FRAME', dark.id, {
    name: 'Section',
    variableModes: { [collection.id]: '' }
  })
  const darkCard = graph.createNode('RECTANGLE', section.id, { fills: solid('#111111') })

  const result = createLinter({
    rules: ['no-hardcoded-colors'],
    config: { rules: { 'no-hardcoded-colors': 'warning' } }
  }).lintGraph(graph, [page.id])

  expect(result.messages.map((m) => m.nodeId)).toEqual([lightCard.id, darkCard.id])
})
