import { describe, expect, test } from 'bun:test'

import { SceneGraph, type Fill, type SceneNode } from '@pairdraw/scene-graph'
import Matrix from '@pairdraw/scene-graph/matrix'

import { makeImageFillLocalMatrix } from '@pairdraw/scene-graph/images'

const identity = { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
const IMG = { w: 400, h: 300 }
const HASH = '00'.repeat(32)

function node(width: number, height: number): SceneNode {
  const graph = new SceneGraph()
  const frame = graph.createNode('FRAME', graph.getPages()[0].id, { width, height })
  return frame
}

function imageFill(overrides: Partial<Fill> = {}): Fill {
  return {
    type: 'IMAGE',
    imageHash: HASH,
    imageScaleMode: 'FILL',
    opacity: 1,
    visible: true,
    blendMode: 'NORMAL',
    ...overrides
  } as Fill
}

function corners(fill: Fill, box: SceneNode) {
  const m = makeImageFillLocalMatrix(fill, box, IMG.w, IMG.h)
  return Matrix.mapPoints(m, [0, 0, IMG.w, 0, 0, IMG.h, IMG.w, IMG.h])
}

function bbox(points: number[]) {
  const xs = points.filter((_, i) => i % 2 === 0)
  const ys = points.filter((_, i) => i % 2 === 1)
  return { x: Math.min(...xs), y: Math.min(...ys), w: Math.max(...xs) - Math.min(...xs), h: Math.max(...ys) - Math.min(...ys) }
}

const layer = (w: number, h: number) => node(w, h)

function expectCover(fill: Fill, w: number, h: number) {
  const b = bbox(corners(fill, layer(w, h)))
  expect(b.x).toBeLessThanOrEqual(1e-6)
  expect(b.y).toBeLessThanOrEqual(1e-6)
  expect(b.x + b.w).toBeGreaterThanOrEqual(w - 1e-6)
  expect(b.y + b.h).toBeGreaterThanOrEqual(h - 1e-6)
  expect(b.x + b.w / 2).toBeCloseTo(w / 2, 6)
  expect(b.y + b.h / 2).toBeCloseTo(h / 2, 6)
}

describe('image geometry parity at the fill matrix', () => {
  test.each([0, 90, 180, 270])('FILL covers and centres the layer at rotation %i', (rotation) => {
    expectCover(imageFill({ imageScaleMode: 'FILL', imageRotation: rotation }), 200, 100)
    expectCover(imageFill({ imageScaleMode: 'FILL', imageRotation: rotation }), 100, 200)
  })

  test.each([0, 90])('FIT keeps the whole image inside the layer at rotation %i', (rotation) => {
    for (const [w, h] of [[200, 100], [100, 200], [150, 150]] as const) {
      const b = bbox(corners(imageFill({ imageScaleMode: 'FIT', imageRotation: rotation }), layer(w, h)))
      expect(b.x).toBeGreaterThanOrEqual(-1e-6)
      expect(b.y).toBeGreaterThanOrEqual(-1e-6)
      expect(b.x + b.w).toBeLessThanOrEqual(w + 1e-6)
      expect(b.y + b.h).toBeLessThanOrEqual(h + 1e-6)
      expect(b.x + b.w / 2).toBeCloseTo(w / 2, 6)
      expect(b.y + b.h / 2).toBeCloseTo(h / 2, 6)
    }
  })

  test.each([0.5, 1, 2])('TILE repeats at the natural size times scaling %d', (scale) => {
    const fill = imageFill({ imageScaleMode: 'TILE', scale })
    const points = Matrix.mapPoints(makeImageFillLocalMatrix(fill, layer(1000, 1000), IMG.w, IMG.h), [
      0, 0, IMG.w, 0, 0, IMG.h, IMG.w, IMG.h
    ])
    const b = bbox(points)
    expect(b.x).toBeCloseTo(0, 6)
    expect(b.y).toBeCloseTo(0, 6)
    expect(b.w).toBeCloseTo(IMG.w * scale, 6)
    expect(b.h).toBeCloseTo(IMG.h * scale, 6)
  })

  test('TILE turns the repeat box for a quarter turn', () => {
    const fill = imageFill({ imageScaleMode: 'TILE', imageRotation: 90, scale: 0.5 })
    const b = bbox(corners(fill, layer(1000, 1000)))
    expect(b.w).toBeCloseTo(IMG.h * 0.5, 6)
    expect(b.h).toBeCloseTo(IMG.w * 0.5, 6)
    expect(b.x).toBeCloseTo(0, 6)
    expect(b.y).toBeCloseTo(0, 6)
  })

  test('CROP with an identity transform stretches to the layer', () => {
    const fill = imageFill({ imageScaleMode: 'CROP', imageTransform: identity })
    expect(corners(fill, layer(200, 150))).toEqual([0, 0, 200, 0, 0, 150, 200, 150])
  })

  test('CROP with a translation moves the crop window by normalized units', () => {
    const fill = imageFill({
      imageScaleMode: 'CROP',
      imageTransform: { ...identity, m02: 0.25, m12: -0.1 }
    })
    const mapped = corners(fill, layer(200, 150))
    expect(mapped[0]).toBeCloseTo(-50, 6)
    expect(mapped[1]).toBeCloseTo(15, 6)
    expect(mapped[2]).toBeCloseTo(150, 6)
    expect(mapped[4]).toBeCloseTo(-50, 6)
    expect(mapped[5]).toBeCloseTo(165, 6)
  })

  test('CROP ignores rotation, FILL and FIT ignore the crop transform', () => {
    const rotated = imageFill({ imageScaleMode: 'CROP', imageRotation: 90 })
    expect(corners(rotated, layer(200, 150))).toEqual(corners(imageFill({ imageScaleMode: 'CROP' }), layer(200, 150)))
    const filled = imageFill({ imageScaleMode: 'FILL', imageTransform: { ...identity, m02: 0.25 } })
    expect(corners(filled, layer(200, 150))).toEqual(corners(imageFill({ imageScaleMode: 'FILL' }), layer(200, 150)))
  })

  test('a flipped layer keeps the same image placement', () => {
    const box = layer(200, 100)
    const normal = corners(imageFill({ imageScaleMode: 'FILL' }), box)
    box.flipX = true
    expect(corners(imageFill({ imageScaleMode: 'FILL' }), box)).toEqual(normal)
  })

  test('an instance child resized from its component places the image in the new box', () => {
    const before = bbox(corners(imageFill({ imageScaleMode: 'FILL' }), layer(100, 100)))
    const after = bbox(corners(imageFill({ imageScaleMode: 'FILL' }), layer(300, 100)))
    expect(before.w).toBeCloseTo(133.333333, 3)
    expect(after.w).toBeCloseTo(300, 6)
    expect(after.h).toBeCloseTo(225, 6)
  })
})
