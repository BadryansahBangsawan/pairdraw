import type { GridPosition, LayoutMode, SceneNode } from '@pairdraw/scene-graph'

import type { NodePreview } from './node-preview'
import type { EditorContext } from './types'

export function createLayoutModeActions(
  ctx: EditorContext,
  beginNodePreview: (label: string) => NodePreview
) {
  /**
   * Adding, switching, or removing auto layout moves and resizes children, nested layouts, and
   * Hug ancestors. A node preview records every layer it changes, so one undo puts them all back
   * where they were; setting the mode a frame already has records nothing.
   */
  function setLayoutMode(id: string, mode: LayoutMode) {
    const node = ctx.graph.getNode(id)
    if (!node || node.layoutMode === mode) return
    const preview = beginNodePreview(mode === 'NONE' ? 'Remove auto layout' : 'Add auto layout')
    // A group is only its children's bounds; a flow needs a frame to own it, as Figma converts.
    if (node.type === 'GROUP' && mode !== 'NONE') preview.update(id, { type: 'FRAME' })
    const updates = layoutModeUpdates(ctx, node, id, mode)
    preview.update(id, updates)
    // A grid that returns from auto layout may have fewer tracks than the placements left behind.
    if (mode === 'GRID' && updates.gridTemplateColumns && updates.gridTemplateRows) {
      clampGridChildren(
        ctx,
        preview,
        node,
        updates.gridTemplateColumns.length,
        updates.gridTemplateRows.length
      )
    }
    preview.commit()
  }

  /**
   * Takes layers out of their parent's auto layout or puts them back, as Figma's Ignore auto
   * layout toggle does. A layer taken out stays where it is and keeps its sizing, which applies
   * again when it returns; its siblings close the gap in the same undo step.
   */
  function setLayoutPositioning(ids: string[], positioning: SceneNode['layoutPositioning']) {
    // Read every place first: taking one layer out moves the siblings after it.
    const targets = ids.flatMap((id) => {
      const node = ctx.graph.getNode(id)
      const parent = node?.parentId ? ctx.graph.getNode(node.parentId) : undefined
      if (!node || !parent || parent.layoutMode === 'NONE') return []
      if (node.layoutPositioning === positioning) return []
      return [{ id, x: node.x, y: node.y }]
    })
    if (targets.length === 0) return
    const preview = beginNodePreview(
      positioning === 'ABSOLUTE' ? 'Ignore auto layout' : 'Use auto layout'
    )
    for (const { id, x, y } of targets) {
      preview.update(
        id,
        positioning === 'ABSOLUTE'
          ? { layoutPositioning: positioning, x, y }
          : { layoutPositioning: positioning }
      )
    }
    preview.commit()
  }

  /**
   * A grid child's start line or span, from the panel's grid placement fields. `0` starts and a
   * span of `1` mean auto placement, so a layer back on those defaults carries no position and
   * `.fig` and JSX leave it out. Every selected grid child changes in one undo step.
   */
  function setGridPlacement(ids: readonly string[], patch: Partial<GridPosition>) {
    const targets = ids.flatMap((id) => {
      const node = ctx.graph.getNode(id)
      const parent = node?.parentId ? ctx.graph.getNode(node.parentId) : undefined
      if (!node || !parent || parent.layoutMode !== 'GRID') return []
      const current = node.gridPosition ?? { column: 0, row: 0, columnSpan: 1, rowSpan: 1 }
      const next = normalizedGridPosition({ ...current, ...patch })
      if (sameGridPosition(node.gridPosition, next)) return []
      return [{ id, next }]
    })
    if (targets.length === 0) return
    const preview = beginNodePreview('Change grid placement')
    for (const { id, next } of targets) preview.update(id, { gridPosition: next })
    preview.commit()
  }

  /**
   * Removes one column or row track and keeps every placed child inside the grid that remains:
   * a start past the new count moves to the nearest track and a span shrinks to fit. The track and
   * the placements commit as one undo step.
   */
  function removeGridTrack(
    id: string,
    prop: 'gridTemplateColumns' | 'gridTemplateRows',
    index: number
  ) {
    const node = ctx.graph.getNode(id)
    if (!node || node.layoutMode !== 'GRID') return
    const tracks = node[prop]
    if (index < 0 || index >= tracks.length) return
    const remaining = tracks.filter((_, trackIndex) => trackIndex !== index)
    const preview = beginNodePreview('Remove grid track')
    preview.update(id, { [prop]: remaining })
    // A last track leaves no line to clamp to; the placements stay for a grid that returns.
    if (remaining.length > 0) {
      const columns =
        prop === 'gridTemplateColumns' ? remaining.length : node.gridTemplateColumns.length
      const rows = prop === 'gridTemplateRows' ? remaining.length : node.gridTemplateRows.length
      clampGridChildren(ctx, preview, node, columns, rows)
    }
    preview.commit()
  }

  return { setLayoutMode, setLayoutPositioning, setGridPlacement, removeGridTrack }
}

