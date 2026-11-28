import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { SceneGraph } from '@pairdraw/scene-graph'

/** Two flow frames, the kind whose spacing fields show bands on the canvas. */
function setup() {
  const editor = createEditor()
  const pageId = editor.state.currentPageId
  const frame = (name: string) => {
    const node = editor.graph.createNode('FRAME', pageId, {
      name,
      width: 200,
      height: 100,
      layoutMode: 'HORIZONTAL',
      paddingTop: 10,
      paddingLeft: 10
    })
    editor.graph.createNode('RECTANGLE', node.id, { width: 20, height: 20 })
    editor.graph.createNode('RECTANGLE', node.id, { width: 20, height: 20 })
    return node
  }
  return { editor, first: frame('First'), second: frame('Second') }
}

describe('the spacing preview', () => {
  test('follows the selection: moving elsewhere clears the bands', () => {
    const { editor, first, second } = setup()
    editor.select([first.id])
    editor.setLayoutSpacingPreview(first.id)
    expect(editor.state.layoutSpacingNodeId).toBe(first.id)

    editor.select([second.id])

    // The field that asked for the bands belongs to a layer that is no longer selected.
    expect(editor.state.layoutSpacingNodeId).toBeNull()
  })

  test('stays while the same layer stays selected', () => {
    const { editor, first } = setup()
    editor.select([first.id])
    editor.setLayoutSpacingPreview(first.id)
    editor.select([first.id])
    expect(editor.state.layoutSpacingNodeId).toBe(first.id)
  })

  test('clears when the tool changes away from selecting', () => {
    const { editor, first } = setup()
    editor.select([first.id])
    editor.setLayoutSpacingPreview(first.id)

    editor.setTool('RECTANGLE')

    expect(editor.state.layoutSpacingNodeId).toBeNull()
  })

  test('stays cleared after the previewed frame is deleted and undo restores it', () => {
    const { editor, first } = setup()
    editor.select([first.id])
    editor.setLayoutSpacingPreview(first.id)

    editor.deleteSelected()
    expect(editor.state.layoutSpacingNodeId).toBeNull()

    editor.undo.undo()

    // Undo brings the frame and its selection back; the bands were dismissed by the delete and
    // must not return with it.
    expect(editor.graph.getNode(first.id)).toBeDefined()
    expect(editor.state.layoutSpacingNodeId).toBeNull()
  })

  test('clears when another document is installed', () => {
    const { editor, first } = setup()
    editor.select([first.id])
    editor.setLayoutSpacingPreview(first.id)

    editor.replaceGraph(new SceneGraph())

    expect(editor.state.layoutSpacingNodeId).toBeNull()
  })
})
