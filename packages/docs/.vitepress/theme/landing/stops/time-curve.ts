import type { Vector } from '@pairdraw/scene-graph/primitives'

/** The line of time above the four phones: three curves through its four knots. */
type Point = readonly [number, number]

const CURVES: readonly (readonly [Point, Point, Point, Point])[] = [
  [
    [361, 238],
    [450, 170],
    [540, 270],
    [637, 238]
  ],
  [
    [637, 238],
    [734, 206],
    [820, 190],
    [913, 236]
  ],
  [
    [913, 236],
    [1006, 282],
    [1090, 262],
    [1189, 206]
  ]
]

export const TIME_PATH = CURVES.map(
  ([a, b, c, d], index) =>
    `${index === 0 ? `M${a.join(' ')}` : ''}C${b.join(' ')} ${c.join(' ')} ${d.join(' ')}`
).join('')

export const LAST_STEP = CURVES.length

/** The point of the line at a moment from 0, the first step, to 3, the last. */
export function timePoint(moment: number): Vector {
  const at = Math.min(Math.max(moment, 0), LAST_STEP)
  const index = Math.min(Math.floor(at), LAST_STEP - 1)
  const t = at - index
  const u = 1 - t
  const [a, b, c, d] = CURVES[index]
  const axis = (i: 0 | 1): number =>
    u * u * u * a[i] + 3 * u * u * t * b[i] + 3 * u * t * t * c[i] + t * t * t * d[i]
  return { x: axis(0), y: axis(1) }
}

/** The moment whose point is above or below `x`; the line never turns back. */
export function momentAt(x: number): number {
  let low = 0
  let high = LAST_STEP
  for (let i = 0; i < 24; i++) {
    const middle = (low + high) / 2
    if (timePoint(middle).x < x) low = middle
    else high = middle
  }
  return (low + high) / 2
}
