import { describe, expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import {
  CURSOR_ENTRANCE_MS,
  easedProgress,
  entranceProgress,
  newElementIds,
  unionRects
} from '@/app/ai/preview/focus'

describe('an element entering a streamed preview', () => {
  test('entrances keep an element’s identity across a restage', () => {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0].id
    const first = graph.createNode('RECTANGLE', pageId, { x: 20, y: 20 })
    const second = graph.createNode('RECTANGLE', pageId, { x: 40, y: 40 })
    const third = graph.createNode('RECTANGLE', pageId, { x: 60, y: 60 })
    const sources = new Map([
      [first.id, 1],
      [second.id, 2],
      [third.id, 3]
    ])

    expect(newElementIds(graph, sources, new Set([1, 2, 3]))).toEqual([])
    expect(newElementIds(graph, sources, new Set([1, 2]))).toEqual([third.id])
  })

  test('a new parent brings its children in one entrance, later children on their own', () => {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0].id
    const frame = graph.createNode('FRAME', pageId, { x: 0, y: 0, width: 200, height: 200 })
    const child = graph.createNode('TEXT', frame.id, { x: 8, y: 8 })
    const later = graph.createNode('RECTANGLE', frame.id, { x: 8, y: 80 })
    const sources = new Map([
      [frame.id, 10],
      [child.id, 11],
      [later.id, 12]
    ])

    expect(newElementIds(graph, sources, new Set())).toEqual([frame.id])
    expect(newElementIds(graph, sources, new Set([10]))).toEqual([child.id, later.id])
  })

  test('starts at rest, climbs over its duration, and holds still under reduced motion', () => {
    expect(entranceProgress(0)).toBe(0)
    expect(entranceProgress(CURSOR_ENTRANCE_MS / 2)).toBeGreaterThan(0.5)
    expect(entranceProgress(CURSOR_ENTRANCE_MS)).toBe(1)
    expect(entranceProgress(60, false)).toBe(1)
    expect(easedProgress(30, 60)).toBeCloseTo(0.875)
    expect(easedProgress(0, 60)).toBe(0)
  })

  test('unions what a call built into its top-level frame', () => {
    expect(unionRects([])).toBeNull()
    expect(
      unionRects([
        { x: 10, y: 20, width: 30, height: 40 },
        { x: 50, y: 5, width: 10, height: 10 }
      ])
    ).toEqual({ x: 10, y: 5, width: 50, height: 55 })
  })
})
