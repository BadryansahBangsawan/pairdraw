import { describe, expect, test } from 'bun:test'

import type { VectorNetwork, VectorSegment } from '@pairdraw/scene-graph'
import { vectorNetworkPaths, vectorNetworkToSVGPaths } from '@pairdraw/scene-graph/vector-network'

const ZERO = { x: 0, y: 0 }

function line(start: number, end: number): VectorSegment {
  return { start, end, tangentStart: ZERO, tangentEnd: ZERO }
}

describe('vectorNetworkToSVGPaths / vectorNetworkPaths with reversed curved segments', () => {
  test('preserves bezier control points when a region loop traverses a curved segment in reverse', () => {
    // Segment 1 is stored from V2 (100,100) -> V1 (100,0) with handles bowing right (+40 in X):
    // absolute control points are (140, 100) near V2 and (140, 0) near V1.
    // Loop [0, 1, 2] walks V0 -> V1 -> V2 -> V0, traversing segment 1 in reverse (V1 -> V2),
    // so the cubic must emit C140 0 140 100 100 100 (matching addSegmentDirected in path-helpers).
    const network: VectorNetwork = {
      vertices: [
        { x: 0, y: 0 },
        { x: 100, y: 0 },
        { x: 100, y: 100 }
      ],
      segments: [
        line(0, 1),
        {
          start: 2,
          end: 1,
          tangentStart: { x: 40, y: 0 },
          tangentEnd: { x: 40, y: 0 }
        },
        line(2, 0)
      ],
      regions: [{ windingRule: 'NONZERO', loops: [[0, 1, 2]] }]
    }

    expect(vectorNetworkToSVGPaths(network)).toEqual(['M0 0L100 0C140 0 140 100 100 100L0 0Z'])
    expect(vectorNetworkPaths(network)).toEqual([
      { windingRule: 'NONZERO', data: 'M0 0L100 0C140 0 140 100 100 100L0 0Z' }
    ])
  })

  test('preserves bezier control points when an open chain walks a curved segment in reverse', () => {
    // Segments share vertex 0 (start-to-start), as produced when joining or branching paths.
    // Segment 1 curves downward (+40 in Y) between V0 (0,0) and V1 (100,0).
    // Tracing the open chain from V1 -> V0 -> V2 walks segment 1 in reverse, so its control
    // points must stay at (100, 40) and (0, 40), not flip to y = -40.
    const network: VectorNetwork = {
      vertices: [
        { x: 0, y: 0 },
        { x: 100, y: 0 },
        { x: 0, y: 100 }
      ],
      segments: [
        line(0, 2),
        {
          start: 0,
          end: 1,
          tangentStart: { x: 0, y: 40 },
          tangentEnd: { x: 0, y: 40 }
        }
      ],
      regions: []
    }

    expect(vectorNetworkToSVGPaths(network)).toEqual(['M100 0C100 40 0 40 0 0L0 100'])
  })
})
