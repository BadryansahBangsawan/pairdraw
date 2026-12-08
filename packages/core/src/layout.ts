import {
  Direction,
  Display,
  Gutter,
  MeasureMode,
  Overflow,
  type Node as YogaNode
} from 'yoga-layout'

import { resolveNodeLayoutDirection } from '@pairdraw/scene-graph/text/direction'

import { applyYogaLayout } from './layout/apply'
import {
  asFlatLeaf,
  asLaidOutIn,
  fillKeepsSizeInHuggingParent,
  heldHugAxis,
  ownAxisSizing,
  setCrossAxisSizing,
  setMainAxisSizing
} from './layout/axis-sizing'
import { keepsSavedFrameSize, keepsSavedLayout, usesDetachedDerivedLayout } from './layout/derived'
import { applyEffectiveGeneratedTextLayout } from './layout/effective-generated-text'
import { insertFlowBox, setFlexFlow, setFlowEdges } from './layout/flow-edges'
import { buildGridTree, createGridChildNode, gridTracksForAxis } from './layout/grid'
import { sizeAutoResizingText } from './layout/text-auto-resize'
export { sizeAutoResizingText } from './layout/text-auto-resize'
export * from './layout/auto-layout-handles'
export {
  estimateTextSize,
  getTextMeasurer,
  installTextMeasurer,
  measureTextForLayout,
  setTextMeasurer,
  type TextMeasurer
} from './layout/text-measurement'
import type { LayoutSizing, SceneGraph, SceneNode } from '@pairdraw/scene-graph'
import { connectorSublayers, layoutConnector } from '@pairdraw/scene-graph/connectors'
import { enforcedAspectRatio, layoutSizing } from '@pairdraw/scene-graph/layout'

import { fitShapeWithTextFrame } from './layout/shape-with-text'
import {
  applyContentInsets,
  applyStrokeMargins,
  contentInsetsSize,
  strokeRoom
} from './layout/strokes'
import {
  autoWidthWrapWidth,
  estimateTextSize,
  getTextMeasurer,
  measureAutoWidthText,
  measureTextForLayout
} from './layout/text-measurement'
import {
  applyMinMaxConstraints,
  applyLockedAspectRatio,
  configureAbsoluteChild,
  configureNonTextLeaf,
  createYogaNode,
  freeYogaTree,
  mapAlignSelf,
  mapGridTrack,
  parentStretchedAxis
} from './layout/yoga-helpers'

export function computeLayout(graph: SceneGraph, frameId: string): void {
  graph.withLayoutMutations(() => computeLayoutInternal(graph, frameId))
}

/**
 * The deepest chain of auto-layout frames one layout pass may build. Yoga lays a tree out by
 * recursing in its WebAssembly stack, which overruns at about 150 nested frames here; that throws
 * an out-of-bounds memory error and leaves the shared Yoga instance unusable for every later
 * layout. Refusing the pass before the call keeps the editor working.
 */
const MAX_LAYOUT_DEPTH = 128

function computeLayoutInternal(graph: SceneGraph, frameId: string): void {
  const frame = graph.getNode(frameId)
  if (!frame || frame.layoutMode === 'NONE') return
  // A shape with text takes its size from its label before laying the label out in it.
  fitShapeWithTextFrame(graph, frame)

  const rootDirection = resolveComputedLayoutDirection(graph, frame)
  const yogaDirection = rootDirection === 'RTL' ? Direction.RTL : Direction.LTR
  // The tree is freed on every path, a refused pass included: Yoga's nodes are WebAssembly memory
  // the caller owns, so a throw must not leave them behind.
  let yogaRoot: YogaNode | null = null
  try {
    yogaRoot =
      frame.layoutMode === 'GRID'
        ? buildGridTree(graph, frame, rootDirection)
        : buildYogaTree(graph, frame, rootDirection)
    yogaRoot.calculateLayout(undefined, undefined, yogaDirection)
    applyYogaLayout(graph, frame, yogaRoot, computeLayoutInternal)
  } finally {
    if (yogaRoot) freeYogaTree(yogaRoot)
  }
}
function resolveComputedLayoutDirection(
  graph: SceneGraph,
  node: Pick<SceneNode, 'layoutDirection' | 'parentId'>
): 'LTR' | 'RTL' {
  const parent = node.parentId ? graph.getNode(node.parentId) : null
  const inheritedDirection = parent ? resolveComputedLayoutDirection(graph, parent) : 'LTR'
  return resolveNodeLayoutDirection(node, inheritedDirection)
}

