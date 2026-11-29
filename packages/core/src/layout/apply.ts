import type { Node as YogaNode } from 'yoga-layout'

import type { SceneGraph, SceneNode } from '@pairdraw/scene-graph'
import { enforcedAspectRatio } from '@pairdraw/scene-graph/layout'
import type { Vector } from '@pairdraw/scene-graph/primitives'
import { layoutConstrainedChildRect, shapeGeometryChanges } from '@pairdraw/scene-graph/resize'

import { keepsSavedFrameSize, keepsSavedLayout, usesDetachedDerivedLayout } from './derived'
import { laidOutFlowBox } from './flow-edges'
import { gridChildBox } from './grid'
import { contentInsetsSize } from './strokes'

export type ComputeLayoutFn = (graph: SceneGraph, frameId: string) => void

function preservesImportedHugCrossSize(
  graph: SceneGraph,
  frame: SceneNode,
  axis: 'width' | 'height'
): boolean {
  if (frame.source.format !== 'fig' || frame.counterAxisSizing !== 'HUG') return false
  const expectedMode = axis === 'width' ? 'VERTICAL' : 'HORIZONTAL'
  if (frame.layoutMode !== expectedMode) return false
  return graph
    .getChildren(frame.id)
    .some(
      (child) => child.layoutAlignSelf === 'STRETCH' && child.derivedLayout?.[axis] !== undefined
    )
}

type LayoutGeometry = Partial<Pick<SceneNode, 'x' | 'y' | 'width' | 'height'>>

/**
 * Writes only the geometry layout changed. Laying out a large page leaves most layers where they
 * were, and each write would notify every graph listener for nothing. A frame it resizes from
 * `before`, by default the size it has, places the layers its constraints govern; `constrained`
 * marks a write those constraints made, which places its own children in turn.
 */
function writeLayoutGeometry(
  graph: SceneGraph,
  id: string,
  geometry: LayoutGeometry,
  computeLayout: ComputeLayoutFn,
  before?: { width: number; height: number },
  constrained = false
): void {
  const node = graph.getNode(id)
  if (!node) return
  const from = before ?? { width: node.width, height: node.height }
  const changes: LayoutGeometry = {}
  for (const key of ['x', 'y', 'width', 'height'] as const) {
    const value = geometry[key]
    // A container whose size no arithmetic can use makes Yoga answer NaN for a child's place
    // (BASELINE alignment in a wrap is one); the layer stays where it was.
    if (value === undefined || !Number.isFinite(value) || value === node[key]) continue
    changes[key] = value
  }
  const resized = changes.width !== undefined || changes.height !== undefined
  const outlines = resized
    ? shapeGeometryChanges(node, changes.width ?? node.width, changes.height ?? node.height)
    : {}
  if (Object.keys(changes).length + Object.keys(outlines).length > 0) {
    graph.updateNode(id, { ...changes, ...outlines })
  }
  if (!CONSTRAINT_PARENT_TYPES.has(node.type)) return
  // Laying out what a file holds, as a page opens or its fonts arrive, resizes a frame only where
  // our layout differs from the one the file saved; its children keep the places it saved.
  if (graph.isApplyingDerivedLayout && !constrained) return
  if (from.width !== node.width || from.height !== node.height) {
    constrainChildren(graph, node, from, computeLayout)
    rememberPlacedSize(node)
  }
}

/**
 * The size each Hug frame's constrained children were last placed for by layout. Keyed by the
 * node, so a deleted frame's entry goes with it and a restored one starts afresh.
 */
const huggedSizes = new WeakMap<SceneNode, { width: number; height: number }>()

/**
 * Records a frame's size as the one its constrained children were placed for, after a rescale
 * scaled them with it: the next hug moves them from the scaled size, not twice from the old one.
 */
export function restoredHuggedSize(frame: SceneNode): void {
  if (huggedSizes.has(frame)) huggedSizes.set(frame, { width: frame.width, height: frame.height })
}

function rememberPlacedSize(frame: SceneNode): void {
  const placed = huggedSizes.get(frame)
  if (!placed) return
  placed.width = frame.width
  placed.height = frame.height
}

