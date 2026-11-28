import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import type { SceneNode } from '@pairdraw/scene-graph'

function setup() {
  const editor = createEditor()
  const pageId = editor.graph.getPages()[0].id
  const frame = editor.graph.createNode('FRAME', pageId, {
    name: 'Grid',
    x: 0,
    y: 0,
    width: 400,
    height: 300,
    layoutMode: 'GRID',
    gridTemplateColumns: [
      { sizing: 'FR', value: 1 },
      { sizing: 'FR', value: 1 }
    ],
    gridTemplateRows: [{ sizing: 'FR', value: 1 }]
  })
  const first = editor.graph.createNode('RECTANGLE', frame.id, { name: 'A', width: 40, height: 30 })
  const second = editor.graph.createNode('RECTANGLE', frame.id, {
    name: 'B',
    width: 40,
    height: 30
  })
  return { editor, frame, first, second }
}
const position = (node: SceneNode) => (node.gridPosition ? { ...node.gridPosition } : null)

/** The node a placement was just set on, which the graph must still hold. */
function placedNode(editor: ReturnType<typeof createEditor>, id: string): SceneNode {
  const node = editor.graph.getNode(id)
  if (!node) throw new Error(`missing node ${id}`)
  return node
}


describe('a grid child span or start placed from the panel', () => {
  test('sets a column span and one undo takes it back', () => {
    const { editor, first } = setup()
    try {
      editor.setGridPlacement([first.id], { columnSpan: 2 })
      expect(position(placedNode(editor, first.id))).toEqual({
        column: 0,
        row: 0,
        columnSpan: 2,
        rowSpan: 1
      })
      expect(editor.undo.undo()).toBe('Change grid placement')
      expect(position(placedNode(editor, first.id))).toBeNull()
    } finally {
      editor.dispose()
    }
  })

  test('rounds to whole lines and clamps a span to at least one', () => {
    const { editor, first } = setup()
    try {
      editor.setGridPlacement([first.id], { columnSpan: 0 })
      expect(position(placedNode(editor, first.id))).toBeNull()
      editor.setGridPlacement([first.id], { columnSpan: 3.6, rowSpan: 2.4 })
      expect(position(placedNode(editor, first.id))).toEqual({
        column: 0,
        row: 0,
        columnSpan: 4,
        rowSpan: 2
      })
      editor.setGridPlacement([first.id], { column: -2 })
      expect(position(placedNode(editor, first.id))).toEqual({
        column: 0,
        row: 0,
        columnSpan: 4,
        rowSpan: 2
      })
    } finally {
      editor.dispose()
    }
  })

  test('a start line is kept and clearing every field leaves the layer auto-placed', () => {
    const { editor, first } = setup()
    try {
      editor.setGridPlacement([first.id], { column: 2 })
      expect(position(placedNode(editor, first.id))).toEqual({
        column: 2,
        row: 0,
        columnSpan: 1,
        rowSpan: 1
      })
      editor.setGridPlacement([first.id], { column: 0 })
      expect(position(placedNode(editor, first.id))).toBeNull()
    } finally {
      editor.dispose()
    }
  })

  test('every selected grid child changes in one undo step', () => {
    const { editor, frame: setupFrame, first, second } = setup()
    try {
      editor.setGridPlacement([first.id, second.id], { row: 2 })
      expect(position(placedNode(editor, first.id))).toEqual({
        column: 0,
        row: 2,
        columnSpan: 1,
        rowSpan: 1
      })
      expect(position(placedNode(editor, second.id))).toEqual({
        column: 0,
        row: 2,
        columnSpan: 1,
        rowSpan: 1
      })
      editor.undo.undo()
      expect(position(placedNode(editor, first.id))).toBeNull()
      expect(position(placedNode(editor, second.id))).toBeNull()
    } finally {
      editor.dispose()
    }
  })

  test('a layer outside a grid keeps no placement', () => {
    const editor = createEditor()
    try {
      const pageId = editor.graph.getPages()[0].id
      const plain = editor.graph.createNode('FRAME', pageId, {
        name: 'Plain',
        width: 200,
        height: 200
      })
      const child = editor.graph.createNode('RECTANGLE', plain.id, { width: 20, height: 20 })
      editor.setGridPlacement([child.id], { columnSpan: 2 })
      expect(position(placedNode(editor, child.id))).toBeNull()
      expect(editor.undo.undo()).toBeNull()
    } finally {
      editor.dispose()
    }
  })
})

describe('removing a grid track', () => {
  test('moves a child past the new count to the nearest track and shrinks its span', () => {
    const { editor, frame: setupFrame, first, second } = setup()
    try {
      editor.setGridPlacement([first.id], { column: 4, columnSpan: 3 })
      editor.graph.updateNode(second.id, {
        gridPosition: { column: 0, row: 0, columnSpan: 2, rowSpan: 1 }
      })
      const placement = () => editor.graph.getNode(first.id)?.gridPosition
      const auto = () => editor.graph.getNode(second.id)?.gridPosition

      editor.removeGridTrack(setupFrame.id, 'gridTemplateColumns', 1)
      expect(editor.graph.getNode(setupFrame.id)?.gridTemplateColumns).toHaveLength(1)
      expect(placement()).toEqual({ column: 1, row: 0, columnSpan: 1, rowSpan: 1 })
      expect(auto()).toEqual({ column: 0, row: 0, columnSpan: 1, rowSpan: 1 })

      expect(editor.undo.undo()).toBe('Remove grid track')
      expect(placement()).toEqual({ column: 4, row: 0, columnSpan: 3, rowSpan: 1 })
      expect(auto()).toEqual({ column: 0, row: 0, columnSpan: 2, rowSpan: 1 })
      expect(editor.graph.getNode(setupFrame.id)?.gridTemplateColumns).toHaveLength(2)
    } finally {
      editor.dispose()
    }
  })
})

describe('switching a grid frame back into a grid', () => {
  test('a placement left from more tracks lands inside the new grid in one undo', () => {
    const { editor, frame, first: child } = setup()
    editor.setGridPlacement([child.id], { column: 4, columnSpan: 1 })
    editor.setLayoutMode(frame.id, 'NONE')
    editor.setLayoutMode(frame.id, 'GRID')

    const node = editor.graph.getNode(frame.id)
    const count = node?.gridTemplateColumns.length ?? 0
    const position = editor.graph.getNode(child.id)?.gridPosition
    expect(count).toBeGreaterThan(0)
    expect(position?.column ?? 0).toBeLessThanOrEqual(count)

    editor.undo.undo()
    expect(editor.graph.getNode(child.id)?.gridPosition?.column).toBe(4)
    expect(editor.graph.getNode(frame.id)?.layoutMode).toBe('NONE')
  })
})
