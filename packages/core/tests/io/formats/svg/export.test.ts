import { describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { computeContentBounds } from '@pairdraw/core/io/formats/raster'
import {
  prepareSVGImport,
  renderNodesToSVG,
  renderSVGNode,
  type SVGExportOptions
} from '@pairdraw/core/io/formats/svg'
import { parsePenFile } from '@pairdraw/pen'
import { SceneGraph, type Fill, type SceneNode, type Stroke } from '@pairdraw/scene-graph'
import { getWorldMatrix } from '@pairdraw/scene-graph/coordinate'
import { createShapeWithText } from '@pairdraw/scene-graph/generated'
import Matrix from '@pairdraw/scene-graph/matrix'
import { outlineSVGPath } from '@pairdraw/scene-graph/polygon'
import type { Vector } from '@pairdraw/scene-graph/primitives'
import { shapeWithTextGeometry } from '@pairdraw/scene-graph/shape-with-text'

import { renderNodeSVGElement } from '#core/io/formats/svg/export'

/** The attributes of the `<line>` an SVG export writes for a line with a 6 px black stroke. */
function exportedLine(
  props: Partial<SceneNode>,
  stroke: Partial<Stroke> = {}
): Map<string, string> {
  const graph = new SceneGraph()
  const page = graph.getPages()[0].id
  const line = graph.createNode('LINE', page, {
    width: 300,
    height: 0,
    strokeWeight: 6,
    ...props,
    strokes: [
      {
        type: 'SOLID',
        color: { r: 0, g: 0, b: 0, a: 1 },
        opacity: 1,
        visible: true,
        weight: 6,
        align: 'CENTER',
        ...stroke
      }
    ]
  })
  const svg = expectDefined(renderNodesToSVG(graph, page, [line.id]), 'SVG output')
  const element = expectDefined(/<line\b([^>]*)>/.exec(svg), 'line element')[1]
  return new Map(
    Array.from(element.matchAll(/([\w-]+)="([^"]*)"/g), ([, name, value]) => [name, value])
  )
}

// The canvas strokes a line as Figma 126 does; its export draws the same.
describe('a line exported to SVG', () => {
  test('takes its cap from the layer when the stroke has none, pulled in to end with the line', () => {
    const line = exportedLine({ strokeCap: 'ROUND' })
    expect(line.get('stroke-linecap')).toBe('round')
    expect(line.get('x1')).toBe('3')
    expect(line.get('x2')).toBe('297')
    expect(line.get('y1')).toBe('-3')
  })

  test('stretches its dashes to whole periods, with half a dash at each end', () => {
    // Dashes of 10 and gaps of 5 fit 20 times into 300 and 7 times, stretched, into 100: Figma's
    // stroke geometry for the 100 px line starts with a dash from 0 to 4.7619, which SVG rounds.
    const long = exportedLine({}, { dashPattern: [10, 5] })
    expect(long.get('stroke-dasharray')).toBe('10 5')
    expect(long.get('stroke-dashoffset')).toBe('5')
    const short = exportedLine({ width: 100 }, { dashPattern: [10, 5] })
    expect(Number(short.get('stroke-dashoffset'))).toBeCloseTo(4.7619, 1)
  })
})

function svgOf(
  build: (graph: SceneGraph, pageId: string) => string[],
  options: SVGExportOptions = {}
): string {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  return expectDefined(
    renderNodesToSVG(graph, pageId, build(graph, pageId), { xmlDeclaration: false, ...options }),
    'SVG output'
  )
}

function rects(svg: string): string[] {
  return Array.from(svg.matchAll(/<rect\b[^>]*>/g), ([element]) => element)
}

function paths(svg: string): string[] {
  return Array.from(svg.matchAll(/<path\b[^>]*>/g), ([element]) => element)
}

/** A move command, enough for a vector geometry to export as a path. */
function moveTo(x: number, y: number): Uint8Array {
  const blob = new Uint8Array(9)
  blob[0] = 1
  const view = new DataView(blob.buffer)
  view.setFloat32(1, x, true)
  view.setFloat32(5, y, true)
  return blob
}

function solid(r: number, g: number, b: number, a: number, opacity: number): Fill {
  return { type: 'SOLID', color: { r, g, b, a }, opacity, visible: true }
}

// Solid fill opacity is a paint attribute. Baking it into the layer would also fade strokes.
describe('solid paint opacity exported to SVG', () => {
  test('keeps sRGB fill opacities and leaves a fully opaque fill unchanged', () => {
    const build = (graph: SceneGraph, pageId: string) => {
      const frame = graph.createNode('FRAME', pageId, { width: 120, height: 40 })
      for (const [index, opacity] of [0, 0.4, 1].entries()) {
        graph.createNode('RECTANGLE', frame.id, {
          x: index * 40,
          width: 40,
          height: 40,
          fills: [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity, visible: true }]
        })
      }
      return [frame.id]
    }

    expect(rects(svgOf(build, { colorSpace: 'srgb' }))).toEqual([
      '<rect width="40" height="40" fill="#000000" fill-opacity="0"/>',
      '<rect width="40" height="40" fill="#000000" fill-opacity="0.4"/>',
      '<rect width="40" height="40" fill="#000000"/>'
    ])
    expect(rects(svgOf(build, { colorSpace: 'display-p3' }))).toEqual([
      '<rect width="40" height="40" fill="color(display-p3 0 0 0 / 0)"/>',
      '<rect width="40" height="40" fill="color(display-p3 0 0 0 / 0.4)"/>',
      '<rect width="40" height="40" fill="color(display-p3 0 0 0)"/>'
    ])
  })

  test('paints a solid fill at its opacity, which replaces color alpha', () => {
    const build = (graph: SceneGraph, pageId: string) => [
      graph.createNode('RECTANGLE', pageId, {
        width: 40,
        height: 40,
        fills: [solid(0, 0, 0, 0.5, 0.5)]
      }).id
    ]
    // `.pen` stores one hex alpha in both fields. The product would export 0.25.
    expect(rects(svgOf(build))).toEqual([
      '<rect width="40" height="40" fill="#000000" fill-opacity="0.5"/>'
    ])
    expect(rects(svgOf(build, { colorSpace: 'display-p3' }))).toEqual([
      '<rect width="40" height="40" fill="color(display-p3 0 0 0 / 0.5)"/>'
    ])

    const colorAlphaOnly = svgOf((graph, pageId) => [
      graph.createNode('RECTANGLE', pageId, {
        width: 40,
        height: 40,
        fills: [solid(0, 0, 0, 0.5, 1)]
      }).id
    ])
    expect(rects(colorAlphaOnly)).toEqual(['<rect width="40" height="40" fill="#000000"/>'])
  })

  test('fades the fill without fading an opaque stroke', () => {
    const svg = svgOf((graph, pageId) => [
      graph.createNode('RECTANGLE', pageId, {
        width: 40,
        height: 40,
        fills: [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 0.4, visible: true }],
        strokes: [
          {
            type: 'SOLID',
            color: { r: 1, g: 0, b: 0, a: 1 },
            opacity: 1,
            visible: true,
            weight: 1,
            align: 'CENTER'
          }
        ]
      }).id
    ])
    expect(svg).toContain(
      '<rect width="40" height="40" fill="#000000" fill-opacity="0.4" stroke="#FF0000" stroke-width="1"/>'
    )
    expect(svg).not.toMatch(/(^|\s)opacity="/)
  })

  test('keeps each fill opacity when a shape has more than one', () => {
    const svg = svgOf((graph, pageId) => [
      graph.createNode('RECTANGLE', pageId, {
        width: 40,
        height: 40,
        fills: [
          { type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 0.4, visible: true },
          { type: 'SOLID', color: { r: 0, g: 0, b: 1, a: 1 }, opacity: 1, visible: true }
        ],
        strokes: [
          {
            type: 'SOLID',
            color: { r: 0, g: 0, b: 0, a: 1 },
            opacity: 0.5,
            visible: true,
            weight: 2,
            align: 'CENTER'
          }
        ]
      }).id
    ])
    expect(rects(svg)).toEqual([
      '<rect width="40" height="40" fill="#FF0000" fill-opacity="0.4"/>',
      '<rect width="40" height="40" fill="#0000FF" stroke="#000000" stroke-width="2" stroke-opacity="0.5"/>'
    ])
  })

  test('keeps stroke opacity and drops color alpha the canvas replaces', () => {
    const stroke = (graph: SceneGraph, pageId: string, color: Stroke['color'], opacity: number) =>
      graph.createNode('RECTANGLE', pageId, {
        width: 40,
        height: 40,
        strokes: [{ type: 'SOLID', color, opacity, visible: true, weight: 2, align: 'CENTER' }]
      }).id

    const partial = svgOf((graph, pageId) => [
      stroke(graph, pageId, { r: 0, g: 0, b: 0, a: 1 }, 0.4)
    ])
    expect(partial).toContain(
      '<rect width="40" height="40" fill="none" stroke="#000000" stroke-width="2" stroke-opacity="0.4"/>'
    )

    const colorAlpha = svgOf((graph, pageId) => [
      stroke(graph, pageId, { r: 0, g: 0, b: 0, a: 0.5 }, 1)
    ])
    expect(colorAlpha).toContain(
      '<rect width="40" height="40" fill="none" stroke="#000000" stroke-width="2"/>'
    )

    const both = svgOf((graph, pageId) => [
      stroke(graph, pageId, { r: 0, g: 0, b: 0, a: 0.5 }, 0.4)
    ])
    expect(both).toContain(
      '<rect width="40" height="40" fill="none" stroke="#000000" stroke-width="2" stroke-opacity="0.4"/>'
    )

    // Display P3 leaves the color opaque so a viewer does not multiply it by stroke-opacity.
    const p3 = svgOf(
      (graph, pageId) => [stroke(graph, pageId, { r: 0, g: 0, b: 0, a: 0.5 }, 0.4)],
      { colorSpace: 'display-p3' }
    )
    expect(p3).toContain(
      '<rect width="40" height="40" fill="none" stroke="color(display-p3 0 0 0)" stroke-width="2" stroke-opacity="0.4"/>'
    )
  })

  test('keeps text fill opacity, and an opaque run does not inherit it', () => {
    const svg = svgOf((graph, pageId) => [
      graph.createNode('TEXT', pageId, {
        text: 'Ab',
        width: 40,
        height: 20,
        fills: [{ type: 'SOLID', color: { r: 0, g: 0, b: 0, a: 1 }, opacity: 0.4, visible: true }],
        styleRuns: [
          { start: 0, length: 1, style: {} },
          {
            start: 1,
            length: 1,
            style: {
              fills: [
                { type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }
              ]
            }
          }
        ]
      }).id
    ])
    expect(svg).toContain(
      '<text x="0" y="14" font-family="Inter" font-size="14" fill="#000000" fill-opacity="0.4" xml:space="preserve"><tspan>A</tspan><tspan fill="#FF0000" fill-opacity="1">b</tspan></text>'
    )
  })

  test('multiplies a character fill color alpha by its opacity', () => {
    const build = (graph: SceneGraph, pageId: string) => [
      graph.createNode('TEXT', pageId, {
        text: 'Ab',
        width: 40,
        height: 20,
        fills: [solid(0, 0, 0, 1, 1)],
        styleRuns: [
          { start: 0, length: 1, style: {} },
          {
            start: 1,
            length: 1,
            style: { fills: [solid(0, 0, 0, 0.5, 0.4)] }
          }
        ]
      }).id
    ]

    expect(svgOf(build)).toContain('<tspan fill="#000000" fill-opacity="0.2">b</tspan>')
    expect(svgOf(build, { colorSpace: 'display-p3' })).toContain(
      '<tspan fill="color(display-p3 0 0 0 / 0.2)">b</tspan>'
    )
  })

  test('exports a .pen #00000080 fill and stroke at that alpha once', () => {
    const graph = parsePenFile(
      JSON.stringify({
        version: '2.21',
        children: [
          {
            id: 'mark',
            type: 'rectangle',
            width: 40,
            height: 40,
            fill: '#00000080',
            stroke: '#00000080',
            strokeWidth: 2
          }
        ]
      })
    )
    const node = expectDefined(graph.getNode('mark'), 'imported rectangle')
    const alpha = 128 / 255
    expect(node.fills[0]).toMatchObject({ opacity: alpha, color: { a: alpha } })
    expect(node.strokes[0]).toMatchObject({ opacity: alpha, color: { a: alpha } })

    const pageId = graph.getPages()[0].id
    const svg = expectDefined(
      renderNodesToSVG(graph, pageId, [node.id], { xmlDeclaration: false }),
      'SVG output'
    )
    expect(svg).toContain(
      '<rect width="40" height="40" fill="#000000" fill-opacity="0.5" stroke="#000000" stroke-width="2" stroke-opacity="0.5"/>'
    )
    expect(svg).not.toContain('0.25')

    const p3 = expectDefined(
      renderNodesToSVG(graph, pageId, [node.id], {
        xmlDeclaration: false,
        colorSpace: 'display-p3'
      }),
      'Display P3 SVG output'
    )
    expect(p3).toContain(
      '<rect width="40" height="40" fill="color(display-p3 0 0 0 / 0.5)" stroke="color(display-p3 0 0 0)" stroke-width="2" stroke-opacity="0.5"/>'
    )
    expect(p3).not.toContain('0.25')
  })

  test('keeps a tinted solid fill opacity beside currentColor in Display P3', () => {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0].id
    const node = graph.createNode('RECTANGLE', pageId, {
      width: 40,
      height: 40,
      fills: [solid(0, 0, 0, 1, 0.4)]
    })
    const element = (colorSpace: 'srgb' | 'display-p3', tinted: boolean) => {
      const drawn = expectDefined(
        renderNodeSVGElement(graph, node, {
          idPrefix: 'n-',
          colorSpace,
          tint: tinted ? () => ['fill'] : undefined
        }),
        'SVG element'
      )
      return renderSVGNode(drawn)
    }

    expect(element('display-p3', true)).toContain('fill="currentColor" fill-opacity="0.4"')
    // Untinted Display P3 still carries the alpha in the color and omits fill-opacity.
    const plain = element('display-p3', false)
    expect(plain).toContain('fill="color(display-p3 0 0 0 / 0.4)"')
    expect(plain).not.toContain('fill-opacity')
    expect(element('srgb', true)).toContain('fill="currentColor" fill-opacity="0.4"')

    // An opaque tint, such as an icon path, stays currentColor without an extra fill-opacity.
    const opaque = graph.createNode('RECTANGLE', pageId, {
      width: 40,
      height: 40,
      fills: [solid(0, 0, 0, 1, 1)]
    })
    const opaqueSVG = renderSVGNode(
      expectDefined(
        renderNodeSVGElement(graph, opaque, {
          idPrefix: 'n-',
          colorSpace: 'display-p3',
          tint: () => ['fill']
        }),
        'opaque SVG element'
      )
    )
    expect(opaqueSVG).toContain('fill="currentColor"')
    expect(opaqueSVG).not.toContain('fill-opacity')
  })

  test('keeps each geometry fill of a vector, translucent and opaque', () => {
    const svg = svgOf((graph, pageId) => [
      graph.createNode('VECTOR', pageId, {
        width: 40,
        height: 40,
        fillGeometry: [
          {
            windingRule: 'NONZERO',
            commandsBlob: moveTo(0, 0),
            fills: [solid(0, 0, 0, 0.5, 0.5), solid(0, 0, 1, 1, 1)]
          },
          {
            windingRule: 'NONZERO',
            commandsBlob: moveTo(10, 0),
            fills: [solid(1, 0, 0, 1, 0.4)]
          }
        ]
      }).id
    ])
    expect(paths(svg)).toEqual([
      '<path d="M0 0" fill="#000000" fill-opacity="0.5" stroke="none"/>',
      '<path d="M0 0" fill="#0000FF"/>',
      '<path d="M10 0" fill="#FF0000" fill-opacity="0.4"/>'
    ])
  })
})

