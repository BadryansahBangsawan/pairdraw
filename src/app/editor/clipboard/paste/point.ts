import type { Editor } from '@pairdraw/core'
import type { Vector } from '@pairdraw/scene-graph/primitives'

/** Where a paste without a copied position goes: the cursor, else the middle of the canvas. */
export function pastePoint(editor: Editor, cursorPos?: Vector): Vector {
  if (cursorPos) return cursorPos
  const middle = editor.viewportCanvasCenter()
  const { panX, panY, zoom } = editor.state
  return { x: (middle.x - panX) / zoom, y: (middle.y - panY) / zoom }
}