const CONSTRAINT_PARENT_TYPES: ReadonlySet<SceneNode['type']> = new Set([
  'FRAME',
  'COMPONENT',
  'COMPONENT_SET',
  'INSTANCE'
])

/**
 * Places the children of a frame layout resized by their constraints: every child of a frame
 * without auto layout, and those that ignore an auto layout, as Figma keeps a badge pinned to the
 * right of a Hug button while its label grows. A child it resizes places its own children, and
 * lays out again when it has auto layout.
 */
function constrainChildren(
  graph: SceneGraph,
  frame: SceneNode,
  before: { width: number; height: number },
  computeLayout: ComputeLayoutFn
): void {
  for (const child of graph.getChildren(frame.id)) {
    if (
      frame.layoutMode !== 'NONE' &&
      child.type !== 'SLICE' &&
      child.layoutPositioning !== 'ABSOLUTE'
    )
      continue
    const size = { width: child.width, height: child.height }
    writeLayoutGeometry(
      graph,
      child.id,
      layoutConstrainedChildRect(
        child,
        before,
        frame,
        child.horizontalConstraint,
        child.verticalConstraint,
        enforcedAspectRatio(child),
        child
      ),
      computeLayout,
      undefined,
      true
    )
    const resized = child.width !== size.width || child.height !== size.height
    if (resized && child.layoutMode !== 'NONE') computeLayout(graph, child.id)
  }
}

/**
 * The size a frame's constrained children move from as it hugs, or null when it hugs no axis.
 * An editor that resizes a Hug frame places its children for the size it sets, which layout then
 * hugs back, as when a parent stretches it; its children move only from the size it last hugged
 * to. An axis it does not hug keeps the size it has.
 */
function hugStart(frame: SceneNode): { width: number; height: number } | null {
  const row = frame.layoutMode === 'HORIZONTAL'
  const hugsWidth = (row ? frame.primaryAxisSizing : frame.counterAxisSizing) === 'HUG'
  const hugsHeight = (row ? frame.counterAxisSizing : frame.primaryAxisSizing) === 'HUG'
  if (!hugsWidth && !hugsHeight) {
    huggedSizes.delete(frame)
    return null
  }
  const hugged = huggedSizes.get(frame)
  return {
    width: hugsWidth && hugged ? hugged.width : frame.width,
    height: hugsHeight && hugged ? hugged.height : frame.height
  }
}

/**
 * The smallest size a layout frame holds: what Yoga computed for it, or the room its padding and
 * included inside strokes take, which Yoga's fixed size does not count. A saved frame nobody
 * edited holds exactly what Yoga computed, so opening a file never grows it.
 */
function heldFrameSize(
  frame: SceneNode,
  yogaNode: YogaNode,
  holdsSavedSize: boolean
): { width: number; height: number } {
  const insets = holdsSavedSize ? null : contentInsetsSize(frame)
  return {
    width: Math.max(yogaNode.getComputedWidth(), insets?.width ?? 0),
    height: Math.max(yogaNode.getComputedHeight(), insets?.height ?? 0)
  }
}

/** A grid's size: automatic rows take their height, and a hugged axis takes what Yoga computed. */
function applyGridFrameSize(
  graph: SceneGraph,
  frame: SceneNode,
  yogaNode: YogaNode,
  computeLayout: ComputeLayoutFn
): void {
  const updates: LayoutGeometry = {}
  const holds = keepsSavedFrameSize(graph, frame)
  const held = heldFrameSize(frame, yogaNode, holds)
  if (frame.primaryAxisSizing === 'HUG') updates.width = held.width
  else if (!holds && held.width > frame.width) updates.width = held.width
  const automaticRows = frame.gridTemplateRows.length === 0
  if (automaticRows || frame.counterAxisSizing === 'HUG') updates.height = held.height
  else if (!holds && held.height > frame.height) updates.height = held.height
  writeLayoutGeometry(graph, frame.id, updates, computeLayout)
}

