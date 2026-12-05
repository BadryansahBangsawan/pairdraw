import { describe, expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'

import { expectDefined } from '#core-tests/helpers/assert'
import { toUint8Array } from 'js-base64'

import { prepareSVGImport } from '@pairdraw/core/io/formats/svg'
import { parseDrawIOFile } from '@pairdraw/drawio'
import { SceneGraph, type SceneNode } from '@pairdraw/scene-graph'
import {
  boundEndpoint,
  connectorRouteEnds,
  connectorSublayers,
  createConnector,
  freeEndpoint
} from '@pairdraw/scene-graph/connectors'
import { getWorldMatrix } from '@pairdraw/scene-graph/coordinate'
import { createShapeWithText } from '@pairdraw/scene-graph/generated'
import { polygonVertices } from '@pairdraw/scene-graph/geometry'
import Matrix from '@pairdraw/scene-graph/matrix'

import { BUILTIN_IO_FORMATS, IORegistry } from '#core/io'
import type { ExportTarget } from '#core/io'
import { computeContentBounds } from '#core/io/formats/raster'

const io = new IORegistry(BUILTIN_IO_FORMATS)

/** A flowchart as draw.io saves it: shapes, text, elbowed, dashed, bent, and curved edges. */
const ORDER_FLOW = readFileSync(new URL('order-flow.drawio', import.meta.url), 'utf8')

async function read(source: string) {
  return (await io.readDocument({ name: 'flow.drawio', data: new TextEncoder().encode(source) }))
    .graph
}

async function write(graph: SceneGraph): Promise<string> {
  const format = expectDefined(io.getFormat('drawio'))
  const result = expectDefined(await format.writeDocument?.(graph))
  if (typeof result.data !== 'string') throw new Error('Expected draw.io XML')
  return result.data
}

/** The cells a draw.io export of `target` writes on its one page. */
async function exported(graph: SceneGraph, target: ExportTarget) {
  const result = await io.exportContent('drawio', { graph, target })
  if (typeof result.data !== 'string') throw new Error('Expected draw.io XML')
  const file = expectDefined(parseDrawIOFile(result.data))
  return expectDefined(file.pages[0]).cells
}

/** A page with a rectangle and, in a group at 100, 100, a shape and a connector out of it. */
function grouped() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const rect = graph.createNode('RECTANGLE', page.id, { name: 'Alone', width: 40, height: 40 })
  const group = graph.createNode('GROUP', page.id, {
    name: 'Group',
    x: 100,
    y: 100,
    width: 200,
    height: 100
  })
  const shape = createShapeWithText(
    graph,
    group.id,
    { name: 'Inner', x: 10, y: 20, width: 60, height: 40 },
    {}
  )
  const connector = createConnector(graph, group.id, {
    start: boundEndpoint(shape.id, 'RIGHT'),
    end: freeEndpoint(180, 40)
  })
  return { graph, page, rect, group, shape, connector }
}

/** What a page holds, as a round trip should keep it. */
function summary(graph: SceneGraph) {
  const page = graph.getPages()[0]
  const name = (id: string | null | undefined) => (id ? graph.getNode(id)?.name : null)
  return graph.getChildren(page.id).map((node: SceneNode) =>
    node.type === 'CONNECTOR'
      ? {
          type: node.type,
          lineType: node.connectorLineType,
          from: name(node.connectorStart?.nodeId),
          to: name(node.connectorEnd?.nodeId),
          caps: [node.connectorStartCap, node.connectorEndCap],
          label: connectorSublayers(graph, node)?.label.text
        }
      : {
          type: node.type,
          kind: node.shapeWithTextType,
          name: node.name,
          box: [node.x, node.y, node.width, node.height].map(Math.round),
          fill: node.fills[0]?.type === 'SOLID' ? node.fills[0].color : null
        }
  )
}

