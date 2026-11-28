import { expect, test } from 'bun:test'

import { computed } from 'vue'

import { createEditor } from '@pairdraw/core'

import { createLayoutActions } from '#vue/controls/layout/helpers'

function setup() {
  const editor = createEditor()
  const page = editor.state.currentPageId
  const first = editor.graph.createNode('FRAME', page, { width: 100, height: 40 })
  const second = editor.graph.createNode('FRAME', page, { width: 200, height: 60 })
  return { editor, first, second }
}

test('adding a size limit gives every selected layer its own size in one undo', () => {
  const { editor, first, second } = setup()
  editor.select([first.id, second.id])
  const actions = createLayoutActions({
    editor,
    node: computed(() => editor.graph.getNode(first.id) ?? null)
  })

  actions.setSizeLimitToCurrent('minWidth')

  expect(editor.graph.getNode(first.id)?.minWidth).toBe(100)
  expect(editor.graph.getNode(second.id)?.minWidth).toBe(200)

  editor.undo.undo()

  expect(editor.graph.getNode(first.id)?.minWidth ?? null).toBeNull()
  expect(editor.graph.getNode(second.id)?.minWidth ?? null).toBeNull()
})
