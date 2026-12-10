/**
 * Parity driver for `resolveVectorStyleOverrideFills` and `resolveGeometryPaths`
 * (`packages/fig/src/node-change/vector/geometry.ts:97,104`).
 */
import {
  resolveGeometryPaths,
  resolveVectorStyleOverrideFills
} from '../../../packages/fig/src/node-change/vector/geometry.ts'
import type { NodeChange } from '../../../packages/kiwi/src/fig/codec.ts'
import type { Fill } from '../../../packages/scene-graph/src/index.ts'

import { withVariableColors, type VariableColorTable } from './resolver.ts'

/** `resolveVectorStyleOverrideFills(source)` with variable colors looked up in `colors`. */
export function resolveVectorStyleOverrideFillsWith(
  source: Record<string, unknown>,
  colors?: VariableColorTable
): ReadonlyMap<number, unknown[]> {
  return withVariableColors(colors, () =>
    resolveVectorStyleOverrideFills(source as Pick<NodeChange, 'vectorData'>)
  )
}

/** `resolveGeometryPaths(paths, blobs, fillsByStyleId)`. */
export function resolveGeometryPathsWith(
  paths: unknown[] | undefined,
  blobs: Uint8Array[],
  fillsByStyleId?: ReadonlyMap<number, unknown[]>
): unknown[] {
  return resolveGeometryPaths(
    paths as Parameters<typeof resolveGeometryPaths>[0],
    blobs,
    fillsByStyleId as ReadonlyMap<number, Fill[]> | undefined
  )
}
