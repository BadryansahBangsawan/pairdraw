import type {
  ColorProfile,
  Effect,
  Fill,
  GradientStop,
  GradientTransform,
  SceneNode,
  ShadowEffect,
  Stroke,
  TextLength
} from '@pairdraw/scene-graph'
import { colorToDocumentCSS } from '@pairdraw/scene-graph/color'
import { blurSigma } from '@pairdraw/scene-graph/geometry'
import { gradientPoint } from '@pairdraw/scene-graph/gradient'
import type { GradientTransformRows } from '@pairdraw/scene-graph/gradient'
import type { Color, Vector } from '@pairdraw/scene-graph/primitives'

import type { DesignStyleDeclaration } from '../types'

/** A color as CSS in the document's profile, so a Display P3 color keeps its gamut. */
export function cssColor(color: Color, profile: ColorProfile = 'srgb'): string {
  return colorToDocumentCSS(color, profile)
}

export function fillToCSS(fill: Fill | undefined, profile: ColorProfile = 'srgb') {
  if (fill?.type !== 'SOLID' || !fill.visible) return undefined
  return cssColor({ ...fill.color, a: fill.opacity }, profile)
}

/** A CSS identifier: what an unquoted font family's words must each be. */
const CSS_IDENTIFIER = /^(?:--|-?[A-Za-z_\u0080-\u{10FFFF}])[\w\-\u0080-\u{10FFFF}]*$/u

/** Words a family must be quoted to mean as a name: CSS-wide keywords and generic families. */
const FONT_FAMILY_KEYWORDS = new Set([
  'inherit',
  'initial',
  'unset',
  'revert',
  'revert-layer',
  'default',
  'serif',
  'sans-serif',
  'cursive',
  'fantasy',
  'monospace',
  'system-ui',
  'emoji',
  'math',
  'fangsong',
  'ui-serif',
  'ui-sans-serif',
  'ui-monospace',
  'ui-rounded'
])

/**
 * A font family as a CSS `font-family` value. Words that are all identifiers stay unquoted, as
 * `Open Sans`; any other name is a CSS string, as `'Source Sans 3'`, since a browser drops a
 * declaration whose unquoted family has a word such as `3` that is no identifier. Single quotes
 * keep the string readable in a `style` attribute and a Tailwind class.
 */
export function fontFamilyToCSS(family: string): string {
  const words = family.split(' ')
  const plain = words.every(
    (word) => CSS_IDENTIFIER.test(word) && !FONT_FAMILY_KEYWORDS.has(word.toLowerCase())
  )
  if (plain) return family
  const escaped = family.replaceAll(/[\p{Cc}'\\]/gu, (char) => {
    if (char === '\0') return '\uFFFD'
    if (char === "'" || char === '\\') return `\\${char}`
    return `\\${char.charCodeAt(0).toString(16)} `
  })
  return `'${escaped}'`
}

/** A number CSS reads the same back: six decimals, no trailing zeros or negative zero. */
function cssNumber(value: number): string {
  const rounded = Number(value.toFixed(6))
  return String(rounded === 0 ? 0 : rounded)
}

function stopToCSS(stop: GradientStop, opacity: number, profile: ColorProfile): string {
  const color = cssColor({ ...stop.color, a: stop.color.a * opacity }, profile)
  return `${color} ${cssNumber(stop.position * 100)}%`
}

/** The unit-square point as a CSS position pair, percentages of the box's width and height. */
function positionToCSS(point: Vector): string {
  return `${cssNumber(point.x * 100)}% ${cssNumber(point.y * 100)}%`
}

/**
 * A diamond gradient as the Pairdraw spelling `get_css` reads and `set_fill` parses: CSS has no
 * diamond form, and the stops are the same colours and positions every other gradient emits.
 */
export function diamondFillToCSS(fill: Fill, profile: ColorProfile = 'srgb'): string | undefined {
  if (fill.type !== 'GRADIENT_DIAMOND' || !fill.visible) return undefined
  const stops = fill.gradientStops
  if (!stops || stops.length === 0) return undefined
  return `diamond-gradient(${stops.map((stop) => stopToCSS(stop, fill.opacity, profile)).join(', ')})`
}

/**
 * A stored gradient transform as the matrix the geometry reads. A document or tool boundary can
 * still hand over Figma's two rows of three, which would make every matrix field undefined and the
 * CSS angle NaN; both shapes are accepted here.
 */
function gradientTransformMatrix(
  transform: GradientTransform | GradientTransformRows | undefined
): GradientTransform | undefined {
  if (!transform) return undefined
  if (!Array.isArray(transform)) return transform
  const [[m00, m01, m02], [m10, m11, m12]] = transform
  return { m00, m01, m02, m10, m11, m12 }
}