export function computeAllLayouts(graph: SceneGraph, scopeId?: string): void {
  graph.withLayoutMutations(() => {
    const rootId = scopeId ?? graph.rootId
    const visited = new Set<string>()
    computeLayoutsBottomUp(graph, rootId, visited)
    if (applyEffectiveGeneratedTextLayout(graph, rootId)) {
      computeLayoutsBottomUp(graph, rootId, new Set())
    }
    routeUnroutedConnectors(graph, rootId)
  })
}

/**
 * Routes each connector that has no route yet, as one read from a file that saved none, once its
 * label is measured, as FigJam routes such a connector when it opens. A saved route is kept.
 */
export function routeUnroutedConnectors(graph: SceneGraph, rootId: string): void {
  for (const { node } of graph.flattenTree(rootId)) {
    if (node.type !== 'CONNECTOR') continue
    const line = connectorSublayers(graph, node)?.line
    if (!line || (line.vectorNetwork?.vertices.length ?? 0) > 0) continue
    sizeAutoResizingText(graph, node.id)
    layoutConnector(graph, node)
  }
}

/**
 * Gives content an author wrote, such as design JSX, HTML, or a `.pen` file, the sizes and
 * positions its layout implies, which the source does not store, measuring its text first.
 * Documents that store their geometry, such as `.fig` files, keep theirs and do not come here.
 */
export function layoutAuthoredNodes(graph: SceneGraph, rootIds: Iterable<string>): void {
  const roots = [...rootIds].filter((id) => graph.getNode(id))
  for (const id of roots) sizeAutoResizingText(graph, id)
  const layout = () => {
    const ancestors = new Set<string>()
    for (const id of roots) {
      computeAllLayouts(graph, id)
      let parentId = graph.getNode(id)?.parentId ?? null
      while (parentId) {
        const parent = graph.getNode(parentId)
        if (!parent) break
        if (parent.layoutMode !== 'NONE') ancestors.add(parent.id)
        parentId = parent.parentId
      }
    }
    for (const ancestorId of ancestors) computeLayout(graph, ancestorId)
  }
  layout()
  // Layout gives wrapping text its width, which its height follows.
  if (roots.map((id) => sizeAutoResizingText(graph, id, true)).some(Boolean)) layout()
  // Connectors authored with the layers they join route once those layers are in place.
  for (const id of roots) {
    for (const { node } of graph.flattenTree(id)) {
      if (node.type === 'CONNECTOR') layoutConnector(graph, node)
    }
  }
}

function computeLayoutsBottomUp(graph: SceneGraph, nodeId: string, visited: Set<string>): void {
  const node = graph.getNode(nodeId)
  if (!node || visited.has(nodeId)) return
  visited.add(nodeId)

  for (const childId of node.childIds) {
    computeLayoutsBottomUp(graph, childId, visited)
  }

  if (node.layoutMode !== 'NONE' && !preservesImportedInstanceLayout(node)) {
    computeLayout(graph, nodeId)
  }
}

function preservesImportedInstanceLayout(node: SceneNode): boolean {
  return node.type === 'INSTANCE' && node.source.format === 'fig'
}

function buildYogaTree(
  graph: SceneGraph,
  frame: SceneNode,
  inheritedDirection: 'LTR' | 'RTL'
): YogaNode {
  const root = createYogaNode()
  const direction = resolveNodeLayoutDirection(frame, inheritedDirection)
  const insets = keepsSavedFrameSize(graph, frame) ? null : contentInsetsSize(frame)
  const width = insets ? Math.max(frame.width, insets.width) : frame.width
  const height = insets ? Math.max(frame.height, insets.height) : frame.height

  if (frame.primaryAxisSizing === 'FIXED') {
    if (frame.layoutMode === 'HORIZONTAL') root.setWidth(width)
    else root.setHeight(height)
  }
  if (frame.counterAxisSizing === 'FIXED') {
    if (frame.layoutMode === 'HORIZONTAL') root.setHeight(height)
    else root.setWidth(width)
  }
  // Laid out on its own, a frame its parent stretches keeps the size the parent gave it on
  // that axis, so its content aligns within that size rather than within a hug.
  const stretchedAxis = parentStretchedAxis(graph, frame)
  if (stretchedAxis === 'width') root.setWidth(width)
  if (stretchedAxis === 'height') root.setHeight(height)
  const heldAxis = heldHugAxis(graph, frame)
  if (heldAxis === 'width') root.setWidth(width)
  if (heldAxis === 'height') root.setHeight(height)

  configureFlexContainer(root, frame, direction)

  try {
    insertFlexChildren(root, frame, graph, direction, 1)
  } catch (error) {
    // The depth check refuses a chain while the tree is half built; every node made so far hangs
    // from the root, which has no other holder.
    freeYogaTree(root)
    throw error
  }

  return root
}

