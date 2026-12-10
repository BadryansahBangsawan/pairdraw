/**
 * Parity driver for `ancestorTurnOf` (`packages/scene-graph/src/ancestor-turn.ts:98`):
 * wires `getNode` to a plain record lookup (`Object.hasOwn(nodes, id) ? nodes[id] : undefined`)
 * and forwards an optional `cache` map.
 */
import {
  type AncestorTurnNode,
  ancestorTurnOf
} from '../../../packages/scene-graph/src/ancestor-turn.ts'

export interface AncestorTurnNodeInput {
  type?: string
  width: number
  height: number
  rotation?: number
  flipX?: boolean
  flipY?: boolean
  parentId?: string | null
}

export type AncestorTurnTuple = readonly [number, number, number, number]

/** `ancestorTurnOf(nodeId, getNode, cache)` over a plain node map. */
export function ancestorTurnOfNodes(
  nodeId: string,
  nodes: Record<string, AncestorTurnNodeInput>,
  cache?: Map<string, AncestorTurnTuple>
): AncestorTurnTuple {
  return ancestorTurnOf(
    nodeId,
    (id) => (Object.hasOwn(nodes, id) ? (nodes[id] as AncestorTurnNode) : undefined),
    cache
  )
}
