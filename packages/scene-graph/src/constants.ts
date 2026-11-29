import type { Color } from './primitives'
import type {
  NoiseEffectParams,
  OverflowDirection,
  PrototypeEasingType,
  PrototypeSpring,
  ScrollBehavior,
  TextureEffectParams
} from './types'

export const BLACK: Color = { r: 0, g: 0, b: 0, a: 1 }
export const WHITE: Color = { r: 1, g: 1, b: 1, a: 1 }
export const TRANSPARENT: Color = { r: 0, g: 0, b: 0, a: 0 }
export const DEFAULT_FONT_FAMILY = 'Inter'
export const DEFAULT_STROKE_MITER_LIMIT = 4
export const DEFAULT_STROKE_WEIGHT = 1
/**
 * The hidden page a document keeps the components of libraries it uses on, which it shows
 * instances of but never edits: a component library's definitions, and a `.pen` library's.
 */
export const LIBRARY_DEFINITIONS_PAGE_NAME = 'Pairdraw library definitions'

/** The grain of a noise effect whose values are missing: none of the layer covered. */
export const UNSET_NOISE: Readonly<NoiseEffectParams> = {
  noiseType: 'MONOTONE',
  noiseSize: { x: 1, y: 1 },
  density: 0
}

/** A new noise effect's grain, as Figma's effects panel starts one: black at 25%, fully dense. */
export const DEFAULT_NOISE: Readonly<NoiseEffectParams> = {
  noiseType: 'MONOTONE',
  noiseSize: { x: 0.5, y: 0.5 },
  density: 1
}

/** The colour a new noise effect's grains start in. */
export const DEFAULT_NOISE_COLOR: Readonly<Color> = { r: 0, g: 0, b: 0, a: 0.25 }

/** A new texture effect's grain, as Figma's effects panel starts one, with a radius of 4. */
export const DEFAULT_TEXTURE: Readonly<TextureEffectParams> = {
  noiseSize: { x: 4, y: 4 },
  clipToShape: false
}

/** The grain of a texture effect whose values are missing; its radius of 0 moves nothing. */
export const UNSET_TEXTURE: Readonly<TextureEffectParams> = {
  noiseSize: { x: 1, y: 1 },
  clipToShape: true
}

/** The ways a frame's content may scroll in play, as Figma's `overflowDirection` names them. */
export const OVERFLOW_DIRECTIONS = [
  'NONE',
  'HORIZONTAL',
  'VERTICAL',
  'BOTH'
] as const satisfies readonly OverflowDirection[]

/** How a layer moves while its parent frame scrolls in play, in Figma's names. */
export const SCROLL_BEHAVIORS = [
  'SCROLLS',
  'FIXED',
  'STICKY_SCROLLS'
] as const satisfies readonly ScrollBehavior[]

/** The easings a prototype transition takes, Figma's presets, in the order its menu lists them. */
export const PROTOTYPE_EASINGS = [
  'EASE_OUT',
  'EASE_IN',
  'EASE_IN_AND_OUT',
  'LINEAR',
  'EASE_IN_BACK',
  'EASE_OUT_BACK',
  'EASE_IN_AND_OUT_BACK',
  'GENTLE',
  'QUICK',
  'BOUNCY',
  'SLOW',
  'CUSTOM_CUBIC_BEZIER',
  'CUSTOM_SPRING'
] as const satisfies readonly PrototypeEasingType[]

/** The easing a transition without one plays with, Figma's default. */
export const DEFAULT_PROTOTYPE_EASING: PrototypeEasingType = 'EASE_OUT'

/**
 * Each easing as the control points of its cubic Bézier, `[x1, y1, x2, y2]`: what a `.fig` file
 * stores as an action's `easingFunction` and CSS reads as `cubic-bezier()`.
 */
export const PROTOTYPE_EASING_CURVES: Readonly<
  Partial<Record<PrototypeEasingType, readonly [number, number, number, number]>>
> = {
  LINEAR: [0, 0, 1, 1],
  EASE_IN: [0.42, 0, 1, 1],
  EASE_OUT: [0, 0, 0.58, 1],
  EASE_IN_AND_OUT: [0.42, 0, 0.58, 1],
  // Figma does not publish the Back presets' handles. These are the standard CSS back curves;
  // a live Figma comparison is still needed.
  EASE_IN_BACK: [0.36, 0, 0.66, -0.56],
  EASE_OUT_BACK: [0.34, 1.56, 0.64, 1],
  EASE_IN_AND_OUT_BACK: [0.68, -0.6, 0.32, 1.6]
}

/**
 * The springs behind Figma's preset names. The plugin API exposes no parameters for a preset and
 * the file stores only its type, so these are chosen to match the presets' described feel; a live
 * Figma comparison is still needed.
 */
export const PROTOTYPE_SPRING_PRESETS: Readonly<
  Record<'BOUNCY' | 'GENTLE' | 'QUICK' | 'SLOW', PrototypeSpring>
> = {
  GENTLE: { mass: 1, stiffness: 100, damping: 15, initialVelocity: 0 },
  QUICK: { mass: 1, stiffness: 200, damping: 20, initialVelocity: 0 },
  BOUNCY: { mass: 1, stiffness: 300, damping: 10, initialVelocity: 0 },
  SLOW: { mass: 1, stiffness: 50, damping: 15, initialVelocity: 0 }
}