/** The sizes a flex frame takes: a fixed one grows to its padding, and a hugged one hugs. */
function flexFrameSizeUpdates(
  frame: SceneNode,
  held: { width: number; height: number },
  computed: (axis: 'width' | 'height') => number,
  derived: Partial<Record<'width' | 'height', number>> | null,
  keepsSavedSize: (axis: 'width' | 'height') => boolean,
  holdsSavedSize: boolean
): LayoutGeometry {
  const primary = frame.layoutMode === 'HORIZONTAL' ? 'width' : 'height'
  const counter = primary === 'width' ? 'height' : 'width'
  const updates: LayoutGeometry = {}
  // The padding floor is an edit: a saved frame nobody touched keeps the size it has.
  if (frame.primaryAxisSizing === 'FIXED' && !holdsSavedSize && held[primary] > frame[primary]) {
    updates[primary] = held[primary]
  }
  if (frame.counterAxisSizing === 'FIXED' && !holdsSavedSize && held[counter] > frame[counter]) {
    updates[counter] = held[counter]
  }
  if (frame.primaryAxisSizing === 'HUG') {
    const floor = holdsSavedSize ? 0 : held[primary]
    updates[primary] = Math.max(derived?.[primary] ?? computed(primary), floor)
  }
  if (frame.counterAxisSizing === 'HUG') {
    const floor = holdsSavedSize ? 0 : held[counter]
    updates[counter] = Math.max(
      keepsSavedSize(counter) ? frame[counter] : (derived?.[counter] ?? computed(counter)),
      floor
    )
  }
  return updates
}

function applyFrameSize(
  graph: SceneGraph,
  frame: SceneNode,
  yogaNode: YogaNode,
  keepsSaved: boolean,
  computeLayout: ComputeLayoutFn
): void {
  if (frame.layoutMode === 'GRID') {
    applyGridFrameSize(graph, frame, yogaNode, computeLayout)
    return
  }

  const before = hugStart(frame)
  const computed = (axis: 'width' | 'height') =>
    axis === 'width' ? yogaNode.getComputedWidth() : yogaNode.getComputedHeight()
  const holds = keepsSavedFrameSize(graph, frame)
  const updates = flexFrameSizeUpdates(
    frame,
    heldFrameSize(frame, yogaNode, holds),
    computed,
    keepsSaved ? frame.derivedLayout : null,
    (axis) => keepsSaved && preservesImportedHugCrossSize(graph, frame, axis),
    holds
  )
  if (Object.keys(updates).length === 0) return
  writeLayoutGeometry(graph, frame.id, updates, computeLayout, before ?? undefined)
  if (before) huggedSizes.set(frame, { width: frame.width, height: frame.height })
}

function computedChildPosition(
  child: SceneNode,
  yogaChild: YogaNode,
  axis: 'x' | 'y',
  origin: number,
  preservesImportedGeometry: boolean,
  keepsSaved: boolean
): number {
  if (preservesImportedGeometry) return child[axis]
  const layer = gridChildBox(yogaChild) ?? yogaChild
  const computed =
    origin +
    (axis === 'x'
      ? yogaChild.getComputedLeft() + (layer === yogaChild ? 0 : layer.getComputedLeft())
      : yogaChild.getComputedTop() + (layer === yogaChild ? 0 : layer.getComputedTop()))
  if (child.type === 'INSTANCE' || !keepsSaved) return computed
  return child.derivedLayout?.[axis] ?? computed
}

function preservesStaleImportedTextSize(child: SceneNode, axis: 'width' | 'height'): boolean {
  const derivedSize = child.derivedLayout?.[axis]
  return (
    child.type === 'TEXT' &&
    child.source.format === 'fig' &&
    derivedSize !== undefined &&
    Math.abs(child[axis] - derivedSize) > 0.001
  )
}

function computedChildSize(
  child: SceneNode,
  yogaChild: YogaNode,
  axis: 'width' | 'height',
  preservesImportedFrameGeometry: boolean,
  keepsSaved: boolean
): number {
  if (
    preservesImportedFrameGeometry ||
    (keepsSaved && preservesStaleImportedTextSize(child, axis))
  ) {
    return child[axis]
  }
  const layer = gridChildBox(yogaChild) ?? yogaChild
  const computed = axis === 'width' ? layer.getComputedWidth() : layer.getComputedHeight()
  if (child.type === 'TEXT' && child.source.format === 'fig') {
    return computed > 0 ? computed : child[axis]
  }
  if (!keepsSaved) return computed
  return child.derivedLayout?.[axis] ?? computed
}

