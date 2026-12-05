import { describe, expect, test } from 'bun:test'

import { computeAllLayouts } from '#core/layout'
import { SceneGraph } from '@pairdraw/scene-graph'

describe('wrapped auto-layout counter-axis alignment', () => {
  test('aligns wrapped rows as a block when counterAxisAlign is CENTER or MAX', () => {
    for (const [counterAxisAlign, expectedYs] of [
      ['CENTER', [60, 100]],
      ['MAX', [120, 160]]
    ] as const) {
      const graph = new SceneGraph()
      const pageId = graph.getPages()[0].id
      const frame = graph.createNode('FRAME', pageId, {
        layoutMode: 'HORIZONTAL',
        layoutWrap: 'WRAP',
        primaryAxisSizing: 'FIXED',
        counterAxisSizing: 'FIXED',
        counterAxisAlign,
        counterAxisAlignContent: 'AUTO',
        itemSpacing: 0,
        counterAxisSpacing: 0,
        width: 100,
        height: 200
      })
      const row1 = graph.createNode('RECTANGLE', frame.id, { width: 80, height: 40 })
      const row2 = graph.createNode('RECTANGLE', frame.id, { width: 80, height: 40 })

      computeAllLayouts(graph, pageId)

      expect([row1.y, row2.y]).toEqual([...expectedYs])
    }
  })

  test('counterAxisAlignContent SPACE_BETWEEN replaces fixed counterAxisSpacing instead of overflowing', () => {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0].id
    const frame = graph.createNode('FRAME', pageId, {
      layoutMode: 'HORIZONTAL',
      layoutWrap: 'WRAP',
      primaryAxisSizing: 'FIXED',
      counterAxisSizing: 'FIXED',
      counterAxisAlignContent: 'SPACE_BETWEEN',
      itemSpacing: 0,
      counterAxisSpacing: 40,
      width: 100,
      height: 100
    })
    const row1 = graph.createNode('RECTANGLE', frame.id, { width: 80, height: 40 })
    const row2 = graph.createNode('RECTANGLE', frame.id, { width: 80, height: 40 })

    computeAllLayouts(graph, pageId)

    // Two 40px rows in a 100px frame have 20px of free space between them (y = 0 and y = 60).
    expect([row1.y, row2.y]).toEqual([0, 60])
  })
})
