/**
 * Parity driver for `resolveStyleOverrideFills` (`packages/fig/src/node-change/vector/geometry.ts:85`):
 * resolves variable color aliases from `colors` and resets the resolver in `finally`.
 */
import { resolveStyleOverrideFills } from '../../../../packages/fig/src/node-change/vector/geometry.ts'
import type { StyleOverride } from '../../../../packages/fig/src/node-change/vector/network.ts'

import { withVariableColors, type VariableColorTable } from '../resolver.ts'

/** `resolveStyleOverrideFills(styleOverrideTable)` with variable colors looked up in `colors`. */
export function resolveStyleOverrideFillsWith(
  styleOverrideTable?: unknown[],
  colors?: VariableColorTable
): ReadonlyMap<number, unknown[]> {
  return withVariableColors(colors, () =>
    resolveStyleOverrideFills(styleOverrideTable as StyleOverride[] | undefined)
  )
}