/**
 * A gradient paint as the CSS gradient that draws it in a `width` × `height` box. The transform
 * maps the box's unit square onto gradient space; its inverse gives the line's ends, the
 * ellipse's centre and radii, or the sweep's start ray. Diamond gradients have no CSS spelling.
 */
export function gradientFillToCSS(
  fill: Fill,
  width: number,
  height: number,
  profile: ColorProfile = 'srgb'
): string | undefined {
  const transform = gradientTransformMatrix(fill.gradientTransform)
  const stops = fill.gradientStops
  if (!fill.visible || !transform || !stops || stops.length === 0 || width <= 0 || height <= 0) {
    return undefined
  }
  const painted = stops.map((stop) => stopToCSS(stop, fill.opacity, profile)).join(', ')
  if (fill.type === 'GRADIENT_LINEAR') {
    const start = gradientPoint(transform, { x: 0, y: 0.5 })
    const end = gradientPoint(transform, { x: 1, y: 0.5 })
    const dx = (end.x - start.x) * width
    const dy = (end.y - start.y) * height
    if (dx === 0 && dy === 0) return undefined
    // CSS angles point up at 0deg and turn clockwise; screen y grows downward.
    const degrees = (Math.atan2(dx, -dy) * 180) / Math.PI
    return `linear-gradient(${cssNumber(degrees)}deg, ${painted})`
  }
  if (fill.type !== 'GRADIENT_RADIAL' && fill.type !== 'GRADIENT_ANGULAR') return undefined
  const center = gradientPoint(transform, { x: 0.5, y: 0.5 })
  const edgeX = gradientPoint(transform, { x: 1, y: 0.5 })
  const edgeY = gradientPoint(transform, { x: 0.5, y: 1 })
  const rx = Math.hypot((edgeX.x - center.x) * width, (edgeX.y - center.y) * height)
  const ry = Math.hypot((edgeY.x - center.x) * width, (edgeY.y - center.y) * height)
  if (rx <= 0 || ry <= 0) return undefined
  const at = `at ${positionToCSS(center)}`
  if (fill.type === 'GRADIENT_RADIAL') {
    const shape =
      Math.abs(rx - ry) < 1e-6
        ? `circle ${cssNumber(rx)}px`
        : `ellipse ${cssNumber(rx)}px ${cssNumber(ry)}px`
    return `radial-gradient(${shape} ${at}, ${painted})`
  }
  const degrees =
    (Math.atan2((edgeX.y - center.y) * height, (edgeX.x - center.x) * width) * 180) / Math.PI + 90
  return `conic-gradient(from ${cssNumber(degrees)}deg ${at}, ${painted})`
}

/**
 * The paint stack as `background-image`, top layer first as CSS paints it. Solid paints stay
 * out; the bottom one becomes `background-color`, and a solid above another paint has no CSS
 * spelling here. Image paints export through the element's own source, not this list.
 */
export function gradientFillsToCSS(
  fills: Fill[],
  width: number,
  height: number,
  profile: ColorProfile = 'srgb'
): string | undefined {
  const layers: string[] = []
  for (let index = fills.length - 1; index >= 0; index--) {
    const css = gradientFillToCSS(fills[index], width, height, profile)
    if (css) layers.push(css)
  }
  return layers.length > 0 ? layers.join(', ') : undefined
}

export type BorderSide = 'top' | 'right' | 'bottom' | 'left'

/**
 * The width of each side of the border a layer's first stroke projects as, zero without one. A
 * border insets the box its absolutely positioned children are placed in, where a stroke does not.
 */
export function borderWidths(node: SceneNode): Record<BorderSide, number> {
  const stroke = node.strokes.find((item) => item.visible)
  if (!strokeColorToCSS(stroke)) return { top: 0, right: 0, bottom: 0, left: 0 }
  if (!node.independentStrokeWeights) {
    const weight = stroke?.weight ?? 0
    return { top: weight, right: weight, bottom: weight, left: weight }
  }
  return {
    top: node.borderTopWeight,
    right: node.borderRightWeight,
    bottom: node.borderBottomWeight,
    left: node.borderLeftWeight
  }
}

export function strokeColorToCSS(
  stroke: Stroke | undefined,
  profile: ColorProfile = 'srgb'
): string | undefined {
  if (!stroke?.visible) return undefined
  return cssColor({ ...stroke.color, a: stroke.opacity }, profile)
}

function px(value: number): string {
  return `${Number(value.toFixed(3))}px`
}

