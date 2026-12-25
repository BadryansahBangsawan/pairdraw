import type { Role } from './palette'

/** A colour of a part: a role that follows the palette, or one that stays. */
export type Paint = Role | `#${string}`

/**
 * A part of a drawing in the demos. The same tree is shown in the page and written into the
 * `.fig` a visitor takes home, so it says what the layers are, in pixels of their parent.
 */
export interface DemoNode {
  kind: 'frame' | 'ellipse' | 'text' | 'heart' | 'icon'
  name: string
  x: number
  y: number
  width: number
  height: number
  fill?: Paint
  radius?: number
  clip?: boolean
  text?: string
  size?: number
  weight?: 500 | 600 | 700
  align?: 'left' | 'center'
  icon?: 'bag' | 'back'
  children?: DemoNode[]
}

export const frame = (
  name: string,
  [x, y, width, height]: [number, number, number, number],
  fill: Paint | undefined,
  radius: number,
  children: DemoNode[] = [],
  clip = false
): DemoNode => ({ kind: 'frame', name, x, y, width, height, fill, radius, children, clip })

export const text = (
  value: string,
  [x, y, width]: [number, number, number],
  size: number,
  weight: 500 | 600 | 700,
  fill: Paint,
  options: { align?: 'center'; lines?: number } = {}
): DemoNode => ({
  kind: 'text',
  name: value,
  text: value,
  x,
  y,
  width,
  height: Math.round(size * 1.22 * (options.lines ?? 1)),
  size,
  weight,
  fill,
  align: options.align
})

export const icon = (
  which: 'bag' | 'back',
  [x, y, size]: [number, number, number],
  fill: Paint
): DemoNode => ({
  kind: 'icon',
  name: which === 'bag' ? 'Bag' : 'Back',
  icon: which,
  x,
  y,
  width: size,
  height: size,
  fill
})

const COFFEE = '#6B3E22'
const FOAM = '#D9B48A'
export const DRINKS = {
  latte: [COFFEE, FOAM],
  americano: ['#3A2114', '#3A2114'],
  matcha: ['#7E9B4E', '#DCE6BE'],
  mocha: ['#4B2A1A', '#C79B74']
} as const satisfies Record<string, readonly [Paint, Paint]>
export type Drink = keyof typeof DRINKS

/** A cup seen from above: saucer, rim, coffee, and the heart in its foam. */
export function cup(x: number, y: number, size: number, drink: Drink = 'latte'): DemoNode {
  const [coffee, foam] = DRINKS[drink]
  const ring = (name: string, inset: number, fill: Paint): DemoNode => ({
    kind: 'ellipse',
    name,
    x: size * inset,
    y: size * inset,
    width: size * (1 - 2 * inset),
    height: size * (1 - 2 * inset),
    fill
  })
  return frame('Cup', [x, y, size, size], undefined, 0, [
    ring('Saucer', 0, '#E9DFCD'),
    ring('Rim', 0.14, '#FFFFFF'),
    ring('Coffee', 0.2, coffee),
    { kind: 'heart', name: 'Foam', x: 0, y: 0, width: size, height: size, fill: foam }
  ])
}

/** The heart in a square of 100, as the cup draws it. */
export const HEART =
  'M50 66C40 58 34 51 34 44C34 35 46 33 50 42C54 33 66 35 66 44C66 51 60 58 50 66Z'

/** The icons' strokes in a square of 24, from Lucide. */
export const ICONS = {
  bag: [
    'M16 10a4 4 0 0 1-8 0',
    'M3.103 6.034h17.794',
    'M3.4 5.467a2 2 0 0 0-.4 1.2V20a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6.667a2 2 0 0 0-.4-1.2l-2-2.667A2 2 0 0 0 17 2H7a2 2 0 0 0-1.6.8z'
  ],
  back: ['m12 19-7-7 7-7', 'M19 12H5']
} as const
