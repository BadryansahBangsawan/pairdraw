import { describe, expect, test } from 'bun:test'

import { transformLocalPoint } from '#scene-graph/ancestor-turn'

import { SceneGraph } from '@pairdraw/scene-graph'
import { getNodeLocalMatrix, getWorldMatrix } from '@pairdraw/scene-graph/coordinate'
import { computeDescendantVisualBounds, computeVisualBounds } from '@pairdraw/scene-graph/geometry'
import Matrix from '@pairdraw/scene-graph/matrix'

describe('transformLocalPoint', () => {
  test('rotates a rotated and flipped LINE around its origin pivot like getNodeLocalMatrix', () => {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0].id
    const points = [
      { x: 0, y: 0 },
      { x: 80, y: 0 },
      { x: 10, y: -2 },
      { x: 40, y: 5 }
    ]

    for (const rotation of [30, -45, 90]) {
      for (const flipX of [false, true]) {
        for (const flipY of [false, true]) {
          const line = graph.createNode('LINE', pageId, {
            x: 20,
            y: 30,
            width: 80,
            height: 0,
            rotation,
            flipX,
            flipY
          })
          const matrix = getNodeLocalMatrix(line, { x: 0, y: 0 })
          for (const point of points) {
            const actual = transformLocalPoint(line, point)
            const expected = Matrix.mapPoint(matrix, point)
            expect(actual.x).toBeCloseTo(expected.x, 12)
            expect(actual.y).toBeCloseTo(expected.y, 12)
          }
        }
      }
    }
  })

  test('keeps top-level rotated and flipped LINE visual bounds aligned with getWorldMatrix', () => {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0].id
    for (const flipX of [false, true]) {
      for (const flipY of [false, true]) {
        const line = graph.createNode('LINE', pageId, {
          x: 20,
          y: 30,
          width: 80,
          height: 0,
          rotation: 30,
          flipX,
          flipY
        })
        const pts = Matrix.mapPoints(getWorldMatrix(line, graph), [0, 0, 80, 0])
        const minX = Math.min(pts[0], pts[2])
        const minY = Math.min(pts[1], pts[3])
        const maxX = Math.max(pts[0], pts[2])
        const maxY = Math.max(pts[1], pts[3])

        const descendant = computeDescendantVisualBounds(
          [line.id],
          (id) => graph.getNode(id),
          (id) => graph.getAbsolutePosition(id)
        )
        const visual = computeVisualBounds([line], (id) => graph.getAbsolutePosition(id))

        expect(descendant?.minX).toBeCloseTo(minX, 10)
        expect(descendant?.minY).toBeCloseTo(minY, 10)
        expect(descendant?.maxX).toBeCloseTo(maxX, 10)
        expect(descendant?.maxY).toBeCloseTo(maxY, 10)

        expect(visual.x).toBeCloseTo(minX, 10)
        expect(visual.y).toBeCloseTo(minY, 10)
        expect(visual.width).toBeCloseTo(maxX - minX, 10)
        expect(visual.height).toBeCloseTo(maxY - minY, 10)
      }
    }
  })
})