function configureFlexContainer(
  yogaNode: YogaNode,
  node: SceneNode,
  direction: Exclude<SceneNode['layoutDirection'], 'AUTO'>
): void {
  yogaNode.setDirection(direction === 'RTL' ? Direction.RTL : Direction.LTR)
  setFlexFlow(yogaNode, node)
  if (node.clipsContent) yogaNode.setOverflow(Overflow.Hidden)
  applyContentInsets(yogaNode, node)

  applyMinMaxConstraints(yogaNode, node)
}

/**
 * A grid child's box in its flex parent: grow takes the free space, a fixed size is stored, and
 * an axis the grid hugs takes its tracks' size there, as configureAsGrid lays it out.
 */
function applyGridChildBox(yogaChild: YogaNode, child: SceneNode, parent: SceneNode): void {
  const isParentRow = parent.layoutMode === 'HORIZONTAL'
  const selfOverride = child.layoutAlignSelf !== 'AUTO'
  const stretchCross = selfOverride
    ? child.layoutAlignSelf === 'STRETCH'
    : parent.counterAxisAlign === 'STRETCH'
  const hugWidth = ownAxisSizing(child, 'width') === 'HUG'
  const hugHeight = ownAxisSizing(child, 'height') === 'HUG'
  if (child.layoutGrow > 0) {
    yogaChild.setFlexGrow(child.layoutGrow)
    yogaChild.setFlexShrink(1)
    yogaChild.setFlexBasis(0)
    if (stretchCross) return
    if (isParentRow) {
      if (!hugHeight) yogaChild.setHeight(child.height)
    } else if (!hugWidth) {
      yogaChild.setWidth(child.width)
    }
    return
  }
  if (isParentRow) {
    if (!hugWidth) yogaChild.setWidth(child.width)
    if (!stretchCross && !hugHeight) yogaChild.setHeight(child.height)
    return
  }
  if (child.gridTemplateRows.length > 0 && !hugHeight) yogaChild.setHeight(child.height)
  if (!stretchCross && !hugWidth) yogaChild.setWidth(child.width)
}

function configureChildAsGrid(
  yogaChild: YogaNode,
  child: SceneNode,
  parent: SceneNode,
  graph: SceneGraph,
  inheritedDirection: 'LTR' | 'RTL'
): void {
  const direction = resolveNodeLayoutDirection(child, inheritedDirection)
  yogaChild.setDisplay(Display.Grid)
  yogaChild.setDirection(direction === 'RTL' ? Direction.RTL : Direction.LTR)

  if (child.gridTemplateColumns.length > 0) {
    yogaChild.setGridTemplateColumns(gridTracksForAxis(child, 'width').map(mapGridTrack))
  }
  if (child.gridTemplateRows.length > 0) {
    yogaChild.setGridTemplateRows(gridTracksForAxis(child, 'height').map(mapGridTrack))
  }

  yogaChild.setGap(Gutter.Column, child.gridColumnGap)
  yogaChild.setGap(Gutter.Row, child.gridRowGap)

  applyContentInsets(yogaChild, child)
  applyGridChildBox(yogaChild, child, parent)

  const selfAlign = mapAlignSelf(child.layoutAlignSelf)
  if (selfAlign != null) yogaChild.setAlignSelf(selfAlign)

  applyLockedAspectRatio(yogaChild, child, parent)
  applyMinMaxConstraints(yogaChild, child)

  const grandchildren = graph.getChildren(child.id).filter((gc) => gc.type !== 'SLICE')
  for (const gc of grandchildren) {
    if (gc.layoutPositioning === 'ABSOLUTE') {
      const yogaGC = createYogaNode()
      configureAbsoluteChild(yogaGC, gc)
      yogaChild.insertChild(yogaGC, yogaChild.getChildCount())
    } else {
      const yogaGC = createGridChildNode(graph, gc)
      applyStrokeMargins(yogaGC, gc, child)
      yogaChild.insertChild(yogaGC, yogaChild.getChildCount())
    }
  }
}

