/**
 * Parity driver for slice S2 of the Rust SceneGraph (hit testing and spatial reads): every S1
 * operation of `core.ts`, plus one operation per graph-taking export of `coordinate.ts`,
 * `geometry.ts`, `layout/draw-order.ts`, `hit-test.ts` and `hit-test/`, `snap.ts` and
 * `group-bounds.ts`. Output is `core.ts`'s, so a read-only query shows in the final state as no
 * change.
 *
 * Arguments that are layers are node ids (`id`, `ids`, ...); an id the graph lacks fails the op
 * with `InvalidOp: no node "<id>"`. Results that are layers are ids, `null` for none. Boxes are
 * `{x, y, width, height}` and matrices nine numbers, both with `codec.ts`'s number markers.
 *
 * - The `SceneGraph` members `hitTest`, `hitTestDeep`, `hitTestSelectable`, `hitTestOpenContainer`,
 *   `isOpenContainer`, `isPointInNode` and `hitTestDropTarget` keep their names and argument
 *   names; `hitTestDropTarget` takes `componentSetIds` in place of its options object.
 * - `coordinate.getAbsolutePosition` is the uncached module function, apart from the graph's
 *   cached `getAbsolutePosition` op.
 * - `fitEnclosingGroups` returns the `GroupFit` (`null` when nothing changed) and then applies
 *   `then`, a list of `"undo"` and `"redo"`, to it; it measures no boolean result. The module
 *   counter behind `groupFitCount` is reset when a script starts.
 * - Ops that may reach `polygonVertices` refuse a graph holding a polygon or star with more than
 *   `MAX_POINTS` points: `Array.from` would build that many vertices or abort the process.
 */
import { getAxisAlignedBoundsAt, getAxisAlignedBoundsInParent, getAxisAlignedWorldBounds, getAbsolutePosition, getAbsolutePositionFull, getAbsoluteRotation, getNodeLocalMatrix, getNodeRotationOrigin, getNodeWorldBounds, getParentToContainerMatrix, getParentWorldMatrix, getWorldHandles, getWorldMatrix, localTransformFromWorld } from '../../../packages/scene-graph/src/coordinate.ts'
import { computeAbsoluteBounds, computeBounds, polygonVertices } from '../../../packages/scene-graph/src/geometry.ts'
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import { fitEnclosingGroups, groupBounds, groupFitCount, redoGroupFit, resetGroupFitCount, undoGroupFit, type GroupFit } from '../../../packages/scene-graph/src/group-bounds.ts'
import { clippingMasks, hitTestDeepInRect, isPointMaskedOut, showsPaint } from '../../../packages/scene-graph/src/hit-test.ts'
import { drawnChildIds } from '../../../packages/scene-graph/src/layout/draw-order.ts'
import type { Mat3 } from '../../../packages/scene-graph/src/matrix.ts'
import type { Rect, Vector } from '../../../packages/scene-graph/src/primitives.ts'
import { computeSelectionBounds, computeSnap, spacingTargets } from '../../../packages/scene-graph/src/snap.ts'
import type { SceneNode } from '../../../packages/scene-graph/src/types.ts'
import { decode, encode, isRecord } from './core/codec.ts'
import {
  InvalidOpError,
  encodeNode,
  num,
  optionalBool,
  optionalNum,
  optionalText,
  runGraphScriptWith,
  text,
  textList,
  type ExtraOps,
  type Op
} from './core.ts'
import { canonicalNodeFields } from './types/check.ts'

/** The most points a polygon or star may have for the ops that build its vertices. */
const MAX_POINTS = 10_000

function node(graph: SceneGraph, id: string): SceneNode {
  const found = graph.getNode(id)
  if (!found) throw new InvalidOpError(`no node "${id}"`)
  return found
}

function nodes(graph: SceneGraph, op: Op, key: string): SceneNode[] {
  return textList(op, key).map((id) => node(graph, id))
}

function idOf(found: SceneNode | null | undefined): string {
  return encode(found?.id ?? found)
}

function ids(list: readonly SceneNode[]): string {
  return encode(list.map((n) => n.id))
}

function rect(op: Op, key: string): Rect {
  const value = op[key]
  if (!isRecord(value)) throw new InvalidOpError(`"${key}" must be a rect`)
  return { x: num(value, 'x'), y: num(value, 'y'), width: num(value, 'width'), height: num(value, 'height') }
}

