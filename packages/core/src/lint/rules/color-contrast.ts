import { clipPolygon } from '@pairdraw/scene-graph/clipping'
import { colorToHex, compositeOver, contrastRatio } from '@pairdraw/scene-graph/color'
import { BLACK, TRANSPARENT, WHITE } from '@pairdraw/scene-graph/constants'
import { degToRad, rotatedCorners, rotatePoint } from '@pairdraw/scene-graph/geometry'
import type { Color, Vector } from '@pairdraw/scene-graph/primitives'

import { defineRule } from '#core/lint/rule'
import type { LintNode, RuleContext } from '#core/lint/types'

/** WCAG AA: 4.5:1 for text, 3:1 for large text, which is 24px, or 18.66px when bold. */
const MIN_CONTRAST = 4.5
const MIN_LARGE_CONTRAST = 3
const LARGE_TEXT_PX = 24
const LARGE_BOLD_TEXT_PX = 18.66
const BOLD_WEIGHT = 700

function minContrast(style: { fontSize: number; fontWeight: number }): number {
  const large =
    style.fontSize >= LARGE_TEXT_PX ||
    (style.fontSize >= LARGE_BOLD_TEXT_PX && style.fontWeight >= BOLD_WEIGHT)
  return large ? MIN_LARGE_CONTRAST : MIN_CONTRAST
}

/** The strictest threshold any stretch of the text needs. */
function requiredContrast(node: {
  fontSize: number
  textStyles?: { fontSize: number; fontWeight: number }[]
}): number {
  const styles = node.textStyles ?? [{ fontSize: node.fontSize, fontWeight: 0 }]
  return Math.max(...styles.map(minContrast))
}

type SolidPaint = LintNode['fills'][number] & {
  color: NonNullable<LintNode['fills'][number]['color']>
}

function isSolidPaint(fill: LintNode['fills'][number]): fill is SolidPaint {
  return fill.type === 'SOLID' && fill.visible && fill.color != null
}

function opaque(color: Pick<Color, 'r' | 'g' | 'b'>): Color {
  return { ...color, a: 1 }
}

/** Layers whose box is painted edge to edge, so their fills cover whatever their box covers. */
const BOX_TYPES = new Set(['FRAME', 'RECTANGLE', 'COMPONENT', 'COMPONENT_SET', 'INSTANCE'])

/** The corners of a layer's box in its parent's space; layers turn around their centre. */
function boxCorners(node: LintNode): Vector[] {
  const halfWidth = node.width / 2
  const halfHeight = node.height / 2
  return rotatedCorners(
    node.x + halfWidth,
    node.y + halfHeight,
    halfWidth,
    halfHeight,
    node.rotation
  )
}

/** `points` in `container`'s space, moved to its parent's space. */
function toParentSpace(points: Vector[], container: LintNode): Vector[] {
  const rad = degToRad(container.rotation)
  return points.map((point) => {
    const turned = rotatePoint(point.x, point.y, container.width / 2, container.height / 2, rad)
    return { x: turned.x + container.x, y: turned.y + container.y }
  })
}

function area(polygon: Vector[]): number {
  let twice = 0
  for (const [index, point] of polygon.entries()) {
    const next = polygon[(index + 1) % polygon.length]
    twice += point.x * next.y - next.x * point.y
  }
  return Math.abs(twice) / 2
}

/** How much of the text's quad `layer` covers: none, all of it, or part. */
function coverage(text: Vector[], layer: LintNode): 'none' | 'all' | 'part' {
  const covered = area(clipPolygon(text, boxCorners(layer)) ?? [])
  if (covered <= 0) return 'none'
  return covered >= area(text) - 1e-6 ? 'all' : 'part'
}

interface Coat {
  color: Color
  /** How much of what lies under it the coat hides: 1 for opaque. */
  alpha: number
}

/**
 * A layer's fills composited over nothing, in paint order, as the renderer draws them before
 * applying the layer's opacity; null when a gradient or image shows, since those are not
 * composited yet.
 */
function flatten(paints: LintNode['fills']): Coat | null {
  let coat: Coat = { color: { ...BLACK }, alpha: 0 }
  let unresolved = false
  for (const paint of paints) {
    if (!paint.visible || paint.opacity <= 0) continue
    if (!isSolidPaint(paint)) {
      unresolved ||= paint.type !== 'SOLID'
      continue
    }
    const paintAlpha = paint.opacity * (paint.color.a ?? 1)
    if (paintAlpha <= 0) continue
    if (paintAlpha >= 1) {
      coat = { color: opaque(paint.color), alpha: 1 }
      unresolved = false
      continue
    }
    // Over a partly covered coat the paint's share of the result is its opacity over the total.
    const alpha = paintAlpha + coat.alpha * (1 - paintAlpha)
    coat = { color: compositeOver(opaque(paint.color), coat.color, paintAlpha / alpha), alpha }
  }
  return unresolved ? null : coat
}

/** A pixel as the canvas blends it: each channel already scaled by the alpha. */
interface Pixel {
  r: number
  g: number
  b: number
  a: number
}

const CLEAR: Pixel = TRANSPARENT

function pixel(coat: Coat, opacity = 1): Pixel {
  const a = coat.alpha * opacity
  return { r: coat.color.r * a, g: coat.color.g * a, b: coat.color.b * a, a }
}

function over(top: Pixel, bottom: Pixel): Pixel {
  const shows = 1 - top.a
  return {
    r: top.r + bottom.r * shows,
    g: top.g + bottom.g * shows,
    b: top.b + bottom.b * shows,
    a: top.a + bottom.a * shows
  }
}

