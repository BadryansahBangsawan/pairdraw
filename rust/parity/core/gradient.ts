/**
 * Parity driver for `gradientFillFromCSS` (`packages/core/src/tools/css/gradient.ts:86`):
 * passes core's real `parseToolColor` (`packages/core/src/tools/schema.ts:331`) as the color
 * callback, so the bridge sees plain `(text, width, height, profile)` arguments.
 */
import { gradientFillFromCSS } from '../../../packages/core/src/tools/css/gradient.ts'
import { parseToolColor } from '../../../packages/core/src/tools/schema.ts'

export interface GradientColor {
  r: number
  g: number
  b: number
  a: number
}

export interface GradientStop {
  position: number
  color: GradientColor
}

export interface GradientPaint {
  type: 'GRADIENT_LINEAR' | 'GRADIENT_DIAMOND'
  visible: boolean
  gradientStops: GradientStop[]
  gradientTransform: [[number, number, number], [number, number, number]]
}

/** `gradientFillFromCSS` wired to `parseToolColor` for `profile`. */
export function parseCSSGradientFill(
  text: string,
  width: number,
  height: number,
  profile: 'srgb' | 'display-p3'
): { fill: GradientPaint } | { error: string } {
  return gradientFillFromCSS({
    text,
    width,
    height,
    profile,
    color: (stopText) => parseToolColor(stopText, profile)
  })
}
