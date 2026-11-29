import { expect, test } from 'bun:test'

import { EDITOR_TOOLS, TOOL_SHORTCUTS } from '@pairdraw/core'
import { TOOL_TO_NODE } from '#vue/shared/input/types'

test('the Slice tool draws a slice on S', () => {
  expect(TOOL_SHORTCUTS.KeyS).toBe('SLICE')
  expect(TOOL_TO_NODE.SLICE).toBe('SLICE')
  const slice = EDITOR_TOOLS.find((tool) => tool.key === 'SLICE')
  expect(slice).toMatchObject({ label: 'Slice', shortcut: 'S' })
  // Figma keeps Section on Shift+S.
  expect(TOOL_SHORTCUTS['Shift+KeyS']).toBe('SECTION')
})
