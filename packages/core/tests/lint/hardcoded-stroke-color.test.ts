import { expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'
import { parseColor } from '@pairdraw/scene-graph/color'

import { createLinter } from '#core/lint'

test('no-hardcoded-colors flags hardcoded stroke colors that match a color variable', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const collection = graph.createCollection('Colors')
  const brand = graph.createVariable('brand', 'COLOR', collection.id, parseColor('#3B82F6'))

  // Control: a fill with the same color IS flagged.
  const withFill = graph.createNode('RECTANGLE', page.id, {
    name: 'Fill Card',
    width: 100,
    height: 60,
    fills: [{ type: 'SOLID', color: parseColor('#3B82F6'), opacity: 1, visible: true }]
  })
  // Bug: a stroke with the same color is silently ignored because LintNode.strokes lacks `type`.
  const withStroke = graph.createNode('RECTANGLE', page.id, {
    name: 'Stroke Card',
    width: 100,
    height: 60,
    strokes: [
      {
        type: 'SOLID',
        color: parseColor('#3B82F6'),
        weight: 1,
        opacity: 1,
        visible: true,
        align: 'INSIDE'
      }
    ]
  })

  const result = createLinter({
    rules: ['no-hardcoded-colors'],
    config: { rules: { 'no-hardcoded-colors': 'warning' } }
  }).lintGraph(graph, [page.id])

  expect(result.messages.some((m) => m.nodeId === withFill.id)).toBe(true)
  expect(result.messages).toContainEqual(
    expect.objectContaining({
      ruleId: 'no-hardcoded-colors',
      nodeId: withStroke.id,
      fix: expect.objectContaining({
        kind: 'bind-variable',
        path: 'strokes/0/color',
        variableId: brand.id
      })
    })
  )
})

test('no-hardcoded-colors does not offer a fix for a gradient stroke', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const collection = graph.createCollection('Colors')
  graph.createVariable('brand', 'COLOR', collection.id, parseColor('#3B82F6'))
  // A gradient keeps the color of the solid paint it replaced; binding it changes nothing shown.
  graph.createNode('RECTANGLE', page.id, {
    name: 'Gradient Outline',
    strokes: [
      {
        type: 'GRADIENT_LINEAR',
        color: parseColor('#3B82F6'),
        weight: 1,
        opacity: 1,
        visible: true,
        align: 'INSIDE'
      }
    ]
  })

  const result = createLinter({
    rules: ['no-hardcoded-colors'],
    config: { rules: { 'no-hardcoded-colors': 'warning' } }
  }).lintGraph(graph, [page.id])

  expect(result.messages).toEqual([])
})