describe('saving a draw.io file', () => {
  test('a diagram opened from draw.io saves to one that opens the same', async () => {
    const opened = await read(ORDER_FLOW)
    const saved = await write(opened)
    expect(saved).toStartWith('<mxfile host="Pairdraw">')
    expect(summary(await read(saved))).toEqual(summary(opened))
  })

  test('a dragged connector saves the corners it was dragged to, which draw.io runs through', async () => {
    const opened = await read(ORDER_FLOW)
    const file = expectDefined(parseDrawIOFile(await write(opened)))
    const bent = expectDefined(file.pages[0]?.cells.find((cell) => cell.value === 'no'))
    expect(bent.geometry.points).toContainEqual({ x: 420, y: 160 })
    expect(bent.geometry.points).toContainEqual({ x: 530, y: 160 })
    expect(bent.style.values.edgeStyle).toBe('orthogonalEdgeStyle')
  })

  test('a layer draw.io has no cell for goes as an SVG image of itself', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    graph.createNode('STAR', page.id, {
      name: 'Star',
      x: 10,
      y: 20,
      width: 40,
      height: 40,
      fills: [{ type: 'SOLID', color: { r: 1, g: 0.8, b: 0, a: 1 }, opacity: 1, visible: true }]
    })
    const connector = createConnector(graph, page.id, {
      start: freeEndpoint(100, 100),
      end: freeEndpoint(300, 100)
    })
    graph.updateNode(connector.id, { name: 'Loose' })
    const [star, edge] = expectDefined(parseDrawIOFile(await write(graph))).pages[0]?.cells ?? []
    expect(star.style.values.shape).toBe('image')
    expect(star.style.values.image).toStartWith('data:image/svg+xml,')
    expect(star.geometry).toMatchObject({ x: 10, y: 20, width: 40, height: 40 })
    // A free connector keeps its ends as points.
    expect(edge.geometry).toMatchObject({
      sourcePoint: { x: 100, y: 100 },
      targetPoint: { x: 300, y: 100 }
    })
  })

  test('turned rectangles, ellipses, and text keep their turn', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    graph.createNode('RECTANGLE', page.id, { width: 40, height: 20, rotation: 30 })
    graph.createNode('ELLIPSE', page.id, { width: 40, height: 20, rotation: -45 })
    graph.createNode('TEXT', page.id, { width: 40, height: 20, rotation: 15, text: 'Turned' })
    const cells = expectDefined(parseDrawIOFile(await write(graph))).pages[0]?.cells ?? []
    expect(cells.map((cell) => cell.style.values.rotation)).toEqual(['30', '-45', '15'])
  })

  test('turned and mirrored layers, also in a turned and mirrored group, open where they were', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const group = graph.createNode('GROUP', page.id, {
      x: 100,
      y: 80,
      width: 300,
      height: 200,
      rotation: 30,
      flipX: true
    })
    const shapes = [
      { text: 'Up', shapeWithTextType: 'TRIANGLE_UP', rotation: 20, flipY: true },
      { text: 'Quarter', shapeWithTextType: 'TRIANGLE_UP', rotation: 90 },
      { text: 'Left', shapeWithTextType: 'PARALLELOGRAM_LEFT', rotation: -10, flipX: true },
      { text: 'Both', shapeWithTextType: 'DIAMOND', rotation: 45, flipX: true, flipY: true }
    ] as const
    for (const [index, { text, ...fields }] of shapes.entries()) {
      const at = { x: 20 + index * 70, y: 30, width: 60, height: 40 }
      createShapeWithText(graph, page.id, { ...at, ...fields, name: text }, { text })
      const name = `${text} grouped`
      createShapeWithText(graph, group.id, { ...at, ...fields, name }, { text: name })
    }
    graph.createNode('TEXT', group.id, {
      name: 'Note',
      x: 10,
      y: 120,
      width: 80,
      height: 20,
      text: 'Note'
    })
    graph.createNode('TEXT', page.id, {
      x: 300,
      y: 300,
      width: 80,
      height: 20,
      rotation: 15,
      flipX: true,
      name: 'Mirrored',
      text: 'Mirrored'
    })

    /** Where each named layer's corners land on the page, in its own order. */
    const corners = (of: SceneGraph) =>
      Object.fromEntries(
        [...of.getAllNodes()]
          .filter((node) => node.type === 'SHAPE_WITH_TEXT' || node.type === 'TEXT')
          // A shape's label goes with its shape.
          .filter((node) => of.getNode(node.parentId ?? '')?.type !== 'SHAPE_WITH_TEXT')
          .map((node) => [
            node.name,
            Matrix.mapPoints(getWorldMatrix(node, of), [
              0,
              0,
              node.width,
              0,
              node.width,
              node.height,
              0,
              node.height
            ]).map((n) => Math.round(n * 10) / 10)
          ])
      )
    const opened = await read(await write(graph))
    const { Left: left, ...before } = corners(graph)
    const { Left: reopened, ...after } = corners(opened)
    expect(Object.keys(before)).toHaveLength(9)
    expect(after).toEqual(before)
    // A mirrored left parallelogram is a right one.
    const right = [...opened.getAllNodes()].find((node) => node.name === 'Left')
    expect(right?.shapeWithTextType).toBe('PARALLELOGRAM_RIGHT')
    const points = (flat: number[] = []) =>
      flat.flatMap((n, i) => (i % 2 ? [] : [`${n},${flat[i + 1]}`])).toSorted()
    expect(points(reopened)).toEqual(points(left))
  })

  test('non-rectangular shapes name the outline edges attach to', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    for (const shapeWithTextType of ['ELLIPSE', 'DIAMOND', 'TRIANGLE_UP', 'HEXAGON'] as const) {
      createShapeWithText(graph, page.id, { shapeWithTextType, width: 60, height: 40 }, {})
    }
    const cells = expectDefined(parseDrawIOFile(await write(graph))).pages[0]?.cells ?? []
    expect(cells.map((cell) => cell.style.values.perimeter)).toEqual([
      'ellipsePerimeter',
      'rhombusPerimeter',
      'trianglePerimeter',
      'hexagonPerimeter2'
    ])
  })

  test('connector ends on rotated or flipped shapes land on the drawn attachment point', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const rotated = graph.createNode('RECTANGLE', page.id, {
      name: 'Rotated',
      x: 100,
      y: 100,
      width: 120,
      height: 60,
      rotation: 90
    })
    const tilted = graph.createNode('RECTANGLE', page.id, {
      name: 'Tilted',
      x: 300,
      y: 100,
      width: 120,
      height: 60,
      rotation: 45
    })
    const flipped = graph.createNode('RECTANGLE', page.id, {
      name: 'Flipped',
      x: 500,
      y: 100,
      width: 120,
      height: 60,
      flipX: true,
      rotation: 30
    })
    const pinned = graph.createNode('RECTANGLE', page.id, {
      name: 'Pinned',
      x: 700,
      y: 100,
      width: 120,
      height: 60,
      flipX: true
    })

    const c1 = createConnector(graph, page.id, {
      start: boundEndpoint(rotated.id, 'TOP'),
      end: freeEndpoint(160, 0),
      startCap: 'DIAMOND_FILLED',
      endCap: 'DIAMOND_FILLED'
    })
    const c2 = createConnector(graph, page.id, {
      start: boundEndpoint(tilted.id, 'TOP'),
      end: freeEndpoint(360, 0),
      startCap: 'DIAMOND_FILLED',
      endCap: 'DIAMOND_FILLED'
    })
    const c3 = createConnector(graph, page.id, {
      start: boundEndpoint(flipped.id, 'RIGHT'),
      end: freeEndpoint(700, 130),
      startCap: 'DIAMOND_FILLED',
      endCap: 'DIAMOND_FILLED'
    })
    const c4 = createConnector(graph, page.id, {
      start: { nodeId: pinned.id, magnet: 'NONE', position: { x: 120, y: 30 } },
      end: freeEndpoint(650, 130),
      startCap: 'DIAMOND_FILLED',
      endCap: 'DIAMOND_FILLED'
    })

    // Also test a shape inside a rotated frame, attached to an entry endpoint on a sibling on the page.
    const rotatedFrame = graph.createNode('FRAME', page.id, {
      name: 'RotatedFrame',
      x: 100,
      y: 300,
      width: 200,
      height: 100,
      rotation: 90
    })
    const nestedChild = graph.createNode('RECTANGLE', rotatedFrame.id, {
      name: 'NestedChild',
      x: 10,
      y: 20,
      width: 80,
      height: 40
    })
    const c5 = createConnector(graph, page.id, {
      start: freeEndpoint(200, 500),
      end: boundEndpoint(nestedChild.id, 'BOTTOM'),
      startCap: 'DIAMOND_FILLED',
      endCap: 'DIAMOND_FILLED'
    })

    // And a connector inside the same rotated frame attached to the child's TOP in frame axes.
    const c6 = createConnector(graph, rotatedFrame.id, {
      start: boundEndpoint(nestedChild.id, 'TOP'),
      end: freeEndpoint(50, -50),
      startCap: 'DIAMOND_FILLED',
      endCap: 'DIAMOND_FILLED'
    })

    const xml = await write(graph)
    const cells = expectDefined(parseDrawIOFile(xml)).pages[0]?.cells ?? []

    /** Where draw.io's mxGraph.getConnectionPoint places an edge's end on a rectangle cell. */
    const drawioPoint = (
      vertexName: string,
      edge: { style: { values: Partial<Record<string, string>> } },
      prefix: 'exit' | 'entry'
    ) => {
      const vertex = expectDefined(
        cells.find((c) => c.style.values.pairdrawName === encodeURIComponent(vertexName))
      )
      const fx = Number(edge.style.values[`${prefix}X`])
      const fy = Number(edge.style.values[`${prefix}Y`])
      const { x, y, width, height } = vertex.geometry
      // Sum parent origins on page so nested vertices resolve in page coordinates.
      const byId = new Map(cells.map((c) => [c.id, c]))
      let ox = 0
      let oy = 0
      let parentId = vertex.parent
      while (parentId !== '1') {
        const parentCell = byId.get(parentId)
        if (!parentCell) break
        ox += parentCell.geometry.x
        oy += parentCell.geometry.y
        parentId = parentCell.parent
      }
      const gx = ox + x
      const gy = oy + y
      const cx = gx + width / 2
      const cy = gy + height / 2
      let px = gx + fx * width
      let py = gy + fy * height
      const perimeter = edge.style.values[`${prefix}Perimeter`] !== '0'
      if (perimeter) {
        const dx = px - cx
        const dy = py - cy
        const scale = Math.max(Math.abs(dx) / (width / 2), Math.abs(dy) / (height / 2))
        if (scale > 0) {
          px = cx + dx / scale
          py = cy + dy / scale
        }
      } else {
        if (vertex.style.values.flipH === '1') px = 2 * cx - px
        if (vertex.style.values.flipV === '1') py = 2 * cy - py
      }
      const rad = ((Number(vertex.style.values.rotation ?? 0) || 0) * Math.PI) / 180
      const cos = Math.cos(rad)
      const sin = Math.sin(rad)
      return {
        x: cx + (px - cx) * cos - (py - cy) * sin,
        y: cy + (px - cx) * sin + (py - cy) * cos
      }
    }

    const pageOf = (connector: SceneNode) => {
      const ends = expectDefined(connectorRouteEnds(graph, connector))
      const parent = connector.parentId ? graph.getNode(connector.parentId) : undefined
      const mat =
        parent && parent.type !== 'CANVAS' ? getWorldMatrix(parent, graph) : Matrix.identity()
      return {
        start: Matrix.mapPoint(mat, ends.start),
        end: Matrix.mapPoint(mat, ends.end)
      }
    }

    const findEdgeFor = (vertexName: string, side: 'source' | 'target') => {
      const vertex = expectDefined(
        cells.find((c) => c.style.values.pairdrawName === encodeURIComponent(vertexName))
      )
      return expectDefined(cells.find((c) => c.kind === 'edge' && c[side] === vertex.id))
    }

    for (const [connector, vertexName, side] of [
      [c1, 'Rotated', 'source'],
      [c2, 'Tilted', 'source'],
      [c3, 'Flipped', 'source'],
      [c4, 'Pinned', 'source'],
      [c5, 'NestedChild', 'target'],
      [c6, 'NestedChild', 'source']
    ] as const) {
      const expected = pageOf(connector)[side === 'source' ? 'start' : 'end']
      const edge = findEdgeFor(vertexName, side)
      const actual = drawioPoint(vertexName, edge, side === 'source' ? 'exit' : 'entry')
      expect(actual.x).toBeCloseTo(expected.x, 0)
      expect(actual.y).toBeCloseTo(expected.y, 0)
    }

    // Also verify Pairdraw round-trip keeps the drawn endpoints for rotated/flipped FigJam shapes.
    const roundtripGraph = new SceneGraph()
    const roundtripPage = roundtripGraph.getPages()[0]
    const rtRotated = createShapeWithText(
      roundtripGraph,
      roundtripPage.id,
      { name: 'RT Rotated', x: 100, y: 100, width: 120, height: 60, rotation: 90, strokes: [] },
      {}
    )
    const rtFlipped = createShapeWithText(
      roundtripGraph,
      roundtripPage.id,
      {
        name: 'RT Flipped',
        x: 300,
        y: 100,
        width: 120,
        height: 60,
        flipX: true,
        rotation: 30,
        strokes: []
      },
      {}
    )
    const rtC1 = createConnector(roundtripGraph, roundtripPage.id, {
      start: boundEndpoint(rtRotated.id, 'TOP'),
      end: freeEndpoint(160, 0),
      startCap: 'DIAMOND_FILLED',
      endCap: 'DIAMOND_FILLED'
    })
    const rtC2 = createConnector(roundtripGraph, roundtripPage.id, {
      start: boundEndpoint(rtFlipped.id, 'RIGHT'),
      end: freeEndpoint(500, 130),
      startCap: 'DIAMOND_FILLED',
      endCap: 'DIAMOND_FILLED'
    })
    const reopened = await read(await write(roundtripGraph))
    for (const connector of [rtC1, rtC2]) {
      const before = expectDefined(connectorRouteEnds(roundtripGraph, connector))
      const back = expectDefined(
        [...reopened.getAllNodes()].find(
          (n) =>
            n.type === 'CONNECTOR' &&
            Math.hypot(
              (connectorRouteEnds(reopened, n)?.start.x ?? 0) - before.start.x,
              (connectorRouteEnds(reopened, n)?.start.y ?? 0) - before.start.y
            ) < 1 &&
            Math.hypot(
              (connectorRouteEnds(reopened, n)?.end.x ?? 0) - before.end.x,
              (connectorRouteEnds(reopened, n)?.end.y ?? 0) - before.end.y
            ) < 1
        )
      )
      expect(back).toBeDefined()
    }
  })
})

