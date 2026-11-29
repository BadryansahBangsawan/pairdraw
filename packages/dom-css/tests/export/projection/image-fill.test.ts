import { describe, expect, test } from 'bun:test'

import { toUint8Array } from 'js-base64'

import {
  sceneNodeToDesignDocument,
  sceneNodesToTailwindJSX,
  serializeHTML,
  type DesignElement,
  type DesignNode
} from '@pairdraw/dom-css/export'
import { SceneGraph, type Fill } from '@pairdraw/scene-graph'
import { computeImageHash } from '@pairdraw/scene-graph/images'

const PNG = toUint8Array(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII='
)
const HASH = computeImageHash(PNG)
const TRANSPARENT = { r: 0, g: 0, b: 0, a: 0 }

function element(node: DesignNode | undefined): DesignElement {
  if (node?.type !== 'element') throw new Error('Expected an element')
  return node
}

function projected(fill: Partial<Fill>, width = 100, height = 100) {
  const graph = new SceneGraph()
  graph.images.set(HASH, PNG)
  const layer = graph.createNode('RECTANGLE', graph.getPages()[0].id, {
    width,
    height,
    fills: [
      {
        type: 'IMAGE',
        imageHash: HASH,
        color: TRANSPARENT,
        opacity: 1,
        visible: true,
        blendMode: 'NORMAL',
        ...fill
      } as Fill
    ]
  })
  return element(sceneNodeToDesignDocument(graph, layer.id).children[0])
}

describe('image fill placement in DOM export', () => {
  test('a tile repeats the image at its natural size times the scaling factor', () => {
    const tile = projected({ imageScaleMode: 'TILE', scale: 4 })
    expect(tile.tagName).toBe('div')
    expect(tile.attrs.src).toBeUndefined()
    expect(tile.inlineStyle).toMatchObject({
      'background-size': '4px 4px',
      'background-position': '0px 0px',
      'background-repeat': 'repeat'
    })
    expect(String(tile.inlineStyle?.['background-image'])).toContain('data:image/png;base64,')
  })

  test('a crop stretches to the layer under an identity transform', () => {
    const crop = projected({
      imageScaleMode: 'CROP',
      imageTransform: { m00: 1, m01: 0, m02: 0, m10: 0, m11: 1, m12: 0 }
    })
    expect(crop.tagName).toBe('div')
    expect(crop.inlineStyle).toMatchObject({
      'background-size': '100px 100px',
      'background-position': '0px 0px',
      'background-repeat': 'no-repeat'
    })
  })

  test('a crop window follows the transform translation and zoom', () => {
    const crop = projected({
      imageScaleMode: 'CROP',
      imageTransform: { m00: 0.5, m01: 0, m02: 0.25, m10: 0, m11: 0.5, m12: 0.5 }
    })
    expect(crop.inlineStyle).toMatchObject({
      'background-size': '200px 200px',
      'background-position': '-50px -100px'
    })
  })

  test('fill and fit stay image elements', () => {
    const fill = projected({ imageScaleMode: 'FILL' })
    expect(fill.tagName).toBe('img')
    expect(fill.attrs.src).toContain('data:image/png;base64,')
    expect(fill.inlineStyle?.['object-fit']).toBe('cover')
    expect(projected({ imageScaleMode: 'FIT' }).inlineStyle?.['object-fit']).toBe('contain')
  })
})

describe('image fill placement in the written formats', () => {
  test('HTML draws a tile as a background box, not an image element', () => {
    const tile = projected({ imageScaleMode: 'TILE', scale: 4 })
    const html = serializeHTML({ type: 'element', tagName: 'div', children: [tile] })
    expect(html).toContain('<div')
    expect(html).not.toContain('<img')
    expect(html).toContain('background-repeat: repeat')
    expect(html).toContain('background-size: 4px 4px')
  })

  test('Tailwind classes keep the tile repeating at its scaled size', () => {
    const graph = new SceneGraph()
    graph.images.set(HASH, PNG)
    const layer = graph.createNode('RECTANGLE', graph.getPages()[0].id, {
      width: 100,
      height: 100,
      fills: [
        {
          type: 'IMAGE',
          imageHash: HASH,
          imageScaleMode: 'TILE',
          scale: 4,
          color: TRANSPARENT,
          opacity: 1,
          visible: true,
          blendMode: 'NORMAL'
        } as Fill
      ]
    })
    const jsx = sceneNodesToTailwindJSX(graph, [layer.id])
    expect(jsx).toContain('bg-repeat')
    expect(jsx).toContain('[background-size:4px_4px]')
    expect(jsx).toContain('bg-[url(')
  })
})
