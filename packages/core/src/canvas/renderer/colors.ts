import type { CanvasKit, ColorSpace, ColorType, ImageInfo } from 'canvaskit-wasm'

import type { ColorProfile, Fill, SceneGraph, SceneNode, Stroke } from '@pairdraw/scene-graph'
import {
  colorToProfileCSS,
  normalizeColor,
  resolveRGBAForPreview,
  toExtendedSRGB,
  type RenderColorSpace,
  type ResolvedRenderColor
} from '@pairdraw/scene-graph/color'
import type { Color } from '@pairdraw/scene-graph/primitives'
import { isShaderSourcePaint, shaderOfPaint } from '@pairdraw/scene-graph/shaders'
import { paintBindingTarget, paintColorApplied } from '@pairdraw/scene-graph/variables'

import { boundUniformValues } from '#core/canvas/shaders/bindings'

/** Skia's color space for a document's. */
export function skColorSpace(ck: CanvasKit, space: ColorProfile): ColorSpace {
  return space === 'display-p3' ? ck.ColorSpace.DISPLAY_P3 : ck.ColorSpace.SRGB
}

/**
 * A premultiplied surface `width` by `height` in `profile`, as a document is drawn on: its colors
 * and blend modes work in its own profile there, as on the screen and in Figma's export.
 */
export function documentImageInfo(
  ck: CanvasKit,
  profile: ColorProfile,
  width: number,
  height: number,
  colorType: ColorType = ck.ColorType.RGBA_8888
): ImageInfo {
  return {
    width,
    height,
    colorType,
    alphaType: ck.AlphaType.Premul,
    colorSpace: skColorSpace(ck, profile)
  }
}

/**
 * A stored color, such as a paint's or a gradient stop's, as Skia is given it: its components, in
 * the document's profile, as extended sRGB, which Skia converts into the document's space of the
 * surfaces it draws on. The stored color is what draws, as in Figma; an OkHCL value kept for
 * editing only describes it.
 */
export function drawnColor(color: Color, graph: SceneGraph): Color {
  return toExtendedSRGB(normalizeColor(color), graph.documentColorSpace)
}

/**
 * The color a paint draws: the color it stores, or before a write or refresh records one, the
 * variable color a binding resolves to for the layer. OkHCL data kept from before the paint was
 * bound no longer describes it.
 */
function storedColor(
  node: SceneNode,
  list: 'fills' | 'strokes',
  index: number,
  graph: SceneGraph,
  fallback: Color
): Color {
  const field = `${list}/${index}/color`
  const variableId = node.boundVariables[field]
  if (variableId && !paintColorApplied(node, field)) {
    const resolved = graph.resolveColorVariableForNode(node.id, variableId)
    if (resolved) return resolved
  }
  return normalizeColor(fallback)
}

function colorInfo(
  color: Color,
  graph: SceneGraph,
  presentation: RenderColorSpace
): ResolvedRenderColor {
  const preview = resolveRGBAForPreview(color, {
    documentColorSpace: graph.documentColorSpace,
    colorSpace: presentation
  })
  return {
    ...preview,
    color: drawnColor(color, graph),
    cssColor: colorToProfileCSS(color, graph.documentColorSpace, presentation)
  }
}

export function resolveFillColorInfo(
  fill: Fill,
  fillIndex: number,
  node: SceneNode,
  graph: SceneGraph,
  presentation: RenderColorSpace
): ResolvedRenderColor {
  return colorInfo(storedColor(node, 'fills', fillIndex, graph, fill.color), graph, presentation)
}

export function resolveFillColor(
  fill: Fill,
  fillIndex: number,
  node: SceneNode,
  graph: SceneGraph
): Color {
  return drawnColor(storedColor(node, 'fills', fillIndex, graph, fill.color), graph)
}

/**
 * The fill's colour in the document's own space: the stored colour, or the variable/mode colour a
 * binding resolves to. Callers that hand it to a shader which writes into the destination's own
 * profile (the noise grain) must not use `resolveFillColor`, whose result is already extended sRGB.
 */
export function resolveFillColorInDocumentSpace(
  fill: Fill,
  fillIndex: number,
  node: SceneNode,
  graph: SceneGraph
): Color {
  return storedColor(node, 'fills', fillIndex, graph, fill.color)
}

export function resolveStrokeColorInfo(
  stroke: Stroke,
  strokeIndex: number,
  node: SceneNode,
  graph: SceneGraph,
  presentation: RenderColorSpace
): ResolvedRenderColor {
  return colorInfo(
    storedColor(node, 'strokes', strokeIndex, graph, stroke.color),
    graph,
    presentation
  )
}

export function resolveStrokeColor(
  stroke: Stroke,
  strokeIndex: number,
  node: SceneNode,
  graph: SceneGraph
): Color {
  return drawnColor(storedColor(node, 'strokes', strokeIndex, graph, stroke.color), graph)
}

function appendShaderUniformBindings(
  parts: string[] | null,
  node: SceneNode,
  graph: SceneGraph
): string[] | null {
  for (let index = 0; index < node.fills.length; index++) {
    const fill = node.fills[index]
    if (!fill.visible || fill.type !== 'IMAGE' || !fill.imageHash) continue
    const shader = shaderOfPaint(node, fill)
    if (!shader || !isShaderSourcePaint(shader) || !shader.uniformBindings) continue
    const values = boundUniformValues(shader.uniforms, shader.uniformBindings, graph, node.id)
    parts ??= []
    for (const name of Object.keys(shader.uniformBindings)) {
      parts.push(`fills/${index}/uniforms/${name}=${String(values[name])}`)
    }
  }
  return parts
}

/**
 * Fingerprint of the variable-bound paints of `node` as resolved in `graph`, or null when `node`
 * has none. Per-layer effect caches key on it so a prototype variable or mode change repaints only
 * the layers whose resolved paint changed, leaving unrelated cached pictures intact.
 */
export function boundPaintKey(node: SceneNode, graph: SceneGraph): string | null {
  let parts: string[] | null = null
  for (const field in node.boundVariables) {
    if (!Object.hasOwn(node.boundVariables, field)) continue
    const target = paintBindingTarget(field)
    if (!target) continue
    const paint = node[target.list].at(target.index)
    if (!paint?.visible) continue
    const color = storedColor(node, target.list, target.index, graph, paint.color)
    parts ??= []
    parts.push(`${field}=${color.r},${color.g},${color.b},${color.a},${paint.opacity}`)
  }
  if (node.pluginData.length > 0) {
    parts = appendShaderUniformBindings(parts, node, graph)
  }
  return parts ? parts.join(';') : null
}
