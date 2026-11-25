import * as v from 'valibot'

import type { ColorProfile, SceneGraph, SceneNode, ShadowEffect } from '@pairdraw/scene-graph'
import { diamondFillToCSS, gradientFillToCSS } from '@pairdraw/dom-css/export'
import { colorToDocumentCSS } from '@pairdraw/scene-graph/color'
import type { Color } from '@pairdraw/scene-graph/primitives'

import { defineTool, nodeIdsField, toolNumber } from '#core/tools/schema'

/**
 * A subtree as CSS-shaped lines: one line per node, lengths in px, colours in the document's
 * profile with the token that binds them in `var(--name, …)` form: hex in an sRGB document,
 * `color(display-p3 …)` in a Display P3 one. This is the read side of the CSS shorthand the
 * setters accept, so a value read here can be written back unchanged.
 */
export const DEFAULT_MAX_BYTES = 6000
export const HARD_MAX_BYTES = 20_000

const AXIS_JUSTIFY: Record<string, string> = {
  CENTER: 'center',
  MAX: 'end',
  SPACE_BETWEEN: 'space-between',
  SPACE_AROUND: 'space-around'
}

const AXIS_ITEMS: Record<string, string> = {
  CENTER: 'center',
  MAX: 'end',
  STRETCH: 'stretch',
  BASELINE: 'baseline'
}

/** A length as CSS writes it: whole px where it is whole, up to two decimals otherwise. */
function px(value: number): string {
  return `${Math.round(value * 100) / 100}px`
}

/**
 * The radius line, read the way `shape-details` reads corners: the per-corner fields while
 * `independentCorners` is set (the uniform field is stale then), four values in CSS order when
 * they differ, one otherwise. The four values write back through `set_radius`'s shorthand.
 */
function radiusOf(node: SceneNode): string | null {
  if (node.independentCorners) {
    const corners = [
      node.topLeftRadius,
      node.topRightRadius,
      node.bottomRightRadius,
      node.bottomLeftRadius
    ]
    if (corners.every((value) => value === corners[0])) {
      return corners[0] > 0 ? px(corners[0]) : null
    }
    return corners.map((value) => (value === 0 ? '0' : px(value))).join(' ')
  }
  return node.cornerRadius > 0 ? px(node.cornerRadius) : null
}

function box(value: number): string {
  return String(Math.round(value))
}

/** UTF-8 bytes without a Node Buffer, so the tool runs in the app as well as headless. */
function utf8Length(text: string): number {
  let bytes = 0
  for (let index = 0; index < text.length; index++) {
    const code = text.charCodeAt(index)
    if (code < 0x80) bytes += 1
    else if (code < 0x800) bytes += 2
    else if (code < 0xd800 || code >= 0xe000) bytes += 3
    else bytes += 4
  }
  return bytes
}

function boundName(graph: SceneGraph, node: SceneNode, field: string): string | null {
  const variableId = node.boundVariables[field]
  if (!variableId) return null
  return graph.variables.get(variableId)?.name ?? null
}

/**
 * A stored colour as the shorthand writes it: `#RRGGBB` in an sRGB document, `color(display-p3 …)`
 * in a Display P3 one, where hex would name a different colour, and `rgba()` or `color(… / a)` when
 * the paint is translucent. What paints is the colour's alpha times the paint's `opacity`, so both
 * are folded into the shorthand; the setters store that product the same way.
 */
function cssColor(color: Color, opacity: number, profile: ColorProfile): string {
  return colorToDocumentCSS({ ...color, a: color.a * opacity }, profile)
}

/** A solid paint's colour and opacity, which the shorthand folds into one colour. */
interface SolidFill {
  color: Color
  opacity: number
}

/** The first visible solid fill and its index, which a text colour or a background can name. */
function solidFill(node: SceneNode): { index: number; fill: SolidFill } | null {
  const index = node.fills.findIndex((candidate) => candidate.type === 'SOLID' && candidate.visible)
  const fill = index === -1 ? undefined : node.fills[index]
  return fill && fill.type === 'SOLID' ? { index, fill } : null
}

/** A colour in the document's profile, or `var(--token, …)` when a variable paints it. */
function paintOf(node: SceneNode, graph: SceneGraph, field: string, paint: string): string {
  const name = boundName(graph, node, field)
  return name ? `var(--${name}, ${paint})` : paint
}

