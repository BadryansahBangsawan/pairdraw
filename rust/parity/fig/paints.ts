/**
 * Parity driver for `convertFills` and `convertStrokes` (`packages/fig/src/node-change/paint.ts`):
 * resolves variable color aliases from a plain table `colors` and resets the module-level
 * resolver in a `finally`.
 */
import type { Paint } from '../../../packages/kiwi/src/fig/codec.ts'
import { convertFills, convertStrokes } from '../../../packages/fig/src/node-change/paint.ts'
import type { StrokeCap, StrokeJoin } from '../../../packages/scene-graph/src/index.ts'

import { withVariableColors, type VariableColorTable } from './resolver.ts'

/** `convertFills(paints)` with variable color aliases looked up in `colors`. */
export function convertFillsWith(paints?: unknown[], colors?: VariableColorTable): unknown[] {
  return withVariableColors(colors, () => convertFills(paints as Paint[] | undefined))
}

/** `convertStrokes(...)` with variable color aliases looked up in `colors`. */
export function convertStrokesWith(
  paints?: unknown[],
  weight?: number,
  align?: string,
  cap?: string,
  join?: string,
  dashPattern?: number[],
  colors?: VariableColorTable
): unknown[] {
  return withVariableColors(colors, () =>
    convertStrokes(
      paints as Paint[] | undefined,
      weight,
      align,
      cap as StrokeCap | undefined,
      join as StrokeJoin | undefined,
      dashPattern
    )
  )
}
