import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import type { Editor } from '@pairdraw/core'
import type { ConstraintType } from '@pairdraw/scene-graph'
import { collectResizeDescendants } from '@pairdraw/scene-graph/resize'

import { applyResize, commitResizePreview, ignoresConstraints } from '#vue/shared/input/resize'
import type { DragResize } from '#vue/shared/input/types'

/** A frame at (650,380) 400×300 with one child at local (100,60) 100×50. */
function setup(constraint: [ConstraintType, ConstraintType]) {
  const editor = createEditor()
  const frame = editor.graph.createNode('FRAME', editor.state.currentPageId, {
    x: 0,
    y: 0,
    width: 400,
    height: 300
  })
  const child = editor.graph.createNode('RECTANGLE', frame.id, {
    x: 100,
    y: 60,
    width: 100,
    height: 50,
    horizontalConstraint: constraint[0],
    verticalConstraint: constraint[1]
  })
  editor.select([frame.id])
  return { editor, frame, child }
}

function drag(
  state: {
    editor: Editor
    frame: { id: string; x: number; y: number; width: number; height: number }
  },
  handle: DragResize['handle']
): DragResize {
  const frame = required(state.editor.graph.getNode(state.frame.id), 'node')
  return {
    type: 'resize',
    handle,
    startX: frame.x + frame.width / 2,
    startY: frame.y + frame.height / 2,
    origRect: { x: frame.x, y: frame.y, width: frame.width, height: frame.height },
    nodeId: frame.id,
    origVectorNetwork: null,
    origFillGeometry: [],
    origStrokeGeometry: [],
    origDerivedTextGlyphs: [],
    origStrokes: [],
    origTextPathData: undefined,
    origTextPathBox: undefined,
    origChildren: collectResizeDescendants(state.editor.graph, frame.id),
    lockedAspectRatio: null,
    appliedRect: { x: frame.x, y: frame.y, width: frame.width, height: frame.height }
  }
}

function boxes(state: { editor: Editor; frame: { id: string }; child: { id: string } }) {
  const frame = required(state.editor.graph.getNode(state.frame.id), 'node')
  const child = required(state.editor.graph.getNode(state.child.id), 'node')
  return {
    frame: { x: frame.x, y: frame.y, width: frame.width, height: frame.height },
    child: { x: child.x, y: child.y, width: child.width, height: child.height }
  }
}

function required<T>(value: T | undefined, what: string): T {
  if (value === undefined) throw new Error(`Missing ${what}`)
  return value
}

describe('a frame resized by hand places its children by their constraints', () => {
  test('a MAX child keeps its right offset', () => {
    const state = setup(['MAX', 'MIN'])
    try {
      const d = drag(state, 'e')
      applyResize(d, d.startX + 200, d.startY, false, state.editor)
      commitResizePreview(d, state.editor)
      expect(boxes(state)).toEqual({
        frame: { x: 0, y: 0, width: 600, height: 300 },
        child: { x: 300, y: 60, width: 100, height: 50 }
      })
    } finally {
      state.editor.dispose()
    }
  })

  test('a CENTER child stays centred', () => {
    const state = setup(['CENTER', 'CENTER'])
    try {
      const d = drag(state, 'e')
      applyResize(d, d.startX + 200, d.startY, false, state.editor)
      commitResizePreview(d, state.editor)
      expect(boxes(state)).toEqual({
        frame: { x: 0, y: 0, width: 600, height: 300 },
        child: { x: 200, y: 60, width: 100, height: 50 }
      })
    } finally {
      state.editor.dispose()
    }
  })

  test('a STRETCH child grows with the frame', () => {
    const state = setup(['STRETCH', 'MIN'])
    try {
      const d = drag(state, 'e')
      applyResize(d, d.startX + 200, d.startY, false, state.editor)
      commitResizePreview(d, state.editor)
      expect(boxes(state).child).toEqual({ x: 100, y: 60, width: 300, height: 50 })
    } finally {
      state.editor.dispose()
    }
  })

  test('a SCALE child scales from its place', () => {
    const state = setup(['SCALE', 'SCALE'])
    try {
      const d = drag(state, 'se')
      applyResize(d, d.startX + 100, d.startY + 50, false, state.editor)
      commitResizePreview(d, state.editor)
      expect(boxes(state)).toEqual({
        frame: { x: 0, y: 0, width: 500, height: 350 },
        child: { x: 125, y: 70, width: 125, height: 58.333333333333336 }
      })
    } finally {
      state.editor.dispose()
    }
  })

  test('a MIN child does not move', () => {
    const state = setup(['MIN', 'MIN'])
    try {
      const d = drag(state, 'e')
      applyResize(d, d.startX + 200, d.startY, false, state.editor)
      commitResizePreview(d, state.editor)
      expect(boxes(state).child).toEqual({ x: 100, y: 60, width: 100, height: 50 })
    } finally {
      state.editor.dispose()
    }
  })

  test('Control keeps the children where they are', () => {
    const state = setup(['MAX', 'MIN'])
    try {
      const d = drag(state, 'e')
      applyResize(d, d.startX + 200, d.startY, false, state.editor, true)
      commitResizePreview(d, state.editor)
      expect(boxes(state).child).toEqual({ x: 100, y: 60, width: 100, height: 50 })
    } finally {
      state.editor.dispose()
    }
  })

  test('one undo step puts the frame and its layers back', () => {
    const state = setup(['MAX', 'MIN'])
    try {
      const before = boxes(state)
      const d = drag(state, 'e')
      applyResize(d, d.startX + 200, d.startY, false, state.editor)
      commitResizePreview(d, state.editor)
      expect(state.editor.undo.undo()).not.toBeNull()
      expect(boxes(state)).toEqual(before)
    } finally {
      state.editor.dispose()
    }
  })

  test('an auto layout frame places its children by layout, not constraints', () => {
    const editor = createEditor()
    try {
      const frame = editor.graph.createNode('FRAME', editor.state.currentPageId, {
        x: 650,
        y: 380,
        width: 400,
        height: 300,
        layoutMode: 'HORIZONTAL',
        itemSpacing: 10,
        paddingLeft: 10,
        paddingTop: 10
      })
      const child = editor.graph.createNode('RECTANGLE', frame.id, {
        x: 660,
        y: 390,
        width: 100,
        height: 50,
        horizontalConstraint: 'MAX',
        verticalConstraint: 'MIN'
      })
      editor.select([frame.id])
      const d = drag({ editor, frame, child }, 'e')
      applyResize(d, d.startX + 200, d.startY, false, editor)
      commitResizePreview(d, editor)
      const childNode = required(editor.graph.getNode(child.id), 'node')
      expect(frame.width).toBe(600)
      expect(childNode.x).toBe(10)
    } finally {
      editor.dispose()
    }
  })
})

describe('the modifier that ignores constraints', () => {
  test('Control on Windows and Command on macOS both ignore them', () => {
    expect(ignoresConstraints({ ctrlKey: true, metaKey: false })).toBe(true)
    expect(ignoresConstraints({ ctrlKey: false, metaKey: true })).toBe(true)
    expect(ignoresConstraints({ ctrlKey: false, metaKey: false })).toBe(false)
  })
})