function sizesFitParent(
  parent: SceneNode,
  children: readonly SceneNode[],
  sizes: Array<number | undefined>,
  axis: 'width' | 'height'
): boolean {
  if (sizes.some((size) => size === undefined)) return false
  const padding =
    (axis === 'width'
      ? parent.paddingLeft + parent.paddingRight
      : parent.paddingTop + parent.paddingBottom) + strokeRoom(parent, children, axis)
  const gap =
    parent.primaryAxisAlign === 'SPACE_BETWEEN'
      ? 0
      : parent.itemSpacing * Math.max(0, children.length - 1)
  const available = axis === 'width' ? parent.width : parent.height
  const total = sizes.reduce<number>((sum, size) => sum + (size ?? 0), padding + gap)
  return Math.abs(total - available) < 0.001
}

function derivedMainAxisFitsParent(
  graph: SceneGraph,
  parent: SceneNode,
  child: SceneNode,
  axis: 'width' | 'height'
): boolean {
  if (!keepsSavedLayout(graph, parent)) return false
  const children = graph
    .getChildren(parent.id)
    .filter(
      (candidate) =>
        candidate.visible &&
        candidate.type !== 'SLICE' &&
        candidate.layoutPositioning !== 'ABSOLUTE'
    )
  if (children.length === 0) return false

  const sizes = children.map((candidate) => candidate.derivedLayout?.[axis])
  return sizesFitParent(parent, children, sizes, axis) && child.derivedLayout?.[axis] !== undefined
}

function configureAutoLayoutChildSizing(
  yogaChild: YogaNode,
  child: SceneNode,
  parent: SceneNode,
  graph: SceneGraph,
  widthSizing: LayoutSizing,
  heightSizing: LayoutSizing
): void {
  const isParentRow = parent.layoutMode === 'HORIZONTAL'
  const fixedDerivedMainAxis = isParentRow
    ? derivedMainAxisFitsParent(graph, parent, child, 'width')
    : derivedMainAxisFitsParent(graph, parent, child, 'height')

  if (isParentRow) {
    if (fixedDerivedMainAxis) yogaChild.setWidth(child.derivedLayout?.width ?? child.width)
    else setMainAxisSizing(yogaChild, 'width', widthSizing, child.width, child.layoutGrow)
    const keepsSize = fillKeepsSizeInHuggingParent(child, parent, 'height')
    setCrossAxisSizing(yogaChild, 'height', heightSizing, child.height, keepsSize)
    return
  }

  const keepsSize = fillKeepsSizeInHuggingParent(child, parent, 'width')
  setCrossAxisSizing(yogaChild, 'width', widthSizing, child.width, keepsSize)
  if (fixedDerivedMainAxis) yogaChild.setHeight(child.derivedLayout?.height ?? child.height)
  else setMainAxisSizing(yogaChild, 'height', heightSizing, child.height, child.layoutGrow)
}

/**
 * Whether the parent's pass places this child from the size it holds: neither its content nor the
 * parent decides its size, so its own cells keep their places while the parent moves it.
 */
function placesFromSize(
  child: SceneNode,
  parent: SceneNode,
  widthSizing: LayoutSizing,
  heightSizing: LayoutSizing
): boolean {
  return (
    widthSizing === 'FIXED' &&
    heightSizing === 'FIXED' &&
    child.layoutGrow === 0 &&
    parent.counterAxisAlign !== 'BASELINE' &&
    child.layoutAlignSelf !== 'BASELINE' &&
    enforcedAspectRatio(child) === null &&
    child.minWidth === null &&
    child.maxWidth === null &&
    child.minHeight === null &&
    child.maxHeight === null
  )
}

/**
 * Refuses a chain deeper than Yoga can lay out, for the subtrees a pass places from their size and
 * does not build: the same refusal, without the Yoga nodes.
 */
