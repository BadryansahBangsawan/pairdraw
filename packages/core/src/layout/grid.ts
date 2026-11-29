import {
  Align,
  Direction,
  Display,
  FlexDirection,
  Gutter,
  Justify,
  type Node as YogaNode
} from 'yoga-layout'

import type {
  GridChildAlign,
  GridPosition,
  GridTrack,
  SceneGraph,
  SceneNode
} from '@pairdraw/scene-graph'
import { layoutSizing } from '@pairdraw/scene-graph/layout'
import { resolveNodeLayoutDirection } from '@pairdraw/scene-graph/text/direction'

import { ownAxisSizing } from './axis-sizing'
import { keepsSavedFrameSize } from './derived'
import { applyContentInsets, applyStrokeMargins, contentInsetsSize } from './strokes'
import {
  applyMinMaxConstraints,
  configureAbsoluteChild,
  createYogaNode,
  mapGridTrack
} from './yoga-helpers'

/**
 * A grid frame that hugs an axis has no space to share out, so its fractional tracks take their
 * content's size there and the frame keeps the smallest box around them, as Figma hugs a grid.
 */
export function gridTracksForAxis(node: SceneNode, axis: 'width' | 'height'): GridTrack[] {
  const tracks = axis === 'width' ? node.gridTemplateColumns : node.gridTemplateRows
  if (ownAxisSizing(node, axis) !== 'HUG') return tracks
  return tracks.map((track) => (track.sizing === 'FR' ? { sizing: 'AUTO', value: 0 } : track))
}

function configureAsGrid(
  graph: SceneGraph,
  yogaNode: YogaNode,
  node: SceneNode,
  direction: Exclude<SceneNode['layoutDirection'], 'AUTO'>
): void {
  yogaNode.setDisplay(Display.Grid)
  yogaNode.setDirection(direction === 'RTL' ? Direction.RTL : Direction.LTR)
  const insets = keepsSavedFrameSize(graph, node) ? null : contentInsetsSize(node)
  if (ownAxisSizing(node, 'width') !== 'HUG') {
    yogaNode.setWidth(insets ? Math.max(node.width, insets.width) : node.width)
  }
  if (ownAxisSizing(node, 'height') !== 'HUG') {
    if (node.gridTemplateRows.length > 0 || node.height > 0) {
      yogaNode.setHeight(insets ? Math.max(node.height, insets.height) : node.height)
    }
  }

  if (node.gridTemplateColumns.length > 0) {
    yogaNode.setGridTemplateColumns(gridTracksForAxis(node, 'width').map(mapGridTrack))
  }
  if (node.gridTemplateRows.length > 0) {
    yogaNode.setGridTemplateRows(gridTracksForAxis(node, 'height').map(mapGridTrack))
  }

  yogaNode.setGap(Gutter.Column, node.gridColumnGap)
  yogaNode.setGap(Gutter.Row, node.gridRowGap)

  applyContentInsets(yogaNode, node)
  applyMinMaxConstraints(yogaNode, node)
}

function applyGridPlacement(yogaNode: YogaNode, pos: GridPosition): void {
  // A span from an explicit line ends N lines on; from an auto line it is CSS
  // `grid-column: span N`, which Yoga places by itself.
  if (pos.column > 0) {
    yogaNode.setGridColumnStart(pos.column)
    yogaNode.setGridColumnEndSpan(pos.columnSpan)
  } else if (pos.columnSpan > 1) {
    yogaNode.setGridColumnStartSpan(pos.columnSpan)
  }
  if (pos.row > 0) {
    yogaNode.setGridRowStart(pos.row)
    yogaNode.setGridRowEndSpan(pos.rowSpan)
  } else if (pos.rowSpan > 1) {
    yogaNode.setGridRowStartSpan(pos.rowSpan)
  }
}