function background(node: SceneNode, graph: SceneGraph): string | null {
  const solid = solidFill(node)
  if (solid) {
    const paint = cssColor(solid.fill.color, solid.fill.opacity, graph.documentColorSpace)
    return paintOf(node, graph, `fills/${solid.index}/color`, paint)
  }
  const otherIndex = node.fills.findIndex((candidate) => candidate.visible)
  const other = otherIndex === -1 ? undefined : node.fills[otherIndex]
  if (!other) return null
  switch (other.type) {
    case 'GRADIENT_DIAMOND':
      // CSS has no diamond; the Pairdraw spelling carries the same stops so set_fill can close the
      // round trip instead of losing them behind a word.
      return diamondFillToCSS(other, graph.documentColorSpace) ?? 'gradient'
    case 'GRADIENT_LINEAR':
    case 'GRADIENT_RADIAL':
    case 'GRADIENT_ANGULAR':
      return (
        gradientFillToCSS(other, node.width, node.height, graph.documentColorSpace) ?? 'gradient'
      )
    case 'IMAGE':
      return `image(${other.imageScaleMode ?? 'FILL'})`
    default:
      // A paint CSS has neither a gradient nor an image for keeps the image word, as §3.3's table
      // says, rather than claiming a gradient it would not draw.
      return 'image'
  }
}

function border(node: SceneNode, graph: SceneGraph): string | null {
  const index = node.strokes.findIndex((candidate) => candidate.visible)
  const stroke = index === -1 ? undefined : node.strokes[index]
  if (!stroke) return null
  const paint = cssColor(stroke.color, stroke.opacity, graph.documentColorSpace)
  return `${px(stroke.weight)} ${paintOf(node, graph, `strokes/${index}/color`, paint)}`
}

/** Padding in CSS order, compressed to the fewest values that say the same thing. */
function padding(node: SceneNode): string | null {
  const top = node.paddingTop
  const right = node.paddingRight
  const bottom = node.paddingBottom
  const left = node.paddingLeft
  if (top === 0 && right === 0 && bottom === 0 && left === 0) return null
  if (top === right && right === bottom && bottom === left) return px(top)
  if (top === bottom && right === left) return `${px(top)} ${px(right)}`
  return `${px(top)} ${px(right)} ${px(bottom)} ${px(left)}`
}

function shadowOf(prefix: string, effect: ShadowEffect, profile: ColorProfile): string {
  // A shadow's colour carries its whole alpha; the effect has no separate opacity.
  return `${prefix}:${px(effect.offset.x)} ${px(effect.offset.y)} ${px(effect.radius)} ${cssColor(effect.color, 1, profile)}`
}

function effects(node: SceneNode, profile: ColorProfile): string[] {
  const out: string[] = []
  for (const effect of node.effects) {
    if (!effect.visible) continue
    if (effect.type === 'DROP_SHADOW') out.push(shadowOf('shadow', effect, profile))
    else if (effect.type === 'INNER_SHADOW') out.push(shadowOf('inner-shadow', effect, profile))
    else if (effect.type === 'LAYER_BLUR' || effect.type === 'FOREGROUND_BLUR')
      out.push(`blur:${px(effect.radius)}`)
    else out.push('backdrop-blur')
  }
  return out
}

function layoutDecls(node: SceneNode): string[] {
  if (node.layoutMode === 'NONE') return []
  const out = [node.layoutMode === 'HORIZONTAL' ? 'flex:row' : 'flex:column']
  if (node.itemSpacing > 0) {
    out.push(
      node.layoutWrap === 'WRAP' && node.counterAxisSpacing > 0
        ? `gap:${px(node.itemSpacing)} ${px(node.counterAxisSpacing)}`
        : `gap:${px(node.itemSpacing)}`
    )
  }
  const paddingValue = padding(node)
  if (paddingValue) out.push(`padding:${paddingValue}`)
  const justify = AXIS_JUSTIFY[node.primaryAxisAlign]
  if (justify) out.push(`justify:${justify}`)
  const items = AXIS_ITEMS[node.counterAxisAlign]
  if (items) out.push(`items:${items}`)
  if (node.layoutWrap === 'WRAP') out.push('wrap')
  if (node.primaryAxisSizing === 'HUG') out.push('hug:main')
  if (node.counterAxisSizing === 'HUG') out.push('hug:cross')
  return out
}

