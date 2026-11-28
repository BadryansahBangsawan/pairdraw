import type { Path } from 'canvaskit-wasm'

import type { SceneGraph, SceneNode, VectorNetwork } from '@pairdraw/scene-graph'
import { getNodeLocalMatrix } from '@pairdraw/scene-graph/coordinate'
import { copyEffects, copyFills, copyStrokes } from '@pairdraw/scene-graph/copy'
import { parseSVGPath } from '@pairdraw/scene-graph/parse-path'
import type { Rect, Vector } from '@pairdraw/scene-graph/primitives'
import { mergeVectorNetworks } from '@pairdraw/scene-graph/vector-network'

import {
  canContainFlattenableChildren,
  makeBooleanSourcePath,
  makeFlattenPath,
  placedPath,
  windingRuleOf
} from './boolean'
import type { SkiaRenderer } from './renderer'

/** The vector a silhouette keeps: its geometry and the topmost layer's fills, no stroke of its own. */
export type VectorGeometryProps = Pick<
  SceneNode,
  'name' | 'x' | 'y' | 'width' | 'height' | 'fills' | 'strokes' | 'vectorNetwork'
>

/** A vector a single layer flattens to, keeping that layer's whole appearance. */
export type VectorFlattenProps = VectorGeometryProps &
  Pick<
    SceneNode,
    | 'strokes'
    | 'strokeWeight'
    | 'strokeAlign'
    | 'strokeJoin'
    | 'strokeMiterLimit'
    | 'dashPattern'
    | 'effects'
    | 'opacity'
    | 'blendMode'
  >

type NodePathFactory = (
  renderer: SkiaRenderer,
  graph: SceneGraph,
  node: SceneNode
) => ReturnType<typeof makeBooleanSourcePath>

function nodesToVectorProps(
  renderer: SkiaRenderer,
  graph: SceneGraph,
  nodes: SceneNode[],
  makeNodePath: NodePathFactory
): VectorGeometryProps | null {
  const placed: Path[] = []
  try {
    for (const node of nodes) {
      const nodePath = makeNodePath(renderer, graph, node)
      if (!nodePath) return null
      placed.push(placedPath(renderer, nodePath, getNodeLocalMatrix(node)))
      nodePath.delete()
    }
    const drawn = placed.filter((path) => !path.isEmpty())
    const box = boundsOf(drawn)
    if (!box) return null
    return {
      name: 'Flatten',
      ...box,
      fills: copyFills(topmostPaintNode(nodes[0], graph).fills),
      // Several layers become their painted silhouette; the outline carries no stroke of its own.
      strokes: [],
      vectorNetwork: mergeVectorNetworks(drawn.map((path) => networkIn(renderer, path, box)))
    }
  } finally {
    for (const path of placed) path.delete()
  }
}

/**
 * The layer whose paint a silhouette keeps: the topmost visible layer, entering a container to
 * the topmost layer it draws. A container paints no area of its own, and a mask shapes what is
 * drawn rather than painting it, so it does not supply the paint either.
 */
function topmostPaintNode(node: SceneNode, graph: SceneGraph): SceneNode {
  if (!canContainFlattenableChildren(node)) return node
  for (let index = node.childIds.length - 1; index >= 0; index--) {
    const child = graph.getNode(node.childIds[index] as string)
    if (child?.visible && !child.isMask) return topmostPaintNode(child, graph)
  }
  return node
}

function boundsOf(paths: Path[]): Rect | null {
  if (paths.length === 0) return null
  const all = paths.map((path) => path.getBounds())
  const left = Math.min(...all.map((bounds) => bounds[0]))
  const top = Math.min(...all.map((bounds) => bounds[1]))
  const right = Math.max(...all.map((bounds) => bounds[2]))
  const bottom = Math.max(...all.map((bounds) => bounds[3]))
  if (right <= left || bottom <= top) return null
  return { x: left, y: top, width: right - left, height: bottom - top }
}

function networkIn(renderer: SkiaRenderer, path: Path, box: Vector): VectorNetwork {
  const moved = placedPath(renderer, path, renderer.ck.Matrix.translated(-box.x, -box.y))
  const network = parseSVGPath(moved.toSVGString(), windingRuleOf(renderer, moved))
  moved.delete()
  return network
}

/** The paint one layer keeps when it flattens: Figma turns the layer into a vector, not a silhouette. */
function appearanceOf(
  node: SceneNode
): Omit<VectorFlattenProps, 'name' | 'x' | 'y' | 'width' | 'height' | 'vectorNetwork'> {
  return {
    fills: copyFills(node.fills),
    strokes: copyStrokes(node.strokes),
    strokeWeight: node.strokeWeight,
    strokeAlign: node.strokeAlign,
    strokeJoin: node.strokeJoin,
    strokeMiterLimit: node.strokeMiterLimit,
    dashPattern: [...node.dashPattern],
    effects: copyEffects(node.effects),
    opacity: node.opacity,
    blendMode: node.blendMode
  }
}

/**
 * Flattening one layer leaves it a vector of the same appearance, as Figma's does: the shape's
 * own outline, with the layer's fills, strokes, effects, opacity and blend mode carried over.
 */
export function flattenLayerToVectorProps(
  renderer: SkiaRenderer,
  graph: SceneGraph,
  node: SceneNode
): VectorFlattenProps | null {
  const path = makeFlattenPath(renderer, node, graph)
  if (!path) return null
  const placed = placedPath(renderer, path, getNodeLocalMatrix(node))
  path.delete()
  try {
    if (placed.isEmpty()) return null
    const [left, top, right, bottom] = placed.getBounds()
    if (right <= left || bottom <= top) return null
    const box = { x: left, y: top, width: right - left, height: bottom - top }
    return {
      name: 'Flatten',
      ...box,
      ...appearanceOf(node),
      vectorNetwork: networkIn(renderer, placed, box)
    }
  } finally {
    placed.delete()
  }
}

export function flattenNodesToVectorProps(
  renderer: SkiaRenderer,
  graph: SceneGraph,
  nodes: SceneNode[]
): VectorGeometryProps | null {
  return nodesToVectorProps(renderer, graph, nodes, (r, g, node) =>
    makeBooleanSourcePath(r, node, g)
  )
}
