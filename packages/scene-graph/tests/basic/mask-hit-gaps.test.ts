import { describe, expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'
import { hitTestDeepInRect } from '@pairdraw/scene-graph/hit-test'

import { pageId, rect } from './helpers'

describe('mask hit testing gaps', () => {
  test('hitTestSelectable does not select an empty frame outside its sibling mask on the page', () => {
    const graph = new SceneGraph()
    const page = pageId(graph)
    graph.createNode('RECTANGLE', page, {
      name: 'Mask',
      x: 0,
      y: 0,
      width: 50,
      height: 50,
      isMask: true
    })
    graph.createNode('FRAME', page, {
      name: 'MaskedFrame',
      x: 0,
      y: 0,
      width: 200,
      height: 200,
      fills: []
    })

    expect(graph.hitTest(150, 150, page)).toBeNull()
    expect(graph.hitTestSelectable(150, 150, page, new Set())).toBeNull()
  })

  test('hitTestSelectable does not select a masked child frame inside a board outside the mask', () => {
    const graph = new SceneGraph()
    const page = pageId(graph)
    const board = graph.createNode('FRAME', page, {
      name: 'Board',
      x: 0,
      y: 0,
      width: 300,
      height: 300,
      fills: [{ type: 'SOLID', color: { r: 1, g: 1, b: 1, a: 1 }, opacity: 1, visible: true }]
    })
    graph.createNode('RECTANGLE', board.id, {
      name: 'Mask',
      x: 0,
      y: 0,
      width: 50,
      height: 50,
      isMask: true
    })
    const maskedFrame = graph.createNode('FRAME', board.id, {
      name: 'MaskedFrame',
      x: 0,
      y: 0,
      width: 200,
      height: 200,
      fills: []
    })
    graph.createNode('RECTANGLE', maskedFrame.id, {
      name: 'Inner',
      x: 10,
      y: 10,
      width: 20,
      height: 20
    })

    // Point (150, 150) lies inside Board and MaskedFrame's box, but outside Mask (0..50).
    const hit = graph.hitTestSelectable(150, 150, page, new Set())
    expect(hit?.id).not.toBe(maskedFrame.id)
  })

  test('hitTestDeepInRect does not select masked layers when the marquee is outside the mask', () => {
    const graph = new SceneGraph()
    const page = pageId(graph)
    graph.createNode('RECTANGLE', page, {
      name: 'Mask',
      x: 0,
      y: 0,
      width: 50,
      height: 50,
      isMask: true
    })
    rect(graph, 'Content', 0, 0, 200, 200)

    const hits = hitTestDeepInRect(graph, { x: 100, y: 100, width: 50, height: 50 }, page)
    expect(hits).toEqual([])
  })

  test('a rectangle mask with independent corner radii cuts clicks outside the rounded corner', () => {
    const graph = new SceneGraph()
    const page = pageId(graph)
    graph.createNode('RECTANGLE', page, {
      name: 'Mask',
      x: 0,
      y: 0,
      width: 200,
      height: 200,
      isMask: true,
      cornerRadius: 0,
      independentCorners: true,
      topLeftRadius: 80,
      topRightRadius: 0,
      bottomRightRadius: 0,
      bottomLeftRadius: 0
    })
    const content = rect(graph, 'Content', 0, 0, 200, 200)

    expect(graph.hitTest(100, 100, page)?.id).toBe(content)
    // (2, 2) is outside the 80px top-left corner arc.
    expect(graph.hitTest(2, 2, page)?.id).not.toBe(content)
  })

  test('a ROUNDED_RECTANGLE mask cuts clicks outside its rounded corners', () => {
    const graph = new SceneGraph()
    const page = pageId(graph)
    graph.createNode('ROUNDED_RECTANGLE', page, {
      name: 'Mask',
      x: 0,
      y: 0,
      width: 200,
      height: 200,
      cornerRadius: 80,
      isMask: true
    })
    const content = rect(graph, 'Content', 0, 0, 200, 200)

    expect(graph.hitTest(100, 100, page)?.id).toBe(content)
    expect(graph.hitTest(2, 2, page)?.id).not.toBe(content)
  })

  test('a polygon mask cuts clicks outside the polygon outline', () => {
    const graph = new SceneGraph()
    const page = pageId(graph)
    graph.createNode('POLYGON', page, {
      name: 'TriangleMask',
      x: 0,
      y: 0,
      width: 200,
      height: 200,
      pointCount: 3,
      isMask: true
    })
    const content = rect(graph, 'Content', 0, 0, 200, 200)

    expect(graph.hitTest(100, 100, page)?.id).toBe(content)
    // Top-left corner (5, 5) is inside the 200x200 bounding box but far outside the triangle.
    expect(graph.hitTest(5, 5, page)?.id).not.toBe(content)
  })
})