/**
 * Moves every placed child of a grid inside its track counts: a start past the last line moves to
 * the nearest one and a span shrinks to fit, while an auto start stays auto.
 */
function clampGridChildren(
  ctx: EditorContext,
  preview: NodePreview,
  parent: SceneNode,
  columns: number,
  rows: number
) {
  for (const childId of parent.childIds) {
    const position = ctx.graph.getNode(childId)?.gridPosition
    if (!position) continue
    const next = clampedGridPosition(position, columns, rows)
    if (
      next.column === position.column &&
      next.row === position.row &&
      next.columnSpan === position.columnSpan &&
      next.rowSpan === position.rowSpan
    ) {
      continue
    }
    preview.update(childId, { gridPosition: next })
  }
}

/** The nearest placement a grid keeps after its track counts change. */
function clampedGridPosition(position: GridPosition, columns: number, rows: number): GridPosition {
  const axis = (start: number, span: number, count: number) => {
    const nextSpan = Math.min(span, count)
    return {
      start: start === 0 ? 0 : Math.max(1, Math.min(start, count - nextSpan + 1)),
      span: nextSpan
    }
  }
  const column = axis(position.column, position.columnSpan, columns)
  const row = axis(position.row, position.rowSpan, rows)
  return {
    column: column.start,
    columnSpan: column.span,
    row: row.start,
    rowSpan: row.span
  }
}

function normalizedGridPosition(position: GridPosition): GridPosition | null {
  const whole = (value: number, min: number) => Math.max(min, Math.round(value))
  const next = {
    column: whole(position.column, 0),
    row: whole(position.row, 0),
    columnSpan: whole(position.columnSpan, 1),
    rowSpan: whole(position.rowSpan, 1)
  }
  const auto = next.column === 0 && next.row === 0 && next.columnSpan === 1 && next.rowSpan === 1
  return auto ? null : next
}

function sameGridPosition(current: GridPosition | null, next: GridPosition | null): boolean {
  if (!current || !next) return current === next
  return (
    current.column === next.column &&
    current.row === next.row &&
    current.columnSpan === next.columnSpan &&
    current.rowSpan === next.rowSpan
  )
}

function layoutModeUpdates(
  ctx: EditorContext,
  node: SceneNode,
  id: string,
  mode: LayoutMode
): Partial<SceneNode> {
  const updates: Partial<SceneNode> = { layoutMode: mode }
  if (mode === 'GRID' && node.layoutMode !== 'GRID') {
    applyGridDefaults(ctx, node, id, updates)
  } else if (mode === 'NONE') {
    // A frame with no flow cannot wrap, align or space one, and the format stores none of it, so
    // the frame gives them all up rather than reopening with them dropped.
    Object.assign(updates, {
      itemSpacing: 0,
      paddingTop: 0,
      paddingRight: 0,
      paddingBottom: 0,
      paddingLeft: 0,
      primaryAxisSizing: 'FIXED',
      counterAxisSizing: 'FIXED',
      layoutWrap: 'NO_WRAP',
      primaryAxisAlign: 'MIN',
      counterAxisAlign: 'MIN',
      counterAxisSpacing: 0,
      layoutDirection: 'AUTO'
    })
  } else if (node.layoutMode === 'NONE') {
    Object.assign(updates, autoLayoutDefaults())
  }
  return updates
}

function applyGridDefaults(
  ctx: EditorContext,
  node: SceneNode,
  id: string,
  updates: Partial<SceneNode>
) {
  const children = ctx.graph.getChildren(id)
  const cols = Math.max(2, Math.ceil(Math.sqrt(children.length)))
  const rows = Math.max(1, Math.ceil(children.length / cols))
  updates.gridTemplateColumns = Array.from({ length: cols }, () => ({
    sizing: 'FR' as const,
    value: 1
  }))
  updates.gridTemplateRows = Array.from({ length: rows }, () => ({
    sizing: 'FR' as const,
    value: 1
  }))
  updates.gridColumnGap = 0
  updates.gridRowGap = 0
  updates.primaryAxisSizing = 'FIXED'
  updates.counterAxisSizing = 'FIXED'
  if (node.primaryAxisSizing === 'HUG' || node.counterAxisSizing === 'HUG') {
    const maxChildW = Math.max(...children.map((child) => child.width), 100)
    const maxChildH = Math.max(...children.map((child) => child.height), 100)
    updates.width = maxChildW * cols
    updates.height = maxChildH * rows
  }
  updates.paddingTop = 0
  updates.paddingRight = 0
  updates.paddingBottom = 0
  updates.paddingLeft = 0
}

function autoLayoutDefaults(): Partial<SceneNode> {
  return {
    itemSpacing: 0,
    paddingTop: 0,
    paddingRight: 0,
    paddingBottom: 0,
    paddingLeft: 0,
    primaryAxisSizing: 'HUG',
    counterAxisSizing: 'HUG',
    primaryAxisAlign: 'MIN',
    counterAxisAlign: 'MIN'
  }
}
