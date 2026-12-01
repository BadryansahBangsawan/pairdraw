import { describe, expect, test } from 'bun:test'

import { createApp } from 'vue'

import { createEditor } from '@pairdraw/core'
import { EDITOR_KEY } from '@pairdraw/vue/editor/context'
import { useSelectionState } from '@pairdraw/vue/editor/selection-state'

function selection() {
  const editor = createEditor()
  const app = createApp({ render: () => null })
  app.provide(EDITOR_KEY, editor)
  return { editor, state: app.runWithContext(() => useSelectionState()) }
}

describe('the selection state on a read-only document', () => {
  test('builds the variant-set capability without throwing', () => {
    const { editor, state } = selection()
    editor.setReadOnly(true)

    expect(() => state.canCreateComponentSet.value).not.toThrow()
    expect(state.canCreateComponentSet.value).toBe(false)
  })
})
