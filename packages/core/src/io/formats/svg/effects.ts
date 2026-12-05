import type { Effect, SceneGraph, SceneNode, ShaderEffect } from '@pairdraw/scene-graph'
import { getWorldMatrix } from '@pairdraw/scene-graph/coordinate'
import {
  computeDescendantVisualBounds,
  effectOverflow,
  type VisualBounds
} from '@pairdraw/scene-graph/geometry'
import Matrix from '@pairdraw/scene-graph/matrix'

import { nextDefId, type SVGExportContext } from './defs'
import { FilterBuilder, floodColor } from './filter'
import { noiseFilter, textureFilter } from './grain'
import { svg, type SVGNode } from './node'
import { round } from './paths'

/** The effects SVG can draw, which have no shader source. */
type DrawnEffect = Exclude<Effect, ShaderEffect>

/**
 * Drawn bounds of `node` and its descendants in `node`'s own unturned local coordinate space,
 * before `node`'s own effects are applied.
 */
function localContentBounds(node: SceneNode, graph: Pick<SceneGraph, 'getNode'>): VisualBounds {
  const localRoot: SceneNode = {
    ...node,
    parentId: null,
    x: 0,
    y: 0,
    rotation: 0,
    flipX: false,
    flipY: false,
    effects: []
  }
  const getNode = (id: string) => (id === node.id ? localRoot : graph.getNode(id))
  const localGraph: Pick<SceneGraph, 'getNode'> = { getNode }
  const bounds = computeDescendantVisualBounds([node.id], getNode, (id) => {
    const target = getNode(id)
    return target
      ? Matrix.mapPoint(getWorldMatrix(target, localGraph), { x: 0, y: 0 })
      : { x: 0, y: 0 }
  })
  return bounds ?? { minX: 0, minY: 0, maxX: node.width, maxY: node.height }
}

/**
 * Margin each side of a filter region needs for `effects`: directional shadow/blur overflow, plus
 * texture displacement and inner-shadow blur reach so intermediate primitives are not clipped.
 */
function effectReachPadding(effects: readonly DrawnEffect[]) {
  const casting = effects.map((effect) =>
    effect.type === 'DROP_SHADOW' ||
    effect.type === 'LAYER_BLUR' ||
    effect.type === 'FOREGROUND_BLUR'
      ? { ...effect, spread: Math.max(0, effect.spread) }
      : effect
  )
  const overflow = effectOverflow(casting)
  let extra = 0
  for (const effect of effects) {
    if (effect.type === 'NOISE') continue
    if (effect.type === 'TEXTURE' || effect.type === 'BACKGROUND_BLUR') {
      extra = Math.max(extra, effect.radius)
      continue
    }
    if (effect.type === 'INNER_SHADOW') {
      const offset = Math.max(Math.abs(effect.offset.x), Math.abs(effect.offset.y))
      extra = Math.max(extra, effect.radius + Math.max(0, effect.spread) + offset)
    }
  }
  return {
    left: Math.max(overflow.left, extra),
    right: Math.max(overflow.right, extra),
    top: Math.max(overflow.top, extra),
    bottom: Math.max(overflow.bottom, extra)
  }
}

/**
 * A filter region that holds what every visible effect and drawn pixel of `node` reaches, in
 * `node`'s own local coordinates before its transform.
 */
function filterRegion(
  node: SceneNode,
  id: string,
  effects: readonly DrawnEffect[],
  graph: Pick<SceneGraph, 'getNode'>
) {
  const content = localContentBounds(node, graph)
  const padding = effectReachPadding(effects)
  const minX = content.minX - padding.left
  const minY = content.minY - padding.top
  const maxX = content.maxX + padding.right
  const maxY = content.maxY + padding.bottom
  return {
    id,
    x: round(minX),
    y: round(minY),
    width: round(maxX - minX),
    height: round(maxY - minY),
    filterUnits: 'userSpaceOnUse',
    'color-interpolation-filters': 'sRGB'
  }
}

/**
 * The filter for a layer's visible effects, `null` when it has none SVG can draw. Shadows and
 * layer blurs come first, then a texture roughens the result and noise grains it, as Figma's SVG
 * export orders them. Shader effects cannot be drawn as filters and are left out.
 */
export function createFilterDef(
  node: SceneNode,
  ctx: SVGExportContext
): { id: string; node: SVGNode } | null {
  const visible = node.effects.filter(
    (effect): effect is DrawnEffect => effect.visible && effect.type !== 'SHADER'
  )
  if (visible.length === 0) return null

  const id = nextDefId(ctx, 'fx')
  const filter = new FilterBuilder(id, ctx)
  let shape = 'SourceGraphic'

  for (const effect of visible) {
    if (effect.type === 'DROP_SHADOW') {
      const dropped = filter.result('dropShadow')
      filter.push('feDropShadow', {
        in: shape,
        dx: round(effect.offset.x),
        dy: round(effect.offset.y),
        stdDeviation: round(effect.radius / 2),
        'flood-color': floodColor(effect.color, ctx.colorSpace, ctx.documentColorSpace),
        'flood-opacity': round(effect.color.a),
        result: dropped
      })
      shape = dropped
      continue
    }
    if (effect.type === 'INNER_SHADOW') {
      const blur = filter.result('innerBlur')
      const offset = filter.result('innerOffset')
      const inverted = filter.result('innerInverse')
      const shadow = filter.result('innerShadow')
      const composited = filter.result('innerComposited')
      filter.push('feGaussianBlur', {
        in: shape,
        stdDeviation: round(effect.radius / 2),
        result: blur
      })
      filter.push('feOffset', {
        in: blur,
        dx: round(effect.offset.x),
        dy: round(effect.offset.y),
        result: offset
      })
      filter.push('feComposite', { in: shape, in2: offset, operator: 'out', result: inverted })
      filter.push('feFlood', {
        'flood-color': floodColor(effect.color, ctx.colorSpace, ctx.documentColorSpace),
        'flood-opacity': round(effect.color.a),
        result: shadow
      })
      filter.push('feComposite', {
        in: shadow,
        in2: inverted,
        operator: 'in',
        result: `${shadow}Masked`
      })
      filter.push('feComposite', {
        in: `${shadow}Masked`,
        in2: shape,
        operator: 'over',
        result: composited
      })
      shape = composited
      continue
    }
    if (effect.type === 'TEXTURE') {
      shape = textureFilter(filter, effect, shape)
      continue
    }
    if (effect.type === 'NOISE') {
      shape = noiseFilter(filter, effect, shape)
      continue
    }
    if (effect.radius <= 0) continue
    const blurred = filter.result('layerBlur')
    filter.push('feGaussianBlur', {
      in: shape,
      stdDeviation: round(effect.radius / 2),
      result: blurred
    })
    shape = blurred
  }

  return {
    id,
    node: svg('filter', filterRegion(node, id, visible, ctx.graph), ...filter.primitives)
  }
}
