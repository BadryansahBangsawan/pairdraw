import { describe, expect, test } from 'bun:test'

import { ancestorTurnOf, UNTURNED } from '#scene-graph/ancestor-turn'

import { SceneGraph, type SceneNode } from '@pairdraw/scene-graph'
import { getAxisAlignedWorldBounds } from '@pairdraw/scene-graph/coordinate'
import {
  computeDescendantVisualBounds,
  nodeVisualBounds,
  type VisualBounds,
  type VisualBoundsNode
} from '@pairdraw/scene-graph/geometry'

const at = () => ({ x: 10, y: 20 })

function text(props: Partial<VisualBoundsNode>): VisualBoundsNode {
  return { id: 'text', type: 'TEXT', visible: true, width: 110, height: 40, ...props }
}

// Figma 126 draws a fixed-size text's lines past its box.
describe('text lines past a fixed-size box', () => {
  test('reach the visual bounds', () => {
    expect(nodeVisualBounds(text({ derivedTextHeight: 154 }), at)).toEqual({
      minX: 10,
      minY: 20,
      maxX: 120,
      maxY: 174
    })
  })

  test('turn with the text', () => {
    const bounds = nodeVisualBounds(text({ derivedTextHeight: 154, rotation: 90 }), at)
    expect(bounds.maxX - bounds.minX).toBeCloseTo(154)
    expect(bounds.maxY - bounds.minY).toBeCloseTo(110)
  })

  test('within the box leave it as it is', () => {
    expect(nodeVisualBounds(text({ derivedTextHeight: 30 }), at).maxY).toBe(60)
  })
})

describe('text decoration past a turned box', () => {
  test('reaches out along the turn, not below the canvas box', () => {
    const turned = text({
      width: 100,
      height: 40,
      rotation: 90,
      fontSize: 20,
      textDecoration: 'UNDERLINE'
    })
    const bounds = nodeVisualBounds(turned, () => ({ x: 0, y: 0 }))
    // 3.6 offset + 1.25 thickness + 7 descent below the box, turned with it about the origin.
    expect(bounds.maxY).toBeCloseTo(100)
    expect(bounds.minY).toBeCloseTo(0)
    expect(bounds.maxX - bounds.minX).toBeCloseTo(51.85)
  })
})

// Callers pass `graph.getAbsolutePosition`, the layer's turned origin, not its unturned top-left.
describe('visual bounds from the graph position', () => {
  function turnedRect(props: Partial<SceneNode>) {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const node = graph.createNode('RECTANGLE', page.id, {
      x: 100,
      y: 100,
      width: 100,
      height: 50,
      ...props
    })
    return { graph, node }
  }

  test('a rotated layer matches its drawn box', () => {
    const { graph, node } = turnedRect({ rotation: 45 })
    const bounds = nodeVisualBounds(node, (id) => graph.getAbsolutePosition(id))
    expect(bounds.minX).toBeCloseTo(96.97)
    expect(bounds.minY).toBeCloseTo(71.97)
    const drawn = getAxisAlignedWorldBounds(node, graph)
    expect(bounds.maxX).toBeCloseTo(drawn.x + drawn.width)
    expect(bounds.maxY).toBeCloseTo(drawn.y + drawn.height)
  })
})

/** A closed rect as the command blob a layer's fill geometry holds: move, three lines, close. */
function rectBlob(x: number, y: number, w: number, h: number): Uint8Array {
  const points: Array<[number, number, number]> = [
    [1, x, y],
    [2, x + w, y],
    [2, x + w, y + h],
    [2, x, y + h],
    [0, 0, 0]
  ]
  const bytes = new Uint8Array(points.length * 9 - 8)
  const view = new DataView(bytes.buffer)
  let offset = 0
  for (const [command, px, py] of points) {
    bytes[offset++] = command
    if (command === 0) continue
    view.setFloat32(offset, px, true)
    view.setFloat32(offset + 4, py, true)
    offset += 8
  }
  return bytes
}