function boxDecls(node: SceneNode, graph: SceneGraph): string[] {
  const out: string[] = []
  if (node.layoutAlignSelf === 'STRETCH') out.push('stretch')
  if (node.layoutGrow > 0) out.push(`grow:${Math.round(node.layoutGrow * 100) / 100}`)
  const bg = background(node, graph)
  if (bg) out.push(`bg:${bg}`)
  const stroke = border(node, graph)
  if (stroke) out.push(`border:${stroke}`)
  const radius = radiusOf(node)
  if (radius) out.push(`radius:${radius}`)
  if (node.minWidth !== null) out.push(`min-w:${px(node.minWidth)}`)
  if (node.maxWidth !== null) out.push(`max-w:${px(node.maxWidth)}`)
  if (node.minHeight !== null) out.push(`min-h:${px(node.minHeight)}`)
  if (node.maxHeight !== null) out.push(`max-h:${px(node.maxHeight)}`)
  out.push(...effects(node, graph.documentColorSpace))
  if (node.opacity !== 1) out.push(`opacity:${Math.round(node.opacity * 100) / 100}`)
  if (node.clipsContent) out.push('clip')
  return out
}

function lineHeightOf(node: SceneNode): string {
  const lineHeight = node.lineHeight
  if (!lineHeight) return 'auto'
  return lineHeight.unit === 'PERCENT'
    ? `${Math.round(lineHeight.value * 100) / 100}%`
    : px(lineHeight.value)
}

function textDecls(node: SceneNode, graph: SceneGraph): string[] {
  const out = [
    `font:${node.fontWeight} ${px(node.fontSize)}/${lineHeightOf(node)} ${node.fontFamily}`
  ]
  // `color:` takes a colour; a gradient or an image fill is not one, and no setter writes a text
  // paint, so text with such a fill prints no colour line at all.
  const bg = background(node, graph)
  if (bg && solidFill(node)) out.push(`color:${bg}`)
  if (node.textAlignHorizontal !== 'LEFT') {
    out.push(`text-align:${node.textAlignHorizontal.toLowerCase()}`)
  }
  if (node.maxLines !== null && node.maxLines > 0) out.push(`max-lines:${node.maxLines}`)
  if (node.textAutoResize === 'NONE') out.push('fixed')
  return out
}

function lineOf(node: SceneNode, graph: SceneGraph): string {
  const decls =
    node.type === 'TEXT' ? textDecls(node, graph) : [...layoutDecls(node), ...boxDecls(node, graph)]
  const label =
    node.type === 'TEXT'
      ? `"${node.text.slice(0, 40).replaceAll('\\', '\\\\').replaceAll('"', '\\"').replaceAll('\n', '\\n')}"`
      : node.name
  const body = decls.length > 0 ? ` {${decls.join(';')}}` : ''
  return `${label}#${node.id} ${box(node.width)}×${box(node.height)}${body}`
}

interface Budget {
  bytes: number
  limit: number
  truncated: boolean
}

/** What a cut-off walk left out, counted through the same visible-node rule as the lines. */
function countVisible(graph: SceneGraph, nodeId: string): number {
  const node = graph.getNode(nodeId)
  if (!node || !node.visible) return 0
  let count = 1
  for (const childId of node.childIds) count += countVisible(graph, childId)
  return count
}

function truncationTail(omitted: number): string {
  return `… +${omitted} node${omitted === 1 ? '' : 's'} (raise max_bytes or narrow with depth)`
}

/**
 * Depth-first lines until the budget is spent. A line that does not fit ends the walk; the kept
 * lines never exceed the limit on their own, so the reply can always stay within `max_bytes`.
 */
function collect(
  graph: SceneGraph,
  nodeId: string,
  depth: number,
  indent: string,
  lines: string[],
  budget: Budget
): void {
  const node = graph.getNode(nodeId)
  if (!node || !node.visible) return
  if (budget.truncated) return
  const line = `${indent}${lineOf(node, graph)}`
  const fits = budget.bytes + utf8Length(line) + 1 <= budget.limit
  if (!fits) {
    budget.truncated = true
    return
  }
  budget.bytes += utf8Length(line) + 1
  lines.push(line)
  if (depth > 0) {
    for (const childId of node.childIds) {
      collect(graph, childId, depth - 1, `${indent}  `, lines, budget)
    }
  }
}

