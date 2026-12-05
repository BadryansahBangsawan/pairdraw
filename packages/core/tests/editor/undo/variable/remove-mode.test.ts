import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'

function themedEditor() {
  const editor = createEditor()
  editor.graph.addCollection({
    id: 'theme',
    name: 'Theme',
    modes: [
      { modeId: 'light', name: 'Light' },
      { modeId: 'dark', name: 'Dark' }
    ],
    defaultModeId: 'light',
    variableIds: []
  })
  const pageId = editor.graph.getPages()[0].id
  const frame = editor.graph.createNode('FRAME', pageId, {
    width: 100,
    height: 100,
    variableModes: { theme: 'dark' }
  })
  return { editor, frame }
}

describe('undoing a mode delete', () => {
  test('a frame set to the deleted mode is in that mode again', () => {
    const { editor, frame } = themedEditor()

    editor.removeMode('theme', 'dark')
    expect(editor.graph.getNode(frame.id)?.variableModes.theme).toBeUndefined()
    editor.undo.undo()

    expect(editor.graph.getNode(frame.id)?.variableModes.theme).toBe('dark')
  })

  test('the collection shows the deleted mode again when it was the active one', () => {
    const { editor } = themedEditor()
    editor.setActiveMode('theme', 'dark')

    editor.removeMode('theme', 'dark')
    editor.undo.undo()

    expect(editor.graph.getActiveModeId('theme')).toBe('dark')
  })
})