// A turned or flipped layer draws where the world matrix puts it, so its visual bounds agree
// with the axis-aligned box of that matrix for every combination.
describe('visual bounds against the world matrix', () => {
  for (const rotation of [0, 30, 90, -45]) {
    for (const flipX of [false, true]) {
      for (const flipY of [false, true]) {
        test(`rotation ${rotation}, flipX ${flipX}, flipY ${flipY}`, () => {
          const graph = new SceneGraph()
          const node = graph.createNode('RECTANGLE', graph.getPages()[0].id, {
            x: 40,
            y: 25,
            width: 120,
            height: 60,
            rotation,
            flipX,
            flipY,
            fillGeometry: [{ windingRule: 'NONZERO', commandsBlob: rectBlob(0, 0, 120, 60) }]
          })
          const bounds = nodeVisualBounds(node, (id) => graph.getAbsolutePosition(id))
          const world = getAxisAlignedWorldBounds(node, graph)
          expect(bounds.minX).toBeCloseTo(world.x, 6)
          expect(bounds.minY).toBeCloseTo(world.y, 6)
          expect(bounds.maxX).toBeCloseTo(world.x + world.width, 6)
          expect(bounds.maxY).toBeCloseTo(world.y + world.height, 6)
        })
      }
    }
  }
})

/** Whether an axis-aligned box holds a point. */
function holds(box: VisualBounds, x: number, y: number): boolean {
  return x >= box.minX && x <= box.maxX && y >= box.minY && y <= box.maxY
}

// A turned clipping frame clips where it is drawn, not by a box anchored at its turned origin.
test('a rotated clipping frame clips to its drawn box', () => {
  const graph = new SceneGraph()
  const frame = graph.createNode('FRAME', graph.getPages()[0].id, {
    x: 100,
    y: 100,
    width: 100,
    height: 100,
    rotation: 45,
    clipsContent: true
  })
  graph.createNode('RECTANGLE', frame.id, { x: 0, y: 0, width: 200, height: 200 })

  const bounds = computeDescendantVisualBounds(
    [frame.id],
    (id) => graph.getNode(id),
    (id) => graph.getAbsolutePosition(id)
  )
  if (!bounds) throw new Error('Missing bounds')
  const world = getAxisAlignedWorldBounds(frame, graph)

  expect(bounds.minX).toBeCloseTo(world.x, 6)
  expect(bounds.minY).toBeCloseTo(world.y, 6)
  expect(bounds.maxX).toBeCloseTo(world.x + world.width, 6)
  expect(bounds.maxY).toBeCloseTo(world.y + world.height, 6)
  expect(holds(bounds, 150, 150)).toBe(true)
  expect(holds(bounds, 235, 170)).toBe(false)
})

function buildDeepTree(depth: number, siblingCount: number, turned: boolean) {
  const nodes = new Map<string, VisualBoundsNode>()
  for (let i = 0; i < depth; i++) {
    const id = `p${i}`
    nodes.set(id, {
      id,
      parentId: i === 0 ? null : `p${i - 1}`,
      width: 100,
      height: 100,
      rotation: turned && i % 5 === 0 ? 15 : 0,
      flipX: turned && i % 7 === 0,
      visible: true,
      childIds: i + 1 < depth ? [`p${i + 1}`] : []
    })
  }
  const parentId = depth > 0 ? `p${depth - 1}` : null
  const siblings: string[] = []
  for (let s = 0; s < siblingCount; s++) {
    const id = `s${s}`
    siblings.push(id)
    nodes.set(id, {
      id,
      parentId,
      width: 0.1,
      height: 10,
      visible: true,
      childIds: [],
      effects: [
        {
          type: 'DROP_SHADOW',
          visible: true,
          radius: 1.3,
          spread: 8,
          offset: { x: -3.3, y: 0 },
          color: { r: 0, g: 0, b: 0, a: 1 }
        }
      ]
    })
  }
  const parent = parentId ? nodes.get(parentId) : undefined
  if (parent) parent.childIds = siblings
  return { nodes, siblings }
}

