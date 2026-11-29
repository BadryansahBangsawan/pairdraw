import { expect, test } from 'bun:test'

import {
  annotationMarker,
  drawAnnotationOverlays,
  measurementLine
} from '#core/canvas/overlays/annotations'
import type { SkiaRenderer } from '#core/canvas/renderer'

import { SceneGraph } from '@pairdraw/scene-graph'

const renderer = { zoom: 2, panX: 10, panY: 20 } as SkiaRenderer

test('an annotation dot sits at the layer corner and does not scale with zoom', () => {
  expect(annotationMarker({ x: 5, y: 6, width: 40, height: 30 }, renderer)).toEqual({
    x: 20,
    y: 32,
    width: 8,
    height: 8
  })
})

test('a measurement runs between the named sides and reports the distance', () => {
  const line = measurementLine(
    { x: 0, y: 0, width: 40, height: 20 },
    { x: 100, y: 0, width: 40, height: 20 },
    'RIGHT',
    true,
    renderer
  )
  expect(line.start).toEqual({ x: 10 + 80, y: 20 + 20 })
  expect(line.end).toEqual({ x: 10 + 280, y: 20 + 20 })
  expect(line.distance).toBe(100)

  const facing = measurementLine(
    { x: 0, y: 0, width: 40, height: 20 },
    { x: 100, y: 0, width: 40, height: 20 },
    'RIGHT',
    false,
    renderer
  )
  expect(facing.end.x).toBe(10 + 200)
})

test('the overlay draws nothing unless View › Annotations is on', () => {
  const graph = new SceneGraph()
  expect(() => drawAnnotationOverlays({} as SkiaRenderer, {} as never, graph, {})).not.toThrow()
})
