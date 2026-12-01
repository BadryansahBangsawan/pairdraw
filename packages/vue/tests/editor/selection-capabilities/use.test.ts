import { describe, expect, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { useSelectionCapabilities } from '@pairdraw/vue/editor/selection-capabilities'
import { EDITOR_KEY } from '@pairdraw/vue/editor/context'
import { createApp } from 'vue'

function capabilities() {
  const editor = createEditor()
  const app = createApp({ render: () => null })
  app.provide(EDITOR_KEY, editor)
  return { editor, capabilities: app.runWithContext(() => useSelectionCapabilities()) }
}

describe('the structure capability with nothing selected', () => {
  test('does not throw and stays true', () => {
    const { editor, capabilities: state } = capabilities()
    expect(editor.state.selectedIds.size).toBe(0)
    expect(() => state.canEditStructure.value).not.toThrow()
    expect(state.canEditStructure.value).toBe(true)
  })
})