function updateChildFromYoga(
  graph: SceneGraph,
  frame: SceneNode,
  child: SceneNode,
  yogaChild: YogaNode,
  origin: Vector,
  keepsSaved: boolean,
  computeLayout: ComputeLayoutFn
): void {
  if (!child.visible || child.layoutPositioning === 'ABSOLUTE') return

  const savedFig = keepsSaved && child.source.format === 'fig'
  const preservesImportedFrameGeometry =
    savedFig && frame.source.format === 'fig' && (child.type === 'FRAME' || child.type === 'LINE')
  const preservesImportedPosition =
    preservesImportedFrameGeometry || (savedFig && Math.abs(child.rotation) > 0.001)
  writeLayoutGeometry(
    graph,
    child.id,
    {
      x: computedChildPosition(
        child,
        yogaChild,
        'x',
        origin.x,
        preservesImportedPosition,
        keepsSaved
      ),
      y: computedChildPosition(
        child,
        yogaChild,
        'y',
        origin.y,
        preservesImportedPosition,
        keepsSaved
      ),
      width: computedChildSize(
        child,
        yogaChild,
        'width',
        preservesImportedFrameGeometry,
        keepsSaved
      ),
      height: computedChildSize(
        child,
        yogaChild,
        'height',
        preservesImportedFrameGeometry,
        keepsSaved
      )
    },
    computeLayout
  )
}

function preservesImportedInstanceInternals(child: SceneNode): boolean {
  return child.type === 'INSTANCE' && child.source.format === 'fig'
}

function recomputeGridChild(
  graph: SceneGraph,
  child: SceneNode,
  computeLayout: ComputeLayoutFn
): void {
  const updated = graph.getNode(child.id)
  if (!updated || updated.layoutMode === 'NONE') return

  const savedPrimary = updated.primaryAxisSizing
  const savedCounter = updated.counterAxisSizing
  const updates: Partial<SceneNode> = {}

  if (savedPrimary === 'HUG') updates.primaryAxisSizing = 'FIXED'
  if (savedCounter === 'HUG') updates.counterAxisSizing = 'FIXED'
  if (Object.keys(updates).length > 0) graph.updateNode(child.id, updates)

  computeLayout(graph, child.id)

  const restore: Partial<SceneNode> = {}
  if (updates.primaryAxisSizing) restore.primaryAxisSizing = savedPrimary
  if (updates.counterAxisSizing) restore.counterAxisSizing = savedCounter
  if (Object.keys(restore).length > 0) graph.updateNode(child.id, restore)
}

export function applyYogaLayout(
  graph: SceneGraph,
  frame: SceneNode,
  yogaNode: YogaNode,
  computeLayout: ComputeLayoutFn
): void {
  const keepsSaved = keepsSavedLayout(graph, frame)
  applyFrameSize(graph, frame, yogaNode, keepsSaved, computeLayout)

  const children = graph.getChildren(frame.id).filter((child) => child.type !== 'SLICE')
  const box = laidOutFlowBox(yogaNode, frame)
  let yogaIndex = 0
  for (const child of children) {
    if (yogaIndex >= box.node.getChildCount()) continue
    const yogaChild = box.node.getChild(yogaIndex)
    yogaIndex++

    updateChildFromYoga(graph, frame, child, yogaChild, box.origin, keepsSaved, computeLayout)

    if (!child.visible) continue
    if (preservesImportedInstanceInternals(child)) continue

    if (usesDetachedDerivedLayout(graph, child)) {
      computeLayout(graph, child.id)
      continue
    }

    if (child.layoutMode !== 'NONE') {
      if (
        child.layoutMode === 'GRID' &&
        child.type !== 'SLICE' &&
        child.layoutPositioning !== 'ABSOLUTE'
      ) {
        computeLayout(graph, child.id)
      } else if (
        frame.layoutMode === 'GRID' &&
        child.type !== 'SLICE' &&
        child.layoutPositioning !== 'ABSOLUTE'
      ) {
        recomputeGridChild(graph, child, computeLayout)
      } else {
        applyYogaLayout(graph, child, yogaChild, computeLayout)
      }
    }
  }
}