describe('FigJam shapes exported to SVG', () => {
  const stroke: Stroke = {
    type: 'SOLID',
    color: { r: 0, g: 0, b: 0, a: 1 },
    weight: 2,
    opacity: 1,
    visible: true,
    align: 'CENTER'
  }

  /** The SVG a page holding one FigJam shape of `type`, outlined in black, exports to. */
  function exportedShape(shapeWithTextType: SceneNode['shapeWithTextType']) {
    const graph = new SceneGraph()
    const page = graph.getPages()[0].id
    const shape = createShapeWithText(
      graph,
      page,
      { shapeWithTextType, width: 120, height: 80, strokes: [stroke] },
      {}
    )
    return { shape, svg: expectDefined(renderNodesToSVG(graph, page, [shape.id])) }
  }

  test('draw their own outline, not a box', () => {
    const { shape, svg } = exportedShape('DIAMOND')
    const outline = outlineSVGPath(
      shapeWithTextGeometry('DIAMOND', shape.width, shape.height, shape.cornerRadius).outline,
      (value) => Math.round(value * 100) / 100
    )
    expect(svg).toContain(`d="${outline}"`)
    expect(svg).not.toContain('<rect')
  })

  test('stroke their inner lines inside the outline, as a database’s front rim', () => {
    const { svg } = exportedShape('ENG_DATABASE')
    const rim = expectDefined(
      svg.match(/<path d="[^"]+" fill="none"[^>]*clip-path="url\(#([^)]+)\)"/)
    )
    expect(svg).toContain(`<clipPath id="${rim[1]}">`)
    expect(exportedShape('DIAMOND').svg).not.toContain('clip-path')
  })
})

function parseViewBox(svg: string): [number, number, number, number] {
  const raw = expectDefined(/viewBox="([^"]+)"/.exec(svg), 'viewBox')[1]
  const parts = raw.trim().split(/\s+/).map(Number)
  return [parts[0] ?? 0, parts[1] ?? 0, parts[2] ?? 0, parts[3] ?? 0]
}