describe('deep ancestor chains and sibling caching', () => {
  test('5,000-deep chain finishes fast and keeps exact UNTURNED reference', () => {
    const { nodes: unturnedNodes } = buildDeepTree(5_000, 1, false)
    const startUnturned = performance.now()
    const unturned = ancestorTurnOf('s0', (id) => unturnedNodes.get(id))
    const unturnedBounds = computeDescendantVisualBounds(
      ['s0'],
      (id) => unturnedNodes.get(id),
      () => ({ x: 0.1, y: 0 })
    )
    const unturnedMs = performance.now() - startUnturned
    expect(unturned).toBe(UNTURNED)
    expect(unturnedMs).toBeLessThan(200)
    expect(unturnedBounds ? unturnedBounds.maxX - unturnedBounds.minX : 0).toBe(22)

    const { nodes: turnedNodes } = buildDeepTree(5_000, 1, true)
    const startTurned = performance.now()
    const turned = ancestorTurnOf('s0', (id) => turnedNodes.get(id))
    const turnedBounds = computeDescendantVisualBounds(
      ['s0'],
      (id) => turnedNodes.get(id),
      () => ({ x: 10, y: 20 })
    )
    const turnedMs = performance.now() - startTurned
    const leaf = turnedNodes.get('s0')
    if (!leaf) throw new Error('Missing leaf')
    expect(turnedMs).toBeLessThan(200)
    expect(turnedBounds).toEqual(nodeVisualBounds(leaf, () => ({ x: 10, y: 20 }), turned))
  })

  test('1,000 siblings at depth 500 cache ancestor turns and match single-root bounds', () => {
    const { nodes, siblings } = buildDeepTree(500, 1_000, true)
    let getNodeCalls = 0
    const getNode = (id: string) => {
      getNodeCalls++
      return nodes.get(id)
    }
    const at = (id: string) => {
      const idx = Number(id.slice(1))
      return { x: idx * 2, y: idx * 3 }
    }
    const start = performance.now()
    const batchBounds = computeDescendantVisualBounds(siblings, getNode, at)
    const elapsedMs = performance.now() - start

    expect(elapsedMs).toBeLessThan(200)
    expect(getNodeCalls).toBeLessThanOrEqual(5_000)

    const firstBounds = computeDescendantVisualBounds([siblings[0]], (id) => nodes.get(id), at)
    const lastBounds = computeDescendantVisualBounds([siblings[999]], (id) => nodes.get(id), at)
    expect(batchBounds).toEqual({
      minX: Math.min(firstBounds?.minX ?? Infinity, lastBounds?.minX ?? Infinity),
      minY: Math.min(firstBounds?.minY ?? Infinity, lastBounds?.minY ?? Infinity),
      maxX: Math.max(firstBounds?.maxX ?? -Infinity, lastBounds?.maxX ?? -Infinity),
      maxY: Math.max(firstBounds?.maxY ?? -Infinity, lastBounds?.maxY ?? -Infinity)
    })

    const { nodes: unturnedNodes, siblings: unturnedSiblings } = buildDeepTree(500, 1_000, false)
    const unturnedBatch = computeDescendantVisualBounds(
      unturnedSiblings,
      (id) => unturnedNodes.get(id),
      () => ({ x: 0.1, y: 0 })
    )
    expect(unturnedBatch ? unturnedBatch.maxX - unturnedBatch.minX : 0).toBe(22)
  })

  test('does not poison cached ancestor turns across a parentId cycle', () => {
    const nodes: Record<string, VisualBoundsNode> = {
      outer: {
        id: 'outer',
        parentId: 'cycle',
        width: 100,
        height: 100,
        rotation: 90,
        visible: true,
        childIds: ['child']
      },
      cycle: {
        id: 'cycle',
        parentId: 'outer',
        width: 100,
        height: 100,
        flipX: true,
        visible: true,
        childIds: ['outer']
      },
      child: {
        id: 'child',
        parentId: 'outer',
        width: 40,
        height: 10,
        visible: true,
        childIds: []
      }
    }
    const at = () => ({ x: 0, y: 0 })
    const singleCycle = computeDescendantVisualBounds(['cycle'], (id) => nodes[id], at)
    const singleChild = computeDescendantVisualBounds(['child'], (id) => nodes[id], at)
    const combined = computeDescendantVisualBounds(['child', 'cycle'], (id) => nodes[id], at)
    expect(combined).toEqual({
      minX: Math.min(singleChild?.minX ?? Infinity, singleCycle?.minX ?? Infinity),
      minY: Math.min(singleChild?.minY ?? Infinity, singleCycle?.minY ?? Infinity),
      maxX: Math.max(singleChild?.maxX ?? -Infinity, singleCycle?.maxX ?? -Infinity),
      maxY: Math.max(singleChild?.maxY ?? -Infinity, singleCycle?.maxY ?? -Infinity)
    })
  })
})
