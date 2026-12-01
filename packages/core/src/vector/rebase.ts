import type { VectorNetwork } from '@pairdraw/scene-graph'
import { transformVectorNetwork } from '@pairdraw/scene-graph/vector-network'

import { computeAccurateBounds } from '#core/vector/curve-math'

export interface RebasedVector {
  x: number
  y: number
  width: number
  height: number
  vectorNetwork: VectorNetwork
}

/**
 * A vector network moved onto its own bounds, as the plugin API's vectorNetwork setter does.
 * `empty` is the value to use when the network has no vertices; it defaults to the network itself.
 */
export function rebaseVectorNetwork(
  network: VectorNetwork,
  empty: VectorNetwork = network
): RebasedVector {
  const bounds = computeAccurateBounds(network)
  const hasGeometry = network.vertices.length > 0
  return {
    x: hasGeometry ? bounds.x : 0,
    y: hasGeometry ? bounds.y : 0,
    width: hasGeometry ? bounds.width : 0,
    height: hasGeometry ? bounds.height : 0,
    vectorNetwork: hasGeometry
      ? transformVectorNetwork([1, 0, -bounds.x, 0, 1, -bounds.y, 0, 0, 1], network)
      : empty
  }
}