export function createGridChildNode(graph: SceneGraph, child: SceneNode): YogaNode {
  const yogaChild = createYogaNode()
  if (!child.visible) {
    yogaChild.setDisplay(Display.None)
  } else {
    if (child.gridPosition) applyGridPlacement(yogaChild, child.gridPosition)
    // Each axis fills its cell on its own, as in Figma: grow for width, stretch for height.
    if (layoutSizing(graph, child, 'HORIZONTAL') === 'FILL') yogaChild.setWidthStretch()
    else yogaChild.setWidth(child.width)
    if (layoutSizing(graph, child, 'VERTICAL') === 'FILL') yogaChild.setHeightStretch()
    else yogaChild.setHeight(child.height)
  }
  return yogaChild
}

/**
 * Yoga's grid ignores `justifySelf`/`alignSelf`, so an aligned child gets a wrapper that fills its
 * cell and lays the child out inside it. The wrapper's box is the cell, and this map reaches the
 * child's own box inside.
 */
const gridChildBoxes = new WeakMap<YogaNode, YogaNode>()

/** The box of the layer inside an aligned child's cell wrapper, if it has one. */
export function gridChildBox(wrapper: YogaNode): YogaNode | undefined {
  return gridChildBoxes.get(wrapper)
}

function alignOrAuto(value: GridChildAlign | undefined): GridChildAlign {
  return value ?? 'AUTO'
}

function needsCellWrapper(child: SceneNode): boolean {
  // A node built before the field existed has no value: that is AUTO, and it keeps no wrapper.
  return (
    child.visible &&
    child.layoutPositioning !== 'ABSOLUTE' &&
    (alignOrAuto(child.gridChildHorizontalAlign) !== 'AUTO' ||
      alignOrAuto(child.gridChildVerticalAlign) !== 'AUTO')
  )
}

function justifyContent(value: GridChildAlign): Justify {
  if (value === 'CENTER') return Justify.Center
  if (value === 'MAX') return Justify.FlexEnd
  return Justify.FlexStart
}

function alignItems(value: GridChildAlign): Align {
  if (value === 'CENTER') return Align.Center
  if (value === 'MAX') return Align.FlexEnd
  return Align.FlexStart
}

/** The child inside a wrapper that fills its cell and aligns the child in it. */
function wrapGridChild(child: SceneNode, yogaChild: YogaNode): YogaNode {
  const wrapper = createYogaNode()
  wrapper.setDisplay(Display.Flex)
  wrapper.setFlexDirection(FlexDirection.Row)
  wrapper.setWidthStretch()
  wrapper.setHeightStretch()
  wrapper.setJustifyContent(justifyContent(child.gridChildHorizontalAlign))
  wrapper.setAlignItems(alignItems(child.gridChildVerticalAlign))
  // The wrapper is the grid item, so the cell placement belongs on it, not on the layer inside.
  if (child.gridPosition) applyGridPlacement(wrapper, child.gridPosition)
  wrapper.insertChild(yogaChild, 0)
  gridChildBoxes.set(wrapper, yogaChild)
  return wrapper
}

export function buildGridTree(
  graph: SceneGraph,
  frame: SceneNode,
  inheritedDirection: 'LTR' | 'RTL'
): YogaNode {
  const root = createYogaNode()
  const direction = resolveNodeLayoutDirection(frame, inheritedDirection)
  configureAsGrid(graph, root, frame, direction)

  const children = graph.getChildren(frame.id).filter((child) => child.type !== 'SLICE')
  for (const child of children) {
    if (child.layoutPositioning === 'ABSOLUTE') {
      const yogaChild = createYogaNode()
      configureAbsoluteChild(yogaChild, child)
      root.insertChild(yogaChild, root.getChildCount())
    } else {
      let yogaChild = createGridChildNode(graph, child)
      if (needsCellWrapper(child)) yogaChild = wrapGridChild(child, yogaChild)
      applyStrokeMargins(yogaChild, child, frame)
      if (
        child.layoutMode === 'GRID' ||
        child.layoutMode === 'HORIZONTAL' ||
        child.layoutMode === 'VERTICAL'
      ) {
        const childDirection = resolveNodeLayoutDirection(child, direction)
        yogaChild.setDirection(childDirection === 'RTL' ? Direction.RTL : Direction.LTR)
      }
      root.insertChild(yogaChild, root.getChildCount())
    }
  }

  return root
}