/**
 * A shadow as `box-shadow` writes it, or as `text-shadow` does without its spread. CSS blurs a
 * shadow by half its blur length, so the length is twice the sigma the canvas blurs it by.
 */
function shadowToCSS(effect: ShadowEffect, spread = true, profile: ColorProfile = 'srgb'): string {
  const inset = effect.type === 'INNER_SHADOW' ? 'inset ' : ''
  const parts = [
    `${inset}${px(effect.offset.x)}`,
    px(effect.offset.y),
    px(2 * blurSigma(effect.radius))
  ]
  if (spread) parts.push(px(effect.spread))
  parts.push(cssColor(effect.color, profile))
  return parts.join(' ')
}

const isShadow = (effect: Effect): effect is ShadowEffect =>
  effect.type === 'DROP_SHADOW' || effect.type === 'INNER_SHADOW'

/**
 * The blurs as the canvas draws them: the first visible layer blur as `filter`, and every
 * background blur in turn as `backdrop-filter`.
 */
const isLayerBlur = (effect: Effect): effect is ShadowEffect =>
  effect.type === 'LAYER_BLUR' || effect.type === 'FOREGROUND_BLUR'
const isBackgroundBlur = (effect: Effect): effect is ShadowEffect =>
  effect.type === 'BACKGROUND_BLUR'
const isDropShadow = (effect: Effect): effect is ShadowEffect => effect.type === 'DROP_SHADOW'

function addBlurs(style: DesignStyleDeclaration, visible: Effect[]): void {
  const layer = visible.find(isLayerBlur)
  if (layer) style.filter = `blur(${px(blurSigma(layer.radius))})`
  const backdrop = visible.filter(isBackgroundBlur)
  if (backdrop.length > 0) {
    style['backdrop-filter'] = backdrop
      .map((effect) => `blur(${px(blurSigma(effect.radius))})`)
      .join(' ')
  }
}

/**
 * Every visible shadow, in order, plus layer and background blur, blurred as the canvas draws
 * them: CSS's `blur()` takes the Gaussian sigma itself.
 */
export function effectsToCSS(
  effects: Effect[],
  profile: ColorProfile = 'srgb'
): DesignStyleDeclaration {
  const style: DesignStyleDeclaration = {}
  const visible = effects.filter((effect) => effect.visible)
  const shadows = visible.filter(isShadow)
  if (shadows.length > 0)
    style['box-shadow'] = shadows.map((effect) => shadowToCSS(effect, true, profile)).join(', ')
  addBlurs(style, visible)
  return style
}

/**
 * Text's effects: each visible drop shadow as `text-shadow`, which has no spread and shadows the
 * glyphs, and its layer and background blurs. An inner shadow has no form CSS gives text.
 */
export function textEffectsToCSS(
  effects: Effect[],
  profile: ColorProfile = 'srgb'
): DesignStyleDeclaration {
  const style: DesignStyleDeclaration = {}
  const visible = effects.filter((effect) => effect.visible)
  const shadows = visible.filter(isDropShadow)
  if (shadows.length > 0) {
    style['text-shadow'] = shadows.map((effect) => shadowToCSS(effect, false, profile)).join(', ')
  }
  addBlurs(style, visible)
  return style
}

/** A line height as CSS writes it: a percent as the unitless multiple that follows the font size. */
export function lineHeightToCSS(length: TextLength): string {
  return length.unit === 'PIXELS' ? `${length.value}px` : String(length.value / 100)
}

/** A letter spacing as CSS writes it: a percent of the font size in `em`. */
export function letterSpacingToCSS(length: TextLength): string {
  return length.unit === 'PIXELS' ? `${length.value}px` : `${length.value / 100}em`
}

/**
 * Room for the spacing CSS puts after a line's last letter. A layer fits and aligns its lines by
 * their glyphs, without that spacing, so a spaced text's box is one spacing wider than its own
 * width and a negative margin takes the spacing back: lines break and align as on the canvas, and
 * the text takes the room it does there. Browsers put the spacing on a glyph's right in either
 * direction, so the margin is on the right. `spacing` is the CSS the text's letter spacing is
 * written as, which may refer to a token.
 */
export function letterSpacingRoomCSS(
  length: TextLength,
  spacing: string,
  width: string | undefined
): DesignStyleDeclaration {
  const literal = spacing === letterSpacingToCSS(length)
  return {
    ...(width !== undefined && { width: `calc(${width} + ${spacing})` }),
    'margin-right': literal
      ? letterSpacingToCSS({ ...length, value: -length.value })
      : `calc(-1 * ${spacing})`
  }
}
