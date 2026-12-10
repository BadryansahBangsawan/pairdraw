/**
 * Parity driver for `fitIntoProfile` (`packages/scene-graph/src/color/management.ts:182`): takes
 * a plain culori color object (`mode` and its channels) and a profile name (`'srgb' | 'display-p3'`),
 * and returns `{ color, clipped }` unchanged.
 */
import type { Color as CuloriColor } from 'culori'

import { fitIntoProfile } from '../../../packages/scene-graph/src/color/management.ts'

export interface CuloriColorInput {
  mode: 'rgb' | 'p3' | 'oklch' | 'oklab' | 'lab' | 'lch' | 'hsl' | 'hwb'
  r?: number
  g?: number
  b?: number
  l?: number
  c?: number
  h?: number
  a?: number
  s?: number
  w?: number
  alpha?: number
}

export interface FitIntoProfileResult {
  color: { r: number; g: number; b: number; a: number }
  clipped: boolean
}

/** `fitIntoProfile(color, profile)` over plain JSON data. */
export function fitColorIntoProfile(
  color: CuloriColorInput,
  profile: 'srgb' | 'display-p3'
): FitIntoProfileResult {
  return fitIntoProfile(color as CuloriColor, profile)
}