describe('exporting part of a design as draw.io', () => {
  test('a page holds that page’s layers, a node only itself', async () => {
    const { graph, page, rect, group } = grouped()
    const other = graph.addPage('Other')
    graph.createNode('RECTANGLE', other.id, { width: 10, height: 10 })
    expect((await exported(graph, { scope: 'page', pageId: page.id })).length).toBeGreaterThan(2)
    const [only, ...rest] = await exported(graph, { scope: 'node', nodeId: rect.id })
    expect([only?.geometry.width, rest.length]).toEqual([40, 0])
    const selected = await exported(graph, { scope: 'selection', nodeIds: [rect.id, group.id] })
    expect(selected.filter((cell) => cell.parent === '1')).toHaveLength(2)
    await expect(exported(graph, { scope: 'selection', nodeIds: [] })).rejects.toThrow(
      'Nothing to export'
    )
  })

  test('layers selected inside a group keep their place on the page', async () => {
    const { graph, shape, connector } = grouped()
    const cells = await exported(graph, { scope: 'selection', nodeIds: [shape.id, connector.id] })
    const [vertex, edge] = cells
    expect(vertex?.geometry).toMatchObject({ x: 110, y: 120, width: 60, height: 40 })
    expect(edge?.geometry.targetPoint).toEqual({ x: 280, y: 140 })
  })

  test('a layer chosen with a group it is in is written once, inside the group', async () => {
    const { graph, group, shape } = grouped()
    const cells = await exported(graph, { scope: 'selection', nodeIds: [group.id, shape.id] })
    const ids = cells.map((cell) => cell.id)
    expect(new Set(ids).size).toBe(ids.length)
    const groupCell = expectDefined(cells.find((cell) => cell.style.names.includes('group')))
    expect(cells.filter((cell) => cell.parent === '1')).toEqual([groupCell])
  })

  test('an edge whose layer is left out keeps that end as a point where its line ran', async () => {
    const { graph, connector } = grouped()
    const [edge] = await exported(graph, { scope: 'selection', nodeIds: [connector.id] })
    expect(edge?.source).toBeNull()
    // Off the shape's right side, 10 + 60 across and 20 + 40 / 2 down in the group at 100, 100,
    // by the gap a joined end leaves.
    expect(edge?.geometry.sourcePoint).toEqual({ x: 176, y: 140 })
  })

  test('measures a group inside a rotated or flipped parent in page coordinates', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const rotated = graph.createNode('FRAME', page.id, {
      name: 'Rotated',
      x: 100,
      y: 100,
      width: 200,
      height: 100,
      rotation: 90
    })
    const rotatedGroup = graph.createNode('GROUP', rotated.id, {
      name: 'Rotated group',
      x: 10,
      y: 20,
      width: 60,
      height: 30
    })
    graph.createNode('RECTANGLE', rotatedGroup.id, { width: 60, height: 30 })

    const rotatedCells = await exported(graph, { scope: 'page', pageId: page.id })
    const rotatedGroupCell = expectDefined(
      rotatedCells.find(
        (cell) =>
          cell.style.values.pairdrawName === 'Rotated group' || cell.style.names.includes('group')
      )
    )
    expect(rotatedGroupCell.geometry).toMatchObject({ x: 100, y: -40, width: 30, height: 60 })

    const flipped = graph.createNode('FRAME', page.id, {
      name: 'Flipped',
      x: 100,
      y: 300,
      width: 200,
      height: 100,
      flipX: true
    })
    const flippedGroup = graph.createNode('GROUP', flipped.id, {
      name: 'Flipped group',
      x: 10,
      y: 20,
      width: 60,
      height: 30
    })
    graph.createNode('RECTANGLE', flippedGroup.id, {
      width: 60,
      height: 30,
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

    const flippedCells = await exported(graph, { scope: 'selection', nodeIds: [flippedGroup.id] })
    expect(flippedCells[0]?.geometry).toMatchObject({ x: 200, y: 320, width: 90, height: 40 })
  })

  test('exports picture fallback polygons inside rotated and flipped parents with matching geometry and SVG paths', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]

    const rotatedFrame = graph.createNode('FRAME', page.id, {
      x: 100,
      y: 100,
      width: 200,
      height: 150,
      rotation: 30
    })
    const rotatedPoly = graph.createNode('POLYGON', rotatedFrame.id, {
      x: 20,
      y: 25,
      width: 100,
      height: 60,
      pointCount: 3,
      fills: [{ type: 'SOLID', color: { r: 1, g: 0.5, b: 0, a: 1 }, opacity: 1, visible: true }]
    })

    const flippedRotatedOuter = graph.createNode('FRAME', page.id, {
      x: 400,
      y: 100,
      width: 220,
      height: 160,
      flipX: true
    })
    const flippedRotatedInner = graph.createNode('FRAME', flippedRotatedOuter.id, {
      x: 15,
      y: 20,
      width: 160,
      height: 120,
      rotation: 30
    })
    const flippedPoly = graph.createNode('POLYGON', flippedRotatedInner.id, {
      x: 20,
      y: 15,
      width: 100,
      height: 60,
      pointCount: 3,
      rotation: 15,
      fills: [{ type: 'SOLID', color: { r: 0, g: 0.6, b: 1, a: 1 }, opacity: 1, visible: true }]
    })

    for (const poly of [rotatedPoly, flippedPoly]) {
      const bounds = expectDefined(computeContentBounds(graph, [poly.id]), 'poly bounds')
      const [cell] = await exported(graph, { scope: 'selection', nodeIds: [poly.id] })
      expect(cell?.style.values.shape).toBe('image')
      expect(cell?.geometry.x).toBeCloseTo(bounds.minX, 1)
      expect(cell?.geometry.y).toBeCloseTo(bounds.minY, 1)
      expect(cell?.geometry.width).toBeCloseTo(bounds.maxX - bounds.minX, 1)
      expect(cell?.geometry.height).toBeCloseTo(bounds.maxY - bounds.minY, 1)

      const imageURI = expectDefined(cell?.style.values.image, 'data URI')
      expect(imageURI).toStartWith('data:image/svg+xml,')
      const svg = new TextDecoder().decode(
        toUint8Array(imageURI.slice('data:image/svg+xml,'.length))
      )
      const imported = expectDefined(prepareSVGImport(svg), 'imported picture svg')
      expect(imported.width).toBeCloseTo(bounds.maxX - bounds.minX, 1)
      expect(imported.height).toBeCloseTo(bounds.maxY - bounds.minY, 1)

      const localPoints = polygonVertices(poly).flatMap((point) => [point.x, point.y])
      const mapped = Matrix.mapPoints(getWorldMatrix(poly, graph), localPoints)
      const expected = [0, 2, 4]
        .map((index) => [
          (mapped[index] ?? 0) - bounds.minX,
          (mapped[index + 1] ?? 0) - bounds.minY
        ])
        .sort((a, b) => (a[0] ?? 0) - (b[0] ?? 0) || (a[1] ?? 0) - (b[1] ?? 0))
      const actual = (imported.paths[0]?.vectorNetwork.vertices ?? [])
        .map((point) => [point.x, point.y])
        .sort((a, b) => (a[0] ?? 0) - (b[0] ?? 0) || (a[1] ?? 0) - (b[1] ?? 0))

      expect(actual).toHaveLength(3)
      for (let i = 0; i < 3; i++) {
        expect(actual[i]?.[0]).toBeCloseTo(expected[i]?.[0] ?? 0, 1)
        expect(actual[i]?.[1]).toBeCloseTo(expected[i]?.[1] ?? 0, 1)
      }
    }
  })
})
