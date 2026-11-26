import type { ColorProfile } from '@pairdraw/scene-graph'
import {
  ellipticalGradientTransform,
  gradientTransformRows,
  linearGradientTransform
} from '@pairdraw/scene-graph/gradient'
import type { Color } from '@pairdraw/scene-graph/primitives'

import type { FigmaPaint } from '#core/figma-api/paints'

/** The gradient shapes `set_fill` can write from a CSS string. */
export type WritableGradient = FigmaPaint & { type: 'GRADIENT_LINEAR' | 'GRADIENT_DIAMOND' }

export interface GradientFillInput {
  /** `linear-gradient(<angle>deg, …)` or `diamond-gradient(…)`, as `get_css` writes it. */
  text: string
  width: number
  height: number
  profile: ColorProfile
  /** The tool's colour parser, so a stop takes the same forms every other colour input does. */
  color: (text: string) => Color | { error: string }
}

/** A comma at the top level of a stop list: colour functions carry their own commas. */
function splitStops(text: string): string[] {
  const parts: string[] = []
  let current = ''
  let depth = 0
  let quote = ''
  for (const character of text) {
    if (quote) {
      if (character === quote) quote = ''
    } else if (character === '"' || character === "'") quote = character
    else if (character === '(') depth++
    else if (character === ')') depth = Math.max(0, depth - 1)
    else if (character === ',' && depth === 0) {
      parts.push(current.trim())
      current = ''
      continue
    }
    current += character
  }
  if (current.trim()) parts.push(current.trim())
  return parts
}

interface ParsedStop {
  color: Color
  position: number | null
}

function parseStop(text: string, input: GradientFillInput): ParsedStop | { error: string } {
  const positioned = /^(.*?)\s+(-?\d+(?:\.\d+)?)%$/.exec(text)
  const colourText = (positioned?.[1] ?? text).trim()
  if (/^var\(/i.test(colourText)) {
    return {
      error: `A gradient cannot take the token "${colourText}": gradient stops have no variable binding. Pass colours for a gradient, or a token only for a solid fill.`
    }
  }
  const parsed = input.color(colourText)
  if ('error' in parsed) return parsed
  return {
    color: parsed,
    position: positioned ? Number(positioned[2]) / 100 : null
  }
}

/** CSS stop positions: the first starts at 0, the last ends at 1, gaps are spent evenly. */
function stopsWithPositions(stops: ParsedStop[]): { position: number; color: Color }[] {
  const known = stops.map((stop) => stop.position)
  if (known[0] === null) known[0] = 0
  if (known[known.length - 1] === null) known[known.length - 1] = 1
  for (let index = 0; index < known.length; index++) {
    if (known[index] !== null) continue
    let after = index + 1
    while (after < known.length && known[after] === null) after++
    const before = index - 1
    const from = known[before] ?? 0
    const to = known[after] ?? 1
    known[index] = from + ((to - from) * (index - before)) / (after - before)
  }
  return stops.map((stop, index) => ({ position: known[index] ?? 0, color: stop.color }))
}

/** The gradient a `set_fill` string names, or the reason it cannot be written. */
export function gradientFillFromCSS(
  input: GradientFillInput
): { fill: WritableGradient } | { error: string } {
  const match = /^\s*(linear-gradient|diamond-gradient)\(([\s\S]*)\)\s*$/i.exec(input.text)
  if (!match) {
    return {
      error:
        'A gradient takes linear-gradient(<angle>deg, <stop>, …) or diamond-gradient(<stop>, …); radial-gradient and conic-gradient are read-only, written with the JSX helpers radialGradient/angularGradient.'
    }
  }
  const [, name, body] = match
  const parts = splitStops(body)
  let angle = 180
  let stopTexts = parts
  if (name.toLowerCase() === 'linear-gradient') {
    const headed = /^\s*(-?\d+(?:\.\d+)?)deg\s*$/i.exec(parts[0] ?? '')
    if (!headed) {
      return { error: 'A linear-gradient starts with an angle in degrees, as get_css writes it.' }
    }
    angle = Number(headed[1])
    stopTexts = parts.slice(1)
  }
  if (stopTexts.length < 2) return { error: 'A gradient needs at least two stops.' }
  const parsed: ParsedStop[] = []
  for (const text of stopTexts) {
    const stop = parseStop(text, input)
    if ('error' in stop) return stop
    parsed.push(stop)
  }
  const gradientStops = stopsWithPositions(parsed)
  if (name.toLowerCase() === 'diamond-gradient') {
    return {
      fill: {
        type: 'GRADIENT_DIAMOND',
        visible: true,
        gradientStops,
        gradientTransform: gradientTransformRows(
          ellipticalGradientTransform({ x: 0.5, y: 0.5 }, { x: 1, y: 0.5 }, { x: 0.5, y: 1 })
        )
      }
    }
  }
  // CSS measures its angle clockwise from up, on the layer's pixels; the stored transform is a
  // unit-square one, so both the direction and the line's length go through the box.
  const radians = (angle * Math.PI) / 180
  const sin = Math.sin(radians)
  const cos = Math.cos(radians)
  const length = Math.abs(input.width * sin) + Math.abs(input.height * cos)
  const u = { x: sin / input.width, y: -cos / input.height }
  const start = { x: 0.5 - (u.x * length) / 2, y: 0.5 - (u.y * length) / 2 }
  const end = { x: 0.5 + (u.x * length) / 2, y: 0.5 + (u.y * length) / 2 }
  return {
    fill: {
      type: 'GRADIENT_LINEAR',
      visible: true,
      gradientStops,
      gradientTransform: gradientTransformRows(
        linearGradientTransform(start, end, input.width, input.height)
      )
    }
  }
}
