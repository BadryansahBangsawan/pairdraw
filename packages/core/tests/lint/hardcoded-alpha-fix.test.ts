import { expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'
import { parseColor } from '@pairdraw/scene-graph/color'

import { applyLintFixes, createLinter, graphFixTarget, safeFixes } from '#core/lint'

test('no-hardcoded-colors and lint_fix do not bind a translucent fill to an opaque variable and change its alpha', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const collection = graph.createCollection('Colors')
  graph.createVariable('brand', 'COLOR', collection.id, parseColor('#FF0000'))

  const rect = graph.createNode('RECTANGLE', page.id, {
    name: 'Tint',
    width: 100,
    height: 60,
    fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 0.25 }, opacity: 1, visible: true }]
  })

  const result = createLinter({
    rules: ['no-hardcoded-colors'],
    config: { rules: { 'no-hardcoded-colors': 'warning' } }
  }).lintGraph(graph, [page.id])

  applyLintFixes(graphFixTarget(graph), safeFixes(result.messages))

  const fill = graph.getNode(rect.id)?.fills[0]
  expect(fill?.color.a).toBeCloseTo(0.25, 4)
})