function assertLayoutDepth(graph: SceneGraph, frame: SceneNode, depth: number): void {
  if (depth > MAX_LAYOUT_DEPTH) {
    throw new RangeError(
      `Layers nest more than ${MAX_LAYOUT_DEPTH} auto-layout frames deep, which the layout engine cannot lay out.`
    )
  }
  for (const child of graph.getChildren(frame.id)) {
    if (child.layoutMode === 'NONE' || !child.visible) continue
    if (child.layoutPositioning === 'ABSOLUTE') continue
    assertLayoutDepth(graph, child, depth + 1)
  }
}

function configureChildAsAutoLayout(
  yogaChild: YogaNode,
  child: SceneNode,
  parent: SceneNode,
  graph: SceneGraph,
  inheritedDirection: 'LTR' | 'RTL',
  depth: number
): void {
  if (depth > MAX_LAYOUT_DEPTH) {
    throw new RangeError(
      `Layers nest more than ${MAX_LAYOUT_DEPTH} auto-layout frames deep, which the layout engine cannot lay out.`
    )
  }
  const direction = resolveNodeLayoutDirection(child, inheritedDirection)
  const widthSizing = layoutSizing(graph, child, 'HORIZONTAL')
  const heightSizing = layoutSizing(graph, child, 'VERTICAL')

  configureAutoLayoutChildSizing(yogaChild, child, parent, graph, widthSizing, heightSizing)

  const selfAlign = mapAlignSelf(child.layoutAlignSelf)
  if (selfAlign != null) yogaChild.setAlignSelf(selfAlign)
  applyLockedAspectRatio(yogaChild, child, parent)

  if (usesDetachedDerivedLayout(graph, child)) {
    // The imported size is what the child's own hug produced, whether or not it also fills.
    const derived = child.derivedLayout
    if (ownAxisSizing(child, 'width') === 'HUG') yogaChild.setWidth(derived?.width ?? child.width)
    if (ownAxisSizing(child, 'height') === 'HUG') {
      yogaChild.setHeight(derived?.height ?? child.height)
    }
    applyMinMaxConstraints(yogaChild, child)
    return
  }

  if (placesFromSize(child, parent, widthSizing, heightSizing)) {
    assertLayoutDepth(graph, child, depth + 1)
    return
  }

  configureFlexContainer(yogaChild, child, direction)
  const heldAxis = heldHugAxis(graph, child)
  if (heldAxis === 'width' && widthSizing === 'HUG') yogaChild.setWidth(child.width)
  if (heldAxis === 'height' && heightSizing === 'HUG') yogaChild.setHeight(child.height)

  insertFlexChildren(yogaChild, child, graph, direction, depth + 1)
}

/** Puts a frame's children into its Yoga node, through the flow box a negative edge needs. */
function insertFlexChildren(
  yogaParent: YogaNode,
  parent: SceneNode,
  graph: SceneGraph,
  direction: 'LTR' | 'RTL',
  depth: number
): void {
  const box = insertFlowBox(yogaParent, parent)
  const flow: YogaNode[] = []
  for (const child of graph
    .getChildren(parent.id)
    .map((node) => asLaidOutIn(graph, node, parent))) {
    // A slice is an export region, not an auto-layout child: SliceNode does not extend
    // AutoLayoutChildrenMixin, so it takes no gap, order, or stretch.
    if (child.type === 'SLICE') continue
    const yogaChild = createYogaNode()
    // Attached before it is configured, so a child the depth check refuses still hangs from the
    // root and is freed with it rather than left in WebAssembly memory.
    box.insertChild(yogaChild, box.getChildCount())

    if (child.layoutPositioning === 'ABSOLUTE') {
      configureAbsoluteChild(yogaChild, child)
    } else if (!child.visible) {
      yogaChild.setDisplay(Display.None)
    } else {
      if (child.layoutMode === 'GRID') {
        configureChildAsGrid(yogaChild, child, parent, graph, direction)
      } else if (child.layoutMode !== 'NONE') {
        configureChildAsAutoLayout(yogaChild, child, parent, graph, direction, depth)
      } else {
        configureChildAsLeaf(yogaChild, child, parent, graph)
      }
      flow.push(yogaChild)
    }
    applyStrokeMargins(yogaChild, child, parent)
  }
  setFlowEdges(yogaParent, box, parent, flow, direction)
}

