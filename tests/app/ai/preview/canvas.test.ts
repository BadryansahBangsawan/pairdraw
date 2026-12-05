import { describe, expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import { previewFocus } from '@/app/ai/preview/canvas'
import { MAX_OUTLINE } from '@/app/presence/schema'

import { expectDefined } from '#tests/helpers/assert'

function page(graph: SceneGraph) {
  return expectDefined(graph.getPages()[0], 'page').id
}

describe('streamed JSX focus', () => {
  test('points at the element that appeared last and outlines what the JSX builds', () => {
    const graph = new SceneGraph()
    const card = graph.createNode('FRAME', page(graph), { x: 100, y: 50, width: 300, height: 200 })
    graph.createNode('TEXT', card.id, { x: 16, y: 16, width: 100, height: 20 })
    const footer = graph.createNode('FRAME', card.id, { x: 16, y: 120, width: 268, height: 60 })
    const button = graph.createNode('RECTANGLE', footer.id, { x: 8, y: 8, width: 80, height: 32 })

    const focus = expectDefined(previewFocus({ graph, renderedIds: [card.id] }), 'focus')
    // The source's last element: the button, the last child of the card's last child. The
    // cursor sits at its trailing corner, where content grows.
    expect(focus.cursor).toEqual({ x: 204, y: 210 })
    expect(focus.outline).toEqual([
      { x: 100, y: 50, width: 300, height: 200 },
      { x: 124, y: 178, width: 80, height: 32 }
    ])
    expect(button.id).toBeString()
  })

  test('a lone element is both the cursor and the outline, and outlines stay bounded', () => {
    const graph = new SceneGraph()
    const roots = Array.from({ length: MAX_OUTLINE + 4 }, (_, index) =>
      graph.createNode('RECTANGLE', page(graph), { x: index * 10, y: 0, width: 8, height: 8 })
    )
    const focus = expectDefined(
      previewFocus({ graph, renderedIds: roots.map((root) => root.id) }),
      'focus'
    )
    expect(focus.cursor).toEqual({ x: (MAX_OUTLINE + 3) * 10 + 8, y: 8 })
    expect(focus.outline).toHaveLength(MAX_OUTLINE)
  })

  test('nothing rendered yet has no focus', () => {
    expect(previewFocus({ graph: new SceneGraph(), renderedIds: [] })).toBeNull()
  })

  test('tracks focus and cursor in rotated world coordinates when a card is rotated 90°', () => {
    const graph = new SceneGraph()
    const card = graph.createNode('FRAME', page(graph), {
      x: 100,
      y: 100,
      width: 200,
      height: 100,
      rotation: 90
    })
    graph.createNode('RECTANGLE', card.id, {
      x: 10,
      y: 20,
      width: 60,
      height: 30
    })

    const focus = expectDefined(previewFocus({ graph, renderedIds: [card.id] }), 'focus')
    expect(focus.focus.x).toBeCloseTo(200, 6)
    expect(focus.focus.y).toBeCloseTo(60, 6)
    expect(focus.focus.width).toBeCloseTo(30, 6)
    expect(focus.focus.height).toBeCloseTo(60, 6)
    expect(focus.cursor.x).toBeCloseTo(230, 6)
    expect(focus.cursor.y).toBeCloseTo(120, 6)
    expect(focus.outline[0]?.x).toBeCloseTo(150, 6)
    expect(focus.outline[0]?.y).toBeCloseTo(50, 6)
    expect(focus.outline[0]?.width).toBeCloseTo(100, 6)
    expect(focus.outline[0]?.height).toBeCloseTo(200, 6)
    expect(focus.outline[1]?.x).toBeCloseTo(200, 6)
    expect(focus.outline[1]?.y).toBeCloseTo(60, 6)
    expect(focus.outline[1]?.width).toBeCloseTo(30, 6)
    expect(focus.outline[1]?.height).toBeCloseTo(60, 6)
  })
})