function sortedPoints(points: readonly Vector[]): Array<[number, number]> {
  return points
    .map((point): [number, number] => [
      Math.round(point.x * 10) / 10,
      Math.round(point.y * 10) / 10
    ])
    .sort((a, b) => a[0] - b[0] || a[1] - b[1])
}

function expectedCornersInViewport(
  graph: SceneGraph,
  node: SceneNode,
  minX: number,
  minY: number
): Array<[number, number]> {
  const mapped = Matrix.mapPoints(getWorldMatrix(node, graph), [
    0,
    0,
    node.width,
    0,
    node.width,
    node.height,
    0,
    node.height
  ])
  const corners: Vector[] = []
  for (let i = 0; i < mapped.length; i += 2) {
    corners.push({ x: (mapped[i] ?? 0) - minX, y: (mapped[i + 1] ?? 0) - minY })
  }
  return sortedPoints(corners)
}

function expectVerticesClose(
  actual: Array<[number, number]>,
  expected: Array<[number, number]>,
  precision = 1
) {
  expect(actual).toHaveLength(expected.length)
  for (let i = 0; i < expected.length; i++) {
    expect(actual[i]?.[0]).toBeCloseTo(expected[i]?.[0] ?? 0, precision)
    expect(actual[i]?.[1]).toBeCloseTo(expected[i]?.[1] ?? 0, precision)
  }
}