function derivedGrowingLeafFitsParent(
  graph: SceneGraph,
  parent: SceneNode,
  child: SceneNode,
  axis: 'width' | 'height'
): boolean {
  if (child.type !== 'TEXT' || child.layoutGrow <= 0 || child.derivedLayout?.[axis] === undefined) {
    return false
  }
  const children = graph
    .getChildren(parent.id)
    .filter(
      (candidate) =>
        candidate.visible &&
        candidate.type !== 'SLICE' &&
        candidate.layoutPositioning !== 'ABSOLUTE'
    )
  const sizes = children.map((candidate) => {
    if (candidate.layoutGrow > 0) return candidate.derivedLayout?.[axis]
    return axis === 'width' ? candidate.width : candidate.height
  })
  return sizesFitParent(parent, children, sizes, axis)
}

/**
 * Fill text shares its parent's main axis like a fill frame: it grows and shrinks from a zero
 * basis, so its stored width (100px for new text) never decides its share. Returns whether
 * it fills the row's width, where its stored width must not constrain it either.
 */
function configureGrowingText(
  yogaChild: YogaNode,
  child: SceneNode,
  parent: SceneNode,
  fixedDerivedMainAxis: boolean
): boolean {
  if (child.layoutGrow <= 0 || fixedDerivedMainAxis) return false
  yogaChild.setFlexGrow(child.layoutGrow)
  yogaChild.setFlexShrink(1)
  yogaChild.setFlexBasis(0)
  return parent.layoutMode === 'HORIZONTAL'
}

function configureTextLeafWithoutMeasurer(
  yogaChild: YogaNode,
  child: SceneNode,
  parent: SceneNode,
  fixedDerivedMainAxis: boolean
): void {
  const hasStoredSize =
    child.width > 0 && child.height > 0 && !(child.width === 100 && child.height === 100)

  if (child.textAutoResize === 'WIDTH_AND_HEIGHT') {
    if (hasStoredSize) {
      yogaChild.setWidth(child.width)
      yogaChild.setHeight(child.height)
    } else {
      const estimated = estimateTextSize(child)
      yogaChild.setWidth(estimated.width)
      yogaChild.setHeight(estimated.height)
    }
    return
  }
  if (child.textAutoResize !== 'HEIGHT') {
    // A truncating text keeps the box it has, as Figma clips it to that box.
    if (child.width > 0 && child.height > 0) {
      yogaChild.setWidth(child.width)
      yogaChild.setHeight(child.height)
    }
    return
  }

  const growsWidth = configureGrowingText(yogaChild, child, parent, fixedDerivedMainAxis)
  const isRow = parent.layoutMode === 'HORIZONTAL'
  const measurementWidth = fixedDerivedMainAxis
    ? (child.derivedLayout?.width ?? child.width)
    : child.width
  const stretches =
    child.layoutAlignSelf === 'STRETCH' ||
    (child.layoutAlignSelf === 'AUTO' && parent.counterAxisAlign === 'STRETCH')
  if (!(!isRow && stretches) && !fixedDerivedMainAxis && !growsWidth) {
    yogaChild.setWidth(child.width)
  }
  if (hasStoredSize) yogaChild.setHeight(child.height)
  else yogaChild.setHeight(estimateTextSize(child, measurementWidth).height)
}

