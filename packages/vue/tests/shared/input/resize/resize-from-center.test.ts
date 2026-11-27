import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { collectResizeDescendants } from '@pairdraw/scene-graph/resize'

import { applyResize, commitResizePreview } from '#vue/shared/input/resize'
import type { DragResize } from '#vue/shared/input/types'

/** Figma's Alt-drag: the opposite edge moves as far as the dragged one, around the centre. */
function required<T>(value: T | undefined, what: string): T {
  if (value === undefined) throw new Error(`Missing ${what}`)
  return value
}

describe('Alt resizes a frame from its centre', () => {
  test('the frame grows both ways and keeps its centre', () => {
    const editor = createEditor()
    try {
      const frame = editor.graph.createNode('FRAME', editor.state.currentPageId, {
        x: 100,
        y: 100,
        width: 400,
        height: 300
      })
      const child = editor.graph.createNode('RECTANGLE', frame.id, {
        x: 100,
        y: 60,
        width: 100,
        height: 50,
        horizontalConstraint: 'MAX',
        verticalConstraint: 'MIN'
      })
      editor.select([frame.id])
      const drag: DragResize = {
        type: 'resize',
        handle: 'e',
        startX: frame.x + frame.width,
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
        origChildren: collectResizeDescendants(editor.graph, frame.id),
        lockedAspectRatio: null,
        appliedRect: { x: frame.x, y: frame.y, width: frame.width, height: frame.height }
      }
      applyResize(drag, drag.startX + 200, drag.startY, false, editor, false, true)
      commitResizePreview(drag, editor)
      const after = required(editor.graph.getNode(frame.id), 'node')
      const childAfter = required(editor.graph.getNode(child.id), 'node')
      // Centre stays at 300; both sides moved 100.
      expect({ x: after.x, width: after.width }).toEqual({ x: 0, width: 600 })
      // Constraints follow the size change as a plain resize does.
      expect({ x: childAfter.x, width: childAfter.width }).toEqual({ x: 300, width: 100 })
    } finally {
      editor.dispose()
    }
  })
})