describe('rotated and flipped layers exported to SVG', () => {
  test('places a shadowed child inside a 30° rotated parent inside its rotated viewBox', () => {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0].id
    const frame = graph.createNode('FRAME', pageId, {
      x: 100,
      y: 100,
      width: 200,
      height: 200,
      rotation: 30
    })
    const child = graph.createNode('RECTANGLE', frame.id, {
      x: 20,
      y: 30,
      width: 100,
      height: 40,
      fills: [solid(1, 0, 0, 1, 1)],
      effects: [
        {
          type: 'DROP_SHADOW',
          color: { r: 0, g: 0, b: 0, a: 1 },
          offset: { x: 30, y: 10 },
          radius: 0,
          spread: 0,
          visible: true,
          blendMode: 'NORMAL',
          showShadowBehindNode: true
        }
      ]
    })

    const bounds = expectDefined(computeContentBounds(graph, [child.id]), 'content bounds')
    const svg = expectDefined(
      renderNodesToSVG(graph, pageId, [child.id], { xmlDeclaration: false }),
      'SVG output'
    )
    const [vx, vy, vw, vh] = parseViewBox(svg)
    expect(vx).toBe(0)
    expect(vy).toBe(0)
    expect(vw).toBeCloseTo(127.58, 2)
    expect(vh).toBeCloseTo(108.3, 2)

    const imported = expectDefined(prepareSVGImport(svg), 'imported SVG')
    expect(imported.contentBounds.width).toBeCloseTo(
      100 * Math.cos(Math.PI / 6) + 40 * Math.sin(Math.PI / 6),
      1
    )
    expect(imported.contentBounds.height).toBeCloseTo(
      100 * Math.sin(Math.PI / 6) + 40 * Math.cos(Math.PI / 6),
      1
    )
    expect(imported.paths).toHaveLength(1)
    const vertices = sortedPoints(imported.paths[0]?.vectorNetwork.vertices ?? [])
    expectVerticesClose(vertices, expectedCornersInViewport(graph, child, bounds.minX, bounds.minY))
  })

  test('places flipped, rotated+flipped ancestor chains, and top-level rotated layers in T·F·R order', () => {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0].id

    // 1. Child with rotation inside flipX parent
    const flippedParent = graph.createNode('FRAME', pageId, {
      x: 50,
      y: 50,
      width: 200,
      height: 120,
      flipX: true
    })
    const turnedInFlipped = graph.createNode('RECTANGLE', flippedParent.id, {
      x: 20,
      y: 10,
      width: 100,
      height: 40,
      rotation: 30,
      fills: [solid(0, 0.5, 1, 1, 1)]
    })

    // 2. Combined 30° rotated outer + flipX inner parent chain
    const outer = graph.createNode('FRAME', pageId, {
      x: 300,
      y: 100,
      width: 240,
      height: 180,
      rotation: 30
    })
    const inner = graph.createNode('FRAME', outer.id, {
      x: 20,
      y: 15,
      width: 160,
      height: 120,
      flipX: true
    })
    const deepChild = graph.createNode('RECTANGLE', inner.id, {
      x: 10,
      y: 25,
      width: 100,
      height: 40,
      rotation: 15,
      fills: [solid(0, 1, 0, 1, 1)]
    })

    // 3. Top-level 45° rotated rectangle
    const topRotated = graph.createNode('RECTANGLE', pageId, {
      x: 100,
      y: 300,
      width: 100,
      height: 40,
      rotation: 45,
      fills: [solid(1, 0, 1, 1, 1)]
    })

    for (const node of [turnedInFlipped, deepChild, topRotated]) {
      const bounds = expectDefined(computeContentBounds(graph, [node.id]), 'content bounds')
      const svg = expectDefined(
        renderNodesToSVG(graph, pageId, [node.id], { xmlDeclaration: false }),
        `SVG for ${node.id}`
      )
      const imported = expectDefined(prepareSVGImport(svg), 'imported SVG')
      expect(imported.contentBounds.x).toBeCloseTo(0, 1)
      expect(imported.contentBounds.y).toBeCloseTo(0, 1)
      expect(imported.contentBounds.width).toBeCloseTo(bounds.maxX - bounds.minX, 1)
      expect(imported.contentBounds.height).toBeCloseTo(bounds.maxY - bounds.minY, 1)
      const vertices = sortedPoints(imported.paths[0]?.vectorNetwork.vertices ?? [])
      expectVerticesClose(
        vertices,
        expectedCornersInViewport(graph, node, bounds.minX, bounds.minY)
      )
    }
  })

  test('rotates a LINE inside a 90° rotated parent around its own origin', () => {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0].id
    const frame = graph.createNode('FRAME', pageId, {
      x: 100,
      y: 100,
      width: 200,
      height: 100,
      rotation: 90
    })
    const line = graph.createNode('LINE', frame.id, {
      x: 20,
      y: 30,
      width: 80,
      height: 0,
      strokeWeight: 4,
      strokes: [
        {
          type: 'SOLID',
          color: { r: 0, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          weight: 4,
          align: 'CENTER'
        }
      ]
    })

    const bounds = expectDefined(computeContentBounds(graph, [line.id]), 'line bounds')
    const svg = expectDefined(
      renderNodesToSVG(graph, pageId, [line.id], { xmlDeclaration: false }),
      'SVG output'
    )
    const [, , vw, vh] = parseViewBox(svg)
    expect(vw).toBeCloseTo(8, 2)
    expect(vh).toBeCloseTo(88, 2)

    const imported = expectDefined(prepareSVGImport(svg), 'imported SVG')
    const vertices = sortedPoints(imported.paths[0]?.vectorNetwork.vertices ?? [])
    // Line stroke center sits 2px above local y=0, rotated 90° around line's (0, 0) origin.
    const worldEndpoints = Matrix.mapPoints(getWorldMatrix(line, graph), [0, -2, 80, -2])
    const expected = sortedPoints([
      { x: (worldEndpoints[0] ?? 0) - bounds.minX, y: (worldEndpoints[1] ?? 0) - bounds.minY },
      { x: (worldEndpoints[2] ?? 0) - bounds.minX, y: (worldEndpoints[3] ?? 0) - bounds.minY }
    ])
    expectVerticesClose(vertices, expected)

    // Also when its parent is horizontally flipped, mirroring the line and its stroke side.
    const flipped = graph.createNode('FRAME', pageId, {
      x: 300,
      y: 100,
      width: 200,
      height: 100,
      flipX: true
    })
    const flippedLine = graph.createNode('LINE', flipped.id, {
      x: 20,
      y: 30,
      width: 80,
      height: 0,
      strokeWeight: 4,
      strokes: line.strokes
    })
    const flippedBounds = expectDefined(
      computeContentBounds(graph, [flippedLine.id]),
      'flipped line'
    )
    const flippedSVG = expectDefined(
      renderNodesToSVG(graph, pageId, [flippedLine.id], { xmlDeclaration: false }),
      'flipped line SVG'
    )
    const flippedImported = expectDefined(prepareSVGImport(flippedSVG), 'imported flipped line')
    const flippedWorld = Matrix.mapPoints(getWorldMatrix(flippedLine, graph), [0, -2, 80, -2])
    expectVerticesClose(
      sortedPoints(flippedImported.paths[0]?.vectorNetwork.vertices ?? []),
      sortedPoints([
        {
          x: (flippedWorld[0] ?? 0) - flippedBounds.minX,
          y: (flippedWorld[1] ?? 0) - flippedBounds.minY
        },
        {
          x: (flippedWorld[2] ?? 0) - flippedBounds.minX,
          y: (flippedWorld[3] ?? 0) - flippedBounds.minY
        }
      ])
    )
  })

  test('exports a rotated and flipped LINE inside a turned parent where it is drawn', () => {
    const cases = [
      { parent: { rotation: 90 }, line: { rotation: 25, flipX: true } },
      { parent: { flipX: true }, line: { rotation: -35, flipY: true } },
      { parent: { rotation: 30, flipX: true }, line: { rotation: 25, flipX: true } },
      { parent: { rotation: 30, flipY: true }, line: { rotation: 40, flipX: true, flipY: true } }
    ]
    for (const { parent, line: lineTurn } of cases) {
      const graph = new SceneGraph()
      const pageId = graph.getPages()[0].id
      const frame = graph.createNode('FRAME', pageId, {
        x: 100,
        y: 100,
        width: 200,
        height: 120,
        ...parent
      })
      const line = graph.createNode('LINE', frame.id, {
        x: 20,
        y: 30,
        width: 80,
        height: 0,
        strokeWeight: 4,
        strokes: [
          {
            type: 'SOLID',
            color: { r: 0, g: 0, b: 0, a: 1 },
            opacity: 1,
            visible: true,
            weight: 4,
            align: 'CENTER'
          }
        ],
        ...lineTurn
      })
      const bounds = expectDefined(computeContentBounds(graph, [line.id]), 'line bounds')
      const svg = expectDefined(
        renderNodesToSVG(graph, pageId, [line.id], { xmlDeclaration: false }),
        'SVG output'
      )
      const [vx, vy, vw, vh] = parseViewBox(svg)
      expect(vx).toBe(0)
      expect(vy).toBe(0)
      expect(vw).toBeCloseTo(bounds.maxX - bounds.minX, 1)
      expect(vh).toBeCloseTo(bounds.maxY - bounds.minY, 1)

      const imported = expectDefined(prepareSVGImport(svg), 'imported SVG')
      const worldEndpoints = Matrix.mapPoints(getWorldMatrix(line, graph), [0, -2, 80, -2])
      expectVerticesClose(
        sortedPoints(imported.paths[0]?.vectorNetwork.vertices ?? []),
        sortedPoints([
          { x: (worldEndpoints[0] ?? 0) - bounds.minX, y: (worldEndpoints[1] ?? 0) - bounds.minY },
          { x: (worldEndpoints[2] ?? 0) - bounds.minX, y: (worldEndpoints[3] ?? 0) - bounds.minY }
        ])
      )
    }
  })
})
