import { describe, expect, test } from 'bun:test'

import { toUint8Array } from 'js-base64'

import { renderNodesToSVG } from '@pairdraw/core/io/formats/svg'
import { SceneGraph } from '@pairdraw/scene-graph'
import { computeImageHash } from '@pairdraw/scene-graph/images'

const PNG = toUint8Array(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=='
)
const HASH = computeImageHash(PNG)

/** The SVG a rectangle filled with the image is exported as. */
function exported(rotation: number): string {
  const graph = new SceneGraph()
  graph.images.set(HASH, PNG)
  const page = graph.getPages()[0]
  const node = graph.createNode('RECTANGLE', page.id, {
    width: 40,
    height: 40,
    fills: [
      {
        type: 'IMAGE',
        color: { r: 0, g: 0, b: 0, a: 1 },
        opacity: 1,
        visible: true,
        imageHash: HASH,
        imageScaleMode: 'FILL',
        imageRotation: rotation
      }
    ]
  })
  return renderNodesToSVG(graph, page.id, [node.id]) ?? ''
}

describe('SVG image paints', () => {
  // The canvas turns an image fill by `imageRotation` before it fits it, so the export carries
  // the same turn on the pattern that draws it.
  test('turns an image fill that carries a rotation', () => {
    expect(exported(90)).toContain('patternTransform="rotate(90 0.5 0.5)"')
  })

  test('leaves an image fill with no rotation untransformed', () => {
    expect(exported(0)).not.toContain('patternTransform')
  })
})

/** The SVG a 40×40 rectangle painted with a crop is exported as. */
function cropped(
  overrides: Record<string, unknown>,
  nodeOverrides: Record<string, unknown> = {}
): string {
  const graph = new SceneGraph()
  graph.images.set(HASH, PNG)
  const page = graph.getPages()[0]
  const node = graph.createNode('RECTANGLE', page.id, {
    width: 40,
    height: 40,
    ...nodeOverrides,
    fills: [
      {
        type: 'IMAGE',
        color: { r: 0, g: 0, b: 0, a: 1 },
        opacity: 1,
        visible: true,
        imageHash: HASH,
        imageScaleMode: 'CROP',
        ...overrides
      }
    ]
  })
  return renderNodesToSVG(graph, page.id, [node.id]) ?? ''
}

describe('SVG crop paints', () => {
  test('places the crop by its transform, turned by the canvas matrix', () => {
    const svg = cropped({
      imageTransform: { m00: 0.5, m01: 0, m02: 0.25, m10: 0, m11: 0.5, m12: 0.5 }
    })
    expect(svg).toContain('patternUnits="userSpaceOnUse"')
    expect(svg).toContain('width="40"')
    expect(svg).toContain('height="40"')
    expect(svg).toContain('transform="matrix(80 0 0 80 -20 -40)"')
  })

  test('does not turn a crop that has a rotation but no transform', () => {
    const svg = cropped({ imageRotation: 90 })
    expect(svg).toContain('transform="matrix(40 0 0 40 0 0)"')
    expect(svg).not.toContain('rotate(')
  })

  test('keeps the layer’s crop window when the layer is rotated and flipped', () => {
    const svg = cropped(
      { imageTransform: { m00: 0.5, m01: 0, m02: 0.25, m10: 0, m11: 0.5, m12: 0.5 } },
      { rotation: 30, flipX: true }
    )
    expect(svg).toContain('transform="matrix(80 0 0 80 -20 -40)"')
  })
})
