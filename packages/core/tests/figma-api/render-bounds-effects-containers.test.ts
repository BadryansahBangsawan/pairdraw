import { describe, expect, test } from 'bun:test'

import { solidFill } from '#core-tests/helpers/figma-api'

import { FigmaAPI } from '@pairdraw/core/figma-api'
import { SceneGraph } from '@pairdraw/scene-graph'

describe('absoluteRenderBounds effects, containers, and rotated clipping', () => {
  test('includes DROP_SHADOW and LAYER_BLUR applied directly to a GROUP', () => {
    const api = new FigmaAPI(new SceneGraph())
    const rect = api.createRectangle()
    rect.x = 0
    rect.y = 0
    rect.resize(100, 100)
    rect.fills = [solidFill({ r: 1, g: 0, b: 0, a: 1 })]

    const group = api.group([rect], api.currentPage)
    group.effects = [
      {
        type: 'DROP_SHADOW',
        color: { r: 0, g: 0, b: 0, a: 0.5 },
        offset: { x: 10, y: 20 },
        radius: 10,
        spread: 0,
        visible: true,
        blendMode: 'NORMAL'
      }
    ]

    const shadowBounds = group.absoluteRenderBounds
    expect(shadowBounds).not.toBeNull()
    expect((shadowBounds?.x ?? 0) + (shadowBounds?.width ?? 0)).toBeGreaterThanOrEqual(110)
    expect((shadowBounds?.y ?? 0) + (shadowBounds?.height ?? 0)).toBeGreaterThanOrEqual(120)

    group.effects = [
      {
        type: 'LAYER_BLUR',
        blurType: 'NORMAL',
        radius: 12,
        visible: true
      }
    ]
    const blurBounds = group.absoluteRenderBounds
    expect(blurBounds).not.toBeNull()
    expect(blurBounds?.x ?? 0).toBeLessThan(0)
    expect(blurBounds?.width ?? 0).toBeGreaterThan(100)
  })

  test('includes overflowing visible children of a non-clipping FRAME', () => {
    const api = new FigmaAPI(new SceneGraph())
    const frame = api.createFrame()
    frame.x = 0
    frame.y = 0
    frame.resize(100, 100)
    frame.clipsContent = false

    const child = api.createRectangle()
    child.x = 150
    child.y = 0
    child.resize(50, 50)
    child.fills = [solidFill({ r: 0, g: 0, b: 1, a: 1 })]
    frame.appendChild(child)

    expect(frame.absoluteRenderBounds).toEqual({ x: 0, y: 0, width: 200, height: 100 })
  })

  test('negative DROP_SHADOW spread that collapses the shadow does not inflate render bounds', () => {
    const api = new FigmaAPI(new SceneGraph())
    const rect = api.createRectangle()
    rect.x = 0
    rect.y = 0
    rect.resize(100, 100)
    rect.fills = [solidFill({ r: 0, g: 1, b: 0, a: 1 })]
    rect.effects = [
      {
        type: 'DROP_SHADOW',
        color: { r: 0, g: 0, b: 0, a: 1 },
        offset: { x: 0, y: 100 },
        radius: 0,
        spread: -80,
        visible: true,
        blendMode: 'NORMAL'
      }
    ]

    // -80 spread shrinks a 100x100 shape by 160px on each axis, leaving no shadow pixels.
    expect(rect.absoluteRenderBounds).toEqual({ x: 0, y: 0, width: 100, height: 100 })
  })

  test('returns null for a child outside a 45-degree rotated clipping frame even inside its AABB', () => {
    const graph = new SceneGraph()
    const api = new FigmaAPI(graph)
    const frame = api.createFrame()
    frame.x = 0
    frame.y = 0
    frame.resize(100, 100)
    frame.clipsContent = true
    graph.updateNode(frame.id, { rotation: 45 })

    const child = api.createRectangle()
    child.x = -10
    child.y = 10
    child.resize(5, 5)
    child.fills = [solidFill({ r: 1, g: 0, b: 0, a: 1 })]
    frame.appendChild(child)

    // In frame-local coordinates the child sits at x: -10..-5, completely outside [0..100, 0..100],
    // yet its rotated world box falls inside the rotated frame's axis-aligned bounding box.
    expect(child.absoluteRenderBounds).toBeNull()
  })
})