function optionalRect(op: Op, key: string): Rect | undefined {
  return op[key] === undefined ? undefined : rect(op, key)
}

function vector(op: Op, key: string): Vector {
  const value = op[key]
  if (!isRecord(value)) throw new InvalidOpError(`"${key}" must be a point`)
  return { x: num(value, 'x'), y: num(value, 'y') }
}

function matrix(op: Op, key: string): Mat3 {
  const value = decode(op[key])
  if (!Array.isArray(value) || value.length !== 9 || !value.every((n) => typeof n === 'number'))
    throw new InvalidOpError(`"${key}" must be nine numbers`)
  // Nine numbers, checked above.
  return value as Mat3
}

function optionalTextList(op: Op, key: string): string[] | undefined {
  return op[key] === undefined ? undefined : textList(op, key)
}

/** Refuses a graph whose polygons or stars would make `polygonVertices` run away. */
function guardPointCounts(graph: SceneGraph): void {
  for (const n of graph.nodes.values()) {
    if ((n.type === 'POLYGON' || n.type === 'STAR') && n.pointCount > MAX_POINTS)
      throw new InvalidOpError('a polygon has more points than the driver allows')
  }
}

function encodeFit(fit: GroupFit | null): string {
  if (!fit) return 'null'
  const placements = (map: GroupFit['before']) =>
    `{"$map":[${[...map].map(([id, value]) => `[${encode(id)},${canonicalNodeFields(value)}]`).join(',')}]}`
  const removed = fit.removed.map(({ node: n, index }) => `{"node":${encodeNode(n)},"index":${encode(index)}}`)
  return `{"before":${placements(fit.before)},"after":${placements(fit.after)},"removed":[${removed.join(',')}]}`
}

function fitSteps(op: Op): Array<'undo' | 'redo'> {
  return textList(op, 'then').map((step) => {
    if (step !== 'undo' && step !== 'redo') throw new InvalidOpError(`unknown fit step "${step}"`)
    return step
  })
}