function fade(layer: Pixel, opacity: number): Pixel {
  return { r: layer.r * opacity, g: layer.g * opacity, b: layer.b * opacity, a: layer.a * opacity }
}

function toColor(opaquePixel: Pixel): Color {
  return { r: opaquePixel.r, g: opaquePixel.g, b: opaquePixel.b, a: 1 }
}

/** The children of `parent` painted before `child`, topmost first. */
function layersBelow(parent: LintNode, child: LintNode, context: RuleContext): LintNode[] {
  const siblings = context.getChildren(parent)
  const index = siblings.findIndex((sibling) => sibling.id === child.id)
  return siblings.slice(0, Math.max(index, 0)).toReversed()
}

/**
 * What `parent` paints under `branch` where the text is: the layers painted before the branch,
 * topmost first, then the parent's own fills, down to the first opaque one. Null when a gradient
 * or image shows, or when a layer under the text covers only part of it or is not a box, since
 * the text then has more than one background.
 */
function paintedUnder(
  parent: LintNode,
  branch: LintNode,
  text: Vector[],
  context: RuleContext
): Pixel | null {
  let under = CLEAR
  for (const layer of layersBelow(parent, branch, context)) {
    if (under.a >= 1) return under
    if (!layer.visible || layer.opacity <= 0 || layer.type === 'TEXT') continue
    const paints = layer.fills.some((paint) => paint.visible && paint.opacity > 0)
    // A layer that paints nothing itself and holds no layers leaves the text as it was.
    if (!paints && layer.childIds.length === 0) continue
    const covers = coverage(text, layer)
    if (covers === 'none') continue
    if (covers === 'part' || !BOX_TYPES.has(layer.type) || layer.childIds.length > 0) return null
    const coat = flatten(layer.fills)
    if (!coat) return null
    under = over(under, pixel(coat, layer.opacity))
  }
  if (under.a >= 1) return under
  const own = flatten(parent.fills)
  return own ? over(under, pixel(own)) : null
}

/**
 * The text's pixel and the pixel of the background around it, as the canvas draws them: each
 * layer's content is composited and then faded by the layer's opacity as one, so an ancestor's
 * opacity fades the text and its background together. Translucent where nothing in the design
 * is opaque under the text; undefined when the text is not drawn or its background is not one
 * color (see `paintedUnder`).
 */
function render(
  node: LintNode,
  textPaint: Pixel,
  context: RuleContext
): { text: Pixel; backdrop: Pixel } | undefined {
  let text = textPaint
  let backdrop = CLEAR
  let quad = boxCorners(node)
  for (let branch = node; ;) {
    if (branch.opacity <= 0) return undefined
    text = fade(text, branch.opacity)
    backdrop = fade(backdrop, branch.opacity)
    const parent = context.getParent(branch)
    if (!parent) return { text, backdrop }
    // The text pixel is never less covered than the backdrop: once that is opaque, nothing under shows.
    if (backdrop.a < 1) {
      const under = paintedUnder(parent, branch, quad, context)
      if (!under) return undefined
      text = over(text, under)
      backdrop = over(backdrop, under)
    }
    quad = toParentSpace(quad, parent)
    branch = parent
  }
}

/**
 * The text and its background with `behind` showing where the design is translucent. What shows
 * there is not part of the design: the editor's page, or wherever the design ends up.
 */
function measure(drawn: { text: Pixel; backdrop: Pixel }, behind: Pixel) {
  const fg = toColor(over(drawn.text, behind))
  const bg = toColor(over(drawn.backdrop, behind))
  return { fg, bg, ratio: contrastRatio(fg, bg) }
}

export default defineRule({
  meta: {
    id: 'color-contrast',
    category: 'accessibility',
    severity: 'error',
    description: 'Text must have sufficient contrast against its background'
  },
  match: ['TEXT'],
  check(node, context) {
    // Paints under the topmost opaque solid fill are covered by it.
    const base = node.fills.findLastIndex(
      (paint) => isSolidPaint(paint) && paint.opacity * (paint.color.a ?? 1) >= 1
    )
    const visible = node.fills.slice(Math.max(base, 0))
    // Gradients and images are not composited yet, so a stack showing one has no single color.
    if (visible.some((paint) => paint.visible && paint.type !== 'SOLID' && paint.opacity > 0))
      return
    const textCoat = flatten(visible)
    if (!textCoat || textCoat.alpha <= 0) return
    const drawn = render(node, pixel(textCoat), context)
    if (!drawn) return
    // What shows through a see-through design is not part of it, so the text is measured over
    // black and over white and the better of the two counts: a report means it fails over both
    // extremes, though a mid-tone backdrop can still differ slightly. Over an opaque design both
    // agree.
    const overBlack = measure(drawn, BLACK)
    const overWhite = measure(drawn, WHITE)
    const { fg, bg, ratio } = overBlack.ratio >= overWhite.ratio ? overBlack : overWhite
    const minRatio = requiredContrast(node)
    if (ratio < minRatio)
      context.report({
        node,
        message: `Contrast ratio ${ratio.toFixed(2)}:1 is below WCAG AA`,
        suggest: 'Increase contrast between text and background',
        data: {
          ratio: Math.floor(ratio * 100) / 100,
          minRatio,
          foreground: colorToHex(fg),
          background: colorToHex(bg)
        }
      })
  }
})
