import { describe, expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'
import { parseColor } from '@pairdraw/scene-graph/color'

import { createLinter } from '#core/lint'

function lintContrast(graph: SceneGraph, pageId: string) {
  return createLinter({
    rules: ['color-contrast'],
    config: { rules: { 'color-contrast': 'error' } }
  }).lintGraph(graph, [pageId])
}

describe('color-contrast with layer opacity', () => {
  test('flags text whose own low opacity reduces effective contrast below WCAG AA', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const frame = graph.createNode('FRAME', page.id, {
      name: 'Card',
      width: 200,
      height: 100,
      fills: [{ type: 'SOLID', color: parseColor('#FFFFFF'), opacity: 1, visible: true }]
    })
    const text = graph.createNode('TEXT', frame.id, {
      name: 'Faded',
      text: 'Barely visible',
      fontSize: 16,
      width: 120,
      height: 24,
      opacity: 0.1,
      fills: [{ type: 'SOLID', color: parseColor('#000000'), opacity: 1, visible: true }]
    })

    const result = lintContrast(graph, page.id)
    expect(result.messages).toHaveLength(1)
    expect(result.messages[0]?.nodeId).toBe(text.id)
  })

  test('accounts for parent frame opacity when compositing the backdrop', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    // Dark outer backdrop (#000000), white inner card at 0.1 opacity -> effective backdrop ~#1A1A1A.
    const outer = graph.createNode('FRAME', page.id, {
      name: 'Dark Backdrop',
      width: 200,
      height: 100,
      fills: [{ type: 'SOLID', color: parseColor('#000000'), opacity: 1, visible: true }]
    })
    const inner = graph.createNode('FRAME', outer.id, {
      name: 'Translucent Overlay',
      width: 200,
      height: 100,
      opacity: 0.1,
      fills: [{ type: 'SOLID', color: parseColor('#FFFFFF'), opacity: 1, visible: true }]
    })
    // Black text on ~#1A1A1A effective backdrop has ~1.1:1 contrast, well below 4.5:1.
    const text = graph.createNode('TEXT', inner.id, {
      name: 'Unreadable',
      text: 'Dark on dark',
      fontSize: 16,
      width: 120,
      height: 24,
      fills: [{ type: 'SOLID', color: parseColor('#000000'), opacity: 1, visible: true }]
    })

    const result = lintContrast(graph, page.id)
    expect(result.messages).toHaveLength(1)
    expect(result.messages[0]?.nodeId).toBe(text.id)
  })
})