function configureChildAsLeaf(
  yogaChild: YogaNode,
  node: SceneNode,
  parent: SceneNode,
  graph: SceneGraph
): void {
  const child = asFlatLeaf(node, parent)
  const isRow = parent.layoutMode === 'HORIZONTAL'
  const selfOverride = child.layoutAlignSelf !== 'AUTO'
  const stretchCross = selfOverride
    ? child.layoutAlignSelf === 'STRETCH'
    : parent.counterAxisAlign === 'STRETCH'

  const isText = child.type === 'TEXT'
  const textMeasurer = getTextMeasurer()
  // A truncating or fixed text keeps its box, so Yoga measures only text that grows.
  const needsMeasureFunc = isText && textMeasurer && growsText(child)

  const fixedDerivedMainAxis = isRow
    ? derivedGrowingLeafFitsParent(graph, parent, child, 'width')
    : derivedGrowingLeafFitsParent(graph, parent, child, 'height')

  if (fixedDerivedMainAxis) {
    if (isRow) yogaChild.setWidth(child.derivedLayout?.width ?? child.width)
    else yogaChild.setHeight(child.derivedLayout?.height ?? child.height)
  }

  if (needsMeasureFunc) {
    configureTextLeaf(yogaChild, child, parent, fixedDerivedMainAxis)
  } else if (isText && !textMeasurer && child.textAutoResize !== 'NONE') {
    configureTextLeafWithoutMeasurer(yogaChild, child, parent, fixedDerivedMainAxis)
  } else {
    configureNonTextLeaf(yogaChild, child, isRow, stretchCross)
    // Fixed text still contributes its box to a HUG cross axis. Without
    // an intrinsic minimum, stretch collapses the text to its siblings.
    if (isText && stretchCross && parent.counterAxisSizing === 'HUG') {
      if (isRow) yogaChild.setMinHeight(child.height)
      else yogaChild.setMinWidth(child.width)
    }
  }

  const selfAlign = mapAlignSelf(child.layoutAlignSelf)
  if (selfAlign != null) yogaChild.setAlignSelf(selfAlign)

  applyLockedAspectRatio(yogaChild, child, parent)
  applyMinMaxConstraints(yogaChild, child)
}

/** Whether layout measures a text to size it, which only the two growing modes need. */
function growsText(node: SceneNode): boolean {
  return node.textAutoResize === 'WIDTH_AND_HEIGHT' || node.textAutoResize === 'HEIGHT'
}

function configureTextLeaf(
  yogaChild: YogaNode,
  child: SceneNode,
  parent: SceneNode,
  fixedDerivedMainAxis = false
): void {
  const autoResize = child.textAutoResize
  const isRow = parent.layoutMode === 'HORIZONTAL'
  const growsWidth = configureGrowingText(yogaChild, child, parent, fixedDerivedMainAxis)
  const stretchesCross =
    child.layoutAlignSelf === 'STRETCH' ||
    (child.layoutAlignSelf === 'AUTO' && parent.counterAxisAlign === 'STRETCH')
  // Layout sets the width of text that grows along a row or stretches across a column.
  const fillsWidth = (!isRow && stretchesCross) || growsWidth

  const cache = new Map<number, { width: number; height: number }>()
  const UNCONSTRAINED_KEY = -1

  if (autoResize === 'WIDTH_AND_HEIGHT') {
    const importedSize = child.derivedLayout
    if (importedSize?.width !== undefined && importedSize.height !== undefined) {
      yogaChild.setWidth(child.width)
      yogaChild.setHeight(child.height)
      return
    }

    // Auto-width text keeps each line whole, as Figma's does, in a parent narrower than the text;
    // only a width that layout or a max width sets wraps it.
    const wraps = fillsWidth || child.maxWidth != null
    yogaChild.setMeasureFunc((width, widthMode, _height, _heightMode) => {
      const maxW = wraps && widthMode !== MeasureMode.Undefined ? width : undefined
      const cacheKey = maxW === undefined ? UNCONSTRAINED_KEY : Math.round(maxW)
      const cached = cache.get(cacheKey)
      if (cached) return cached

      const result = measureAutoWidthText(child, maxW ?? autoWidthWrapWidth(child))
      cache.set(cacheKey, result)
      return result
    })
  } else if (autoResize === 'HEIGHT') {
    const fixedWidth = fixedDerivedMainAxis
      ? (child.derivedLayout?.width ?? child.width)
      : child.width
    // Let Yoga stretch or grow fill-width text instead of fixing its stored width.
    if (child.layoutGrow <= 0 && !fillsWidth) {
      yogaChild.setWidth(fixedWidth)
    }
    yogaChild.setMeasureFunc((width, widthMode, _height, _heightMode) => {
      let constraintW = fixedWidth
      if (fillsWidth) {
        if (widthMode !== MeasureMode.Undefined) constraintW = width
      } else if (widthMode !== MeasureMode.Undefined) {
        constraintW = Math.min(width, fixedWidth || width)
      }
      const cacheKey = Math.round(constraintW)
      const cached = cache.get(cacheKey)
      if (cached) return cached

      if (constraintW === child.width && (child.derivedTextGlyphs?.length ?? 0) > 0) {
        return { width: constraintW, height: child.height }
      }
      const result = { width: constraintW, height: measureTextForLayout(child, constraintW).height }
      cache.set(cacheKey, result)
      return result
    })
  }
}