/**
 * A subtree within `maxBytes`. The truncation tail is charged to the same budget: trailing lines
 * give way first, then the tail is left out when only the kept lines fit. A block whose first line
 * does not fit returns no CSS at all; the reply's `truncated`/`omitted` fields report the cut.
 */
function blockFor(
  graph: SceneGraph,
  nodeId: string,
  depth: number,
  maxBytes: number
): { css: string; truncated?: true; omitted?: number } {
  const lines: string[] = []
  const budget: Budget = { bytes: 0, limit: maxBytes, truncated: false }
  collect(graph, nodeId, depth, '', lines, budget)
  if (!budget.truncated) return { css: lines.join('\n') }
  // Every visible node either has a line or is left out, so the omitted count follows from the
  // node total. Each dropped line's byte count includes the newline collect charged for it.
  let omitted = countVisible(graph, nodeId) - lines.length
  while (
    lines.length > 1 &&
    budget.bytes + 1 + utf8Length(truncationTail(omitted)) > budget.limit
  ) {
    const last = lines.pop()
    if (last === undefined) break
    budget.bytes -= utf8Length(last) + 1
    omitted = countVisible(graph, nodeId) - lines.length
  }
  if (lines.length === 0) {
    return { css: '', truncated: true, omitted: countVisible(graph, nodeId) }
  }
  const head = lines.join('\n')
  if (budget.bytes + 1 + utf8Length(truncationTail(omitted)) > budget.limit) {
    return { css: head, truncated: true, omitted }
  }
  return { css: `${head}\n${truncationTail(omitted)}`, truncated: true, omitted }
}

export const getCSS = defineTool({
  name: 'get_css',
  description:
    'Read a node subtree as compact CSS-like lines: `Name#id W×H {flex:row;gap:12px;padding:16px 24px;bg:var(--color/brand, #4F46E5);radius:8px}`. ' +
    'Lengths are px; short names: flex (implies display:flex), gap, padding, justify, items, wrap, hug, stretch, grow, bg, border, radius, min/max-w/h, shadow, blur, opacity, clip; text: `font:600 14px/20px Inter`, color, text-align, max-lines. ' +
    "Colours follow the document's profile, as get_jsx writes them: `#RRGGBB` in an sRGB document, `color(display-p3 r g b)` in a Display P3 one, and either inside the `var()` fallback. " +
    'Use it for geometry and style; describe gives roles and design issues. The setters accept the same shorthand (padding/gap/radius strings, `var(--token)` colours).',
  execution: { kind: 'sync', mutation: 'none' },
  input: v.strictObject({
    id: v.optional(v.pipe(v.string(), v.description('Node ID (single node)'))),
    ids: nodeIdsField('Node IDs (several nodes in one call)'),
    depth: v.optional(
      toolNumber(
        v.pipe(
          v.number(),
          v.description('Child levels to include (default: as many as the budget holds)')
        )
      )
    ),
    max_bytes: v.optional(
      toolNumber(
        v.pipe(v.number(), v.description('Byte budget for the reply (default 6000, max 20000)'))
      )
    )
  }),
  execute: (figma, args) => {
    const maxBytes = Math.min(args.max_bytes ?? DEFAULT_MAX_BYTES, HARD_MAX_BYTES)
    const depth = args.depth ?? 100

    if (args.ids && Array.isArray(args.ids)) {
      const blocks: string[] = []
      let omitted = 0
      let truncated = false
      let used = 0
      for (const nodeId of args.ids) {
        if (!figma.graph.getNode(nodeId)) return { error: `Node "${nodeId}" not found` }
        const separator = blocks.length === 0 ? 0 : 1
        const block = blockFor(figma.graph, nodeId, depth, maxBytes - used - separator)
        if (block.css === '') {
          omitted += block.omitted ?? 0
          truncated = truncated || block.truncated === true
          continue
        }
        blocks.push(block.css)
        used += utf8Length(block.css) + separator
        omitted += block.omitted ?? 0
        truncated = truncated || block.truncated === true
      }
      const css = blocks.join('\n')
      if (!truncated) return { ids: args.ids, css }
      return { ids: args.ids, css, truncated: true, omitted }
    }

    if (!args.id) return { error: 'Provide id (string) or ids (string[])' }
    if (!figma.graph.getNode(args.id)) return { error: `Node "${args.id}" not found` }
    const block = blockFor(figma.graph, args.id, depth, maxBytes)
    return { id: args.id, ...block }
  }
})
