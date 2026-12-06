import { getNodeRotationOrigin } from './coordinate'
import type { Rect, Vector } from './primitives'

export interface VisualBounds {
  minX: number
  minY: number
  maxX: number
  maxY: number
}

export interface TurnedBox {
  type?: string
  width: number
  height: number
  rotation?: number
  flipX?: boolean
  flipY?: boolean
}

export interface AncestorTurnNode extends TurnedBox {
  parentId?: string | null
}

/** The turn and flips of a node's ancestors, without moves: (x, y) goes to (a·x + b·y, c·x + d·y). */
export type AncestorTurn = readonly [number, number, number, number]

export const UNTURNED: AncestorTurn = [1, 0, 0, 1]

export function degToRad(degrees: number): number {
  return (degrees * Math.PI) / 180
}

export function rotatePoint(px: number, py: number, cx: number, cy: number, rad: number): Vector {
  const cos = Math.cos(rad)
  const sin = Math.sin(rad)
  return {
    x: cx + (px - cx) * cos - (py - cy) * sin,
    y: cy + (px - cx) * sin + (py - cy) * cos
  }
}

export function isTurned(node: TurnedBox): boolean {
  return (node.rotation ?? 0) !== 0 || Boolean(node.flipX) || Boolean(node.flipY)
}

/**
 * Where a local point lands relative to the box's unturned top-left, turned about
 * `getNodeRotationOrigin` and then flipped about the center, in the order `getNodeLocalMatrix`
 * composes the same two steps.
 */
export function transformLocalPoint(node: TurnedBox, point: Vector): Vector {
  let { x, y } = point
  const rotation = node.rotation ?? 0
  if (rotation !== 0) {
    const origin = getNodeRotationOrigin(node)
    const rotated = rotatePoint(x, y, origin.x, origin.y, degToRad(rotation))
    x = rotated.x
    y = rotated.y
  }
  if (node.flipX) x = node.width - x
  if (node.flipY) y = node.height - y
  return { x, y }
}

/**
 * The unturned top-left of a box whose origin (its own 0,0, as `SceneGraph.getAbsolutePosition`
 * returns it) sits at `origin` after the rotation.
 */
export function unturnedTopLeft(node: TurnedBox, origin: Vector): Vector {
  // `getAbsolutePosition` maps the box's own origin through the world matrix, flips included.
  const offset = transformLocalPoint(node, { x: 0, y: 0 })
  return { x: origin.x - offset.x, y: origin.y - offset.y }
}

function applyTurn(turn: AncestorTurn, vector: Vector): Vector {
  return {
    x: turn[0] * vector.x + turn[1] * vector.y,
    y: turn[2] * vector.x + turn[3] * vector.y
  }
}

/** The turn its children inherit: the ancestors' turn followed by the node's own turn and flips. */
export function childrenTurn(node: TurnedBox, ancestors: AncestorTurn): AncestorTurn {
  if (!isTurned(node)) return ancestors
  const origin = transformLocalPoint(node, { x: 0, y: 0 })
  const alongX = transformLocalPoint(node, { x: 1, y: 0 })
  const alongY = transformLocalPoint(node, { x: 0, y: 1 })
  const x = applyTurn(ancestors, { x: alongX.x - origin.x, y: alongX.y - origin.y })
  const y = applyTurn(ancestors, { x: alongY.x - origin.x, y: alongY.y - origin.y })
  return [x.x, y.x, x.y, y.y]
}

/**
 * The composed turn and flips inherited by `nodeId` from its ancestors (`parentId` chain),
 * outermost ancestor down to immediate parent. Returns the exact `UNTURNED` reference when every
 * ancestor is unturned so unturned roots preserve bit-identical rounding.
 */
export function ancestorTurnOf(
  nodeId: string,
  getNode: (id: string) => AncestorTurnNode | undefined,
  cache?: Map<string, AncestorTurn>
): AncestorTurn {
  let parentId = getNode(nodeId)?.parentId
  if (!parentId) return UNTURNED
  const cached = cache?.get(parentId)
  if (cached) return cached

  const chain: TurnedBox[] = []
  const chainIds: string[] = []
  const visited = new Set<string>([nodeId])
  let turn: AncestorTurn = UNTURNED
  let hitCycle = false
  // A parent cycle in bad data must stop the walk instead of looping or double-turning `nodeId`.
  while (parentId) {
    if (visited.has(parentId)) {
      hitCycle = true
      break
    }
    const cachedTurn = cache?.get(parentId)
    if (cachedTurn) {
      turn = cachedTurn
      break
    }
    visited.add(parentId)
    const parent = getNode(parentId)
    if (!parent) break
    chain.push(parent)
    chainIds.push(parentId)
    parentId = parent.parentId
  }
  for (let i = chain.length - 1; i >= 0; i--) {
    turn = childrenTurn(chain[i], turn)
    if (!hitCycle && cache) cache.set(chainIds[i], turn)
  }
  return turn
}

/**
 * Where a local point lands relative to `abs`, the unturned top-left, once the node's own turn and
 * flips and then its ancestors' turn are applied about the node's origin.
 */
export function turnedLocalPoint(node: TurnedBox, point: Vector, ancestors: AncestorTurn): Vector {
  const turned = transformLocalPoint(node, point)
  if (ancestors === UNTURNED) return turned
  const origin = transformLocalPoint(node, { x: 0, y: 0 })
  const moved = applyTurn(ancestors, { x: turned.x - origin.x, y: turned.y - origin.y })
  return { x: origin.x + moved.x, y: origin.y + moved.y }
}

/**
 * Canvas axis-aligned bounds of a local rectangle inside `node`, mapped through `node`'s own turn
 * and flips followed by `ancestors`.
 */
export function transformedLocalBounds(
  node: TurnedBox,
  local: Rect,
  abs: Vector,
  ancestors: AncestorTurn = UNTURNED
): VisualBounds {
  const points = [
    { x: local.x, y: local.y },
    { x: local.x + local.width, y: local.y },
    { x: local.x + local.width, y: local.y + local.height },
    { x: local.x, y: local.y + local.height }
  ].map((point) => turnedLocalPoint(node, point, ancestors))

  return {
    minX: abs.x + Math.min(...points.map((point) => point.x)),
    minY: abs.y + Math.min(...points.map((point) => point.y)),
    maxX: abs.x + Math.max(...points.map((point) => point.x)),
    maxY: abs.y + Math.max(...points.map((point) => point.y))
  }
}
