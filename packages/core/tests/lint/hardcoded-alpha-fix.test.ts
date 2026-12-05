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

function lintColors(graph: SceneGraph, pageId: string) {
  return createLinter({
    rules: ['no-hardcoded-colors'],
    config: { rules: { 'no-hardcoded-colors': 'warning' } }
  }).lintGraph(graph, [pageId])
}

test('a fill made translucent by its paint opacity is not matched to an opaque variable', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const collection = graph.createCollection('Colors')
  graph.createVariable('brand', 'COLOR', collection.id, parseColor('#FF0000'))
  // #FF0000 at a: 1 with a 25% paint opacity renders as rgba(255, 0, 0, 0.25), not as `brand`.
  const rect = graph.createNode('RECTANGLE', page.id, {
    name: 'Tint',
    fills: [{ type: 'SOLID', color: parseColor('#FF0000'), opacity: 0.25, visible: true }]
  })

  const result = lintColors(graph, page.id)
  applyLintFixes(graphFixTarget(graph), safeFixes(result.messages))

  expect(result.messages).toEqual([])
  expect(graph.getNode(rect.id)?.fills[0]?.opacity).toBe(0.25)
})

test('lint_fix keeps a translucent stroke translucent', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const collection = graph.createCollection('Colors')
  graph.createVariable('brand', 'COLOR', collection.id, parseColor('#FF0000'))
  const rect = graph.createNode('RECTANGLE', page.id, {
    name: 'Outline',
    strokes: [
      {
        type: 'SOLID',
        color: parseColor('#FF0000'),
        weight: 1,
        opacity: 0.5,
        visible: true,
        align: 'INSIDE'
      }
    ]
  })

  const result = lintColors(graph, page.id)
  applyLintFixes(graphFixTarget(graph), safeFixes(result.messages))

  expect(result.messages).toEqual([])
  expect(graph.getNode(rect.id)?.strokes[0]?.opacity).toBe(0.5)
})

test('a bind fix is skipped when the variable would change the paint opacity', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const collection = graph.createCollection('Colors')
  const brand = graph.createVariable('brand', 'COLOR', collection.id, parseColor('#FF0000'))
  const rect = graph.createNode('RECTANGLE', page.id, {
    name: 'Tint',
    fills: [{ type: 'SOLID', color: parseColor('#FF0000'), opacity: 0.25, visible: true }]
  })

  const applied = applyLintFixes(graphFixTarget(graph), [
    {
      nodeId: rect.id,
      fix: {
        kind: 'bind-variable',
        path: 'fills/0/color',
        variableId: brand.id,
        variableName: brand.name
      }
    }
  ])

  expect(applied).toBe(0)
  expect(graph.getNode(rect.id)?.fills[0]?.opacity).toBe(0.25)
})