// eslint-disable-next-line complexity -- one case per operation
const spatialOps: ExtraOps = (name, op, run) => {
  const g = run.graph
  switch (name) {
    // SceneGraph members that forward to `hit-test.ts`
    case 'hitTest':
      guardPointCounts(g)
      return idOf(g.hitTest(num(op, 'px'), num(op, 'py'), optionalText(op, 'scopeId')))
    case 'hitTestDeep':
      guardPointCounts(g)
      return idOf(
        g.hitTestDeep(num(op, 'px'), num(op, 'py'), optionalText(op, 'scopeId'), optionalNum(op, 'pad'))
      )
    case 'hitTestSelectable':
      guardPointCounts(g)
      return idOf(
        g.hitTestSelectable(
          num(op, 'px'),
          num(op, 'py'),
          text(op, 'scopeId'),
          new Set(textList(op, 'selectedIds')),
          optionalNum(op, 'pad'),
          optionalBool(op, 'locked')
        )
      )
    case 'hitTestOpenContainer':
      guardPointCounts(g)
      return idOf(g.hitTestOpenContainer(num(op, 'px'), num(op, 'py'), text(op, 'scopeId')))
    case 'isOpenContainer':
      return encode(g.isOpenContainer(text(op, 'nodeId')))
    case 'isPointInNode':
      return encode(g.isPointInNode(text(op, 'nodeId'), num(op, 'px'), num(op, 'py')))
    case 'hitTestDropTarget': {
      const sets = optionalTextList(op, 'componentSetIds')
      return idOf(
        g.hitTestDropTarget(
          num(op, 'px'),
          num(op, 'py'),
          new Set(textList(op, 'excludeIds')),
          optionalText(op, 'scopeId'),
          sets === undefined ? {} : { componentSetIds: new Set(sets) }
        )
      )
    }
    // hit-test.ts and hit-test/ module functions
    case 'hitTestDeepInRect':
      return ids(hitTestDeepInRect(g, rect(op, 'rect'), text(op, 'scopeId')))
    case 'clippingMasks':
      return encode(clippingMasks(g, textList(op, 'childIds')).map((run) => run.map((n) => n.id)))
    case 'isPointMaskedOut': {
      guardPointCounts(g)
      const masks = op.masks === undefined ? undefined : nodes(g, op, 'masks')
      return encode(isPointMaskedOut(g, masks, num(op, 'px'), num(op, 'py')))
    }
    case 'showsPaint':
      return encode(showsPaint(node(g, text(op, 'id'))))
    case 'drawnChildIds':
      return encode(drawnChildIds(node(g, text(op, 'id'))))
    // coordinate.ts
    case 'getWorldMatrix':
      return encode(getWorldMatrix(node(g, text(op, 'id')), g))
    case 'getAxisAlignedWorldBounds':
      return encode(getAxisAlignedWorldBounds(node(g, text(op, 'id')), g))
    case 'getAxisAlignedBoundsAt':
      return encode(getAxisAlignedBoundsAt(node(g, text(op, 'id')), matrix(op, 'world')))
    case 'getParentWorldMatrix': {
      const parent = optionalText(op, 'parent')
      return encode(getParentWorldMatrix(parent === undefined ? undefined : g.getNode(parent), g))
    }
    case 'getAxisAlignedBoundsInParent':
      return encode(getAxisAlignedBoundsInParent(nodes(g, op, 'ids'), text(op, 'parentId'), g))
    case 'coordinate.getAbsolutePosition':
      return encode(getAbsolutePosition(node(g, text(op, 'id')), g))
    case 'getAbsoluteRotation':
      return encode(getAbsoluteRotation(node(g, text(op, 'id')), g))
    case 'getAbsolutePositionFull':
      return encode(getAbsolutePositionFull(node(g, text(op, 'id')), g))
    case 'getNodeRotationOrigin':
      return encode(getNodeRotationOrigin(node(g, text(op, 'id'))))
    case 'getNodeLocalMatrix': {
      const n = node(g, text(op, 'id'))
      return encode(op.position === undefined ? getNodeLocalMatrix(n) : getNodeLocalMatrix(n, vector(op, 'position')))
    }
    case 'getNodeWorldBounds':
      return encode(getNodeWorldBounds(node(g, text(op, 'id'))))
    case 'getWorldHandles':
      return encode(getWorldHandles(node(g, text(op, 'id')), g, optionalRect(op, 'localRect')))
    case 'localTransformFromWorld':
      return encode(
        localTransformFromWorld(node(g, text(op, 'id')), matrix(op, 'world'), matrix(op, 'parentWorld'))
      )
    case 'getParentToContainerMatrix':
      return encode(getParentToContainerMatrix(node(g, text(op, 'id')), g))
    // geometry.ts
    case 'computeBounds': {
      const value = op.rects
      if (!Array.isArray(value)) throw new InvalidOpError('"rects" must be a list')
      return encode(computeBounds(value.map((_, i) => rect({ ...value }, String(i)))))
    }
    case 'computeAbsoluteBounds':
      return encode(computeAbsoluteBounds(nodes(g, op, 'ids'), g))
    case 'polygonVertices':
      guardPointCounts(g)
      return encode(polygonVertices(node(g, text(op, 'id'))))
    // snap.ts
    case 'computeSnap':
      return encode(
        computeSnap(
          new Set(textList(op, 'movingIds')),
          rect(op, 'movingBounds'),
          nodes(g, op, 'ids'),
          optionalNum(op, 'threshold')
        )
      )
    case 'computeSelectionBounds':
      return encode(computeSelectionBounds(nodes(g, op, 'ids')))
    case 'spacingTargets':
      return encode(spacingTargets(new Set(textList(op, 'movingIds')), nodes(g, op, 'ids')))
    // group-bounds.ts
    case 'groupBounds':
      return encode(groupBounds(g, nodes(g, op, 'childIds'), text(op, 'parentId'), vector(op, 'origin')))
    case 'fitEnclosingGroups': {
      const steps = fitSteps(op)
      const fit = fitEnclosingGroups(g, textList(op, 'parentIds'))
      const result = encodeFit(fit)
      for (const step of steps) {
        if (!fit) break
        if (step === 'undo') undoGroupFit(g, fit)
        else redoGroupFit(g, fit)
      }
      return result
    }
    case 'groupFitCount':
      return encode(groupFitCount())
    case 'resetGroupFitCount':
      resetGroupFitCount()
      return encode(undefined)
    default:
      return undefined
  }
}

/** Runs `script` with every S1 operation and the S2 operations above, on a fresh graph. */
export function runSpatialScript(script: string): string {
  resetGroupFitCount()
  return runGraphScriptWith(script, spatialOps)
}
