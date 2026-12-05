import { describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'
import { DOMParser } from '@xmldom/xmldom'

import { renderNodesToSVG, renderRegionSVG } from '@pairdraw/core/io/formats/svg'
import { SceneGraph, type Effect, type Stroke } from '@pairdraw/scene-graph'
import type { Rect } from '@pairdraw/scene-graph/primitives'

const blackFill = {
  type: 'SOLID' as const,
  color: { r: 0, g: 0, b: 0, a: 1 },
  opacity: 1,
  visible: true
}

const blueFill = {
  type: 'SOLID' as const,
  color: { r: 0, g: 0, b: 1, a: 1 },
  opacity: 1,
  visible: true
}

function solidStroke(weight: number, align: Stroke['align']): Stroke {
  return {
    type: 'SOLID',
    color: { r: 0, g: 0, b: 0, a: 1 },
    opacity: 1,
    visible: true,
    weight,
    align
  }
}

function dropShadow(offsetX: number, offsetY: number, radius: number, spread = 0): Effect {
  return {
    type: 'DROP_SHADOW',
    color: { r: 0, g: 0, b: 0, a: 0.5 },
    offset: { x: offsetX, y: offsetY },
    radius,
    spread,
    visible: true
  }
}

function layerBlur(radius: number): Effect {
  return {
    type: 'LAYER_BLUR',
    color: { r: 0, g: 0, b: 0, a: 0 },
    offset: { x: 0, y: 0 },
    radius,
    spread: 0,
    visible: true
  }
}

/** Parses the `<filter>` region (`x`, `y`, `width`, `height`) for the first filtered element in `svg`. */
function parseFilterRegion(svg: string): Rect {
  const doc = new DOMParser().parseFromString(svg, 'image/svg+xml')
  const filteredGroups = Array.from(doc.getElementsByTagName('g')).filter((group) =>
    group.hasAttribute('filter')
  )
  expect(filteredGroups).toHaveLength(1)
  const filtered = expectDefined(filteredGroups[0], 'filtered <g>')
  const filterAttr = expectDefined(filtered.getAttribute('filter'), 'filter attribute')
  const match = /^url\(#([^)]+)\)$/.exec(filterAttr)
  const filterId = expectDefined(match?.[1], 'filter id')
  const filters = Array.from(doc.getElementsByTagName('filter'))
  const filterEl = expectDefined(
    filters.find((el) => el.getAttribute('id') === filterId),
    `filter #${filterId}`
  )
  expect(filterEl.getAttribute('filterUnits')).toBe('userSpaceOnUse')
  return {
    x: Number(filterEl.getAttribute('x')),
    y: Number(filterEl.getAttribute('y')),
    width: Number(filterEl.getAttribute('width')),
    height: Number(filterEl.getAttribute('height'))
  }
}

/** Asserts that `region` completely encloses `[minX, maxX] x [minY, maxY]`. */
function expectCovers(region: Rect, minX: number, minY: number, maxX: number, maxY: number): void {
  expect(region.x).toBeLessThanOrEqual(minX)
  expect(region.y).toBeLessThanOrEqual(minY)
  expect(region.x + region.width).toBeGreaterThanOrEqual(maxX)
  expect(region.y + region.height).toBeGreaterThanOrEqual(maxY)
}

/** Asserts that `svg`'s drawn `<line>` stroke plus `margin` is enclosed by `region`. */
function expectLineCoversDrawnStroke(svg: string, region: Rect, margin: number): void {
  const doc = new DOMParser().parseFromString(svg, 'image/svg+xml')
  const lineEl = expectDefined(doc.getElementsByTagName('line')[0], '<line> element')
  const x1 = Number(lineEl.getAttribute('x1'))
  const y1 = Number(lineEl.getAttribute('y1'))
  const x2 = Number(lineEl.getAttribute('x2'))
  const y2 = Number(lineEl.getAttribute('y2'))
  const halfStroke = Number(lineEl.getAttribute('stroke-width')) / 2
  const dx = x2 - x1
  const dy = y2 - y1
  const len = Math.hypot(dx, dy) || 1
  const cap = lineEl.getAttribute('stroke-linecap')
  const capPad = cap === 'round' || cap === 'square' ? halfStroke : 0
  const padX = (Math.abs(dy) / len) * halfStroke + (Math.abs(dx) / len) * capPad + margin
  const padY = (Math.abs(dx) / len) * halfStroke + (Math.abs(dy) / len) * capPad + margin
  expectCovers(
    region,
    Math.min(x1, x2) - padX,
    Math.min(y1, y2) - padY,
    Math.max(x1, x2) + padX,
    Math.max(y1, y2) + padY
  )
}

describe('SVG filter region bounds', () => {
  test('covers a LINE whose stroke extends above y = 0 with a drop shadow', () => {
    const graph = new SceneGraph()
    const page = expectDefined(graph.getPages()[0], 'page')
    const line = graph.createNode('LINE', page.id, {
      width: 100,
      height: 0,
      strokeWeight: 20,
      strokes: [solidStroke(20, 'CENTER')],
      effects: [dropShadow(0, 4, 6)]
    })

    const svg = expectDefined(
      renderNodesToSVG(graph, page.id, [line.id], { xmlDeclaration: false }),
      'SVG output'
    )
    const region = parseFilterRegion(svg)

    // Line stroke sits from y = -20 to y = 0; radius 6 + dy 4 pushes shadow to [-26, 10].
    expectLineCoversDrawnStroke(svg, region, 6)
    expectCovers(region, -6, -26, 106, 10)
  })

  test('covers a LINE with arrow heads and a blur', () => {
    const graph = new SceneGraph()
    const page = expectDefined(graph.getPages()[0], 'page')
    const line = graph.createNode('LINE', page.id, {
      width: 120,
      height: 0,
      strokeWeight: 6,
      strokeCap: 'TRIANGLE_FILLED',
      strokes: [solidStroke(6, 'CENTER')],
      effects: [layerBlur(4)]
    })

    const svg = expectDefined(
      renderNodesToSVG(graph, page.id, [line.id], { xmlDeclaration: false }),
      'SVG output'
    )
    const region = parseFilterRegion(svg)
    const doc = new DOMParser().parseFromString(svg, 'image/svg+xml')
    const headPaths = Array.from(doc.getElementsByTagName('path'))
    expect(headPaths.length).toBeGreaterThan(0)
    for (const path of headPaths) {
      const coords = (path.getAttribute('d') ?? '').match(/-?\d+(?:\.\d+)?/g)?.map(Number) ?? []
      for (let i = 0; i + 1 < coords.length; i += 2) {
        const px = coords[i] ?? 0
        const py = coords[i + 1] ?? 0
        expectCovers(region, px - 4, py - 4, px + 4, py + 4)
      }
    }
  })

  test('covers a rectangle with a 20 px OUTSIDE stroke and a blur', () => {
    const graph = new SceneGraph()
    const page = expectDefined(graph.getPages()[0], 'page')
    const rect = graph.createNode('RECTANGLE', page.id, {
      width: 100,
      height: 60,
      fills: [blackFill],
      strokes: [solidStroke(20, 'OUTSIDE')],
      effects: [layerBlur(6)]
    })

    const svg = expectDefined(
      renderNodesToSVG(graph, page.id, [rect.id], { xmlDeclaration: false }),
      'SVG output'
    )
    const region = parseFilterRegion(svg)
    expectCovers(region, -26, -26, 126, 86)
  })

  test('covers overflowing children of an unclipped FRAME with a drop shadow', () => {
    const graph = new SceneGraph()
    const page = expectDefined(graph.getPages()[0], 'page')
    const frame = graph.createNode('FRAME', page.id, {
      width: 100,
      height: 100,
      clipsContent: false,
      effects: [dropShadow(0, 8, 6)]
    })
    graph.createNode('RECTANGLE', frame.id, {
      x: -40,
      y: 50,
      width: 200,
      height: 100,
      fills: [blueFill]
    })

    const svg = expectDefined(
      renderNodesToSVG(graph, page.id, [frame.id], { xmlDeclaration: false }),
      'SVG output'
    )
    const region = parseFilterRegion(svg)
    // Child extends [-40, 160] x [50, 150]; frame shadow (dy=8, r=6) extends to [-46, 166] x [-6, 164].
    expectCovers(region, -46, -6, 166, 164)
  })

  test('covers overflowing children of an unclipped GROUP with a blur', () => {
    const graph = new SceneGraph()
    const page = expectDefined(graph.getPages()[0], 'page')
    const group = graph.createNode('GROUP', page.id, {
      width: 100,
      height: 100,
      effects: [layerBlur(6)]
    })
    graph.createNode('RECTANGLE', group.id, {
      x: 60,
      y: -30,
      width: 100,
      height: 180,
      fills: [blueFill]
    })

    const svg = expectDefined(
      renderNodesToSVG(graph, page.id, [group.id], { xmlDeclaration: false }),
      'SVG output'
    )
    const region = parseFilterRegion(svg)
    expectCovers(region, -6, -36, 166, 156)
  })

  test('keeps a clipped FRAME filter region within its clip plus effect reach', () => {
    const graph = new SceneGraph()
    const page = expectDefined(graph.getPages()[0], 'page')
    const frame = graph.createNode('FRAME', page.id, {
      width: 100,
      height: 100,
      clipsContent: true,
      effects: [layerBlur(6)]
    })
    graph.createNode('RECTANGLE', frame.id, {
      x: 80,
      y: 80,
      width: 200,
      height: 200,
      fills: [blueFill]
    })

    const svg = expectDefined(
      renderNodesToSVG(graph, page.id, [frame.id], { xmlDeclaration: false }),
      'SVG output'
    )
    const region = parseFilterRegion(svg)
    expect(region).toEqual({ x: -6, y: -6, width: 112, height: 112 })
  })

  test('keeps local userSpaceOnUse coordinates when node and ancestor are rotated or flipped', () => {
    const graph = new SceneGraph()
    const page = expectDefined(graph.getPages()[0], 'page')
    const parent = graph.createNode('FRAME', page.id, {
      x: 100,
      y: 100,
      width: 300,
      height: 200,
      rotation: 30
    })
    const rect = graph.createNode('RECTANGLE', parent.id, {
      x: 20,
      y: 30,
      width: 200,
      height: 20,
      rotation: 45,
      flipX: true,
      fills: [blackFill],
      strokes: [solidStroke(20, 'OUTSIDE')],
      effects: [layerBlur(4)]
    })

    const selectionSVG = expectDefined(
      renderNodesToSVG(graph, page.id, [rect.id], { xmlDeclaration: false }),
      'selection SVG'
    )
    expectCovers(parseFilterRegion(selectionSVG), -24, -24, 224, 44)

    const regionSVG = expectDefined(
      renderRegionSVG(
        graph,
        page.id,
        { minX: 0, minY: 0, maxX: 500, maxY: 500 },
        { xmlDeclaration: false }
      ),
      'region SVG'
    )
    expectCovers(parseFilterRegion(regionSVG), -24, -24, 224, 44)
  })

  test('covers a rotated overflowing child inside a rotated unclipped FRAME', () => {
    const graph = new SceneGraph()
    const page = expectDefined(graph.getPages()[0], 'page')
    const frame = graph.createNode('FRAME', page.id, {
      x: 150,
      y: 150,
      width: 100,
      height: 100,
      rotation: 30,
      clipsContent: false,
      effects: [layerBlur(6)]
    })
    graph.createNode('RECTANGLE', frame.id, {
      x: 80,
      y: 10,
      width: 60,
      height: 30,
      rotation: 45,
      fills: [blueFill]
    })

    const svg = expectDefined(
      renderNodesToSVG(graph, page.id, [frame.id], { xmlDeclaration: false }),
      'rotated frame SVG'
    )
    const region = parseFilterRegion(svg)
    // Child center at (110, 25); 45 deg rotated half-extent = (30 + 15) * sqrt(2) / 2 ~= 31.82.
    // Child local bounds: x in [78.18, 141.82], y in [-6.82, 56.82], plus blur 6.
    expectCovers(region, -6, -12.82, 147.82, 106)
  })
})
