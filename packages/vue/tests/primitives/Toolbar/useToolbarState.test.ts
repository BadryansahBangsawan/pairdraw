import { expect, test } from 'bun:test'

import type { EditorToolDef, Tool } from '@pairdraw/core'
import { getToolbarToolSelection } from '@pairdraw/vue/primitives/Toolbar'

test('falls back to the group primary tool when a remembered flyout tool is no longer in the flyout', () => {
  const remembered = new Map<Tool, Tool>([['RECTANGLE', 'ELLIPSE']])
  const rectangleWithoutEllipse: EditorToolDef = {
    key: 'RECTANGLE',
    label: 'Rectangle',
    shortcut: 'R',
    flyout: ['RECTANGLE', 'LINE']
  }
  const standaloneRectangle: EditorToolDef = {
    key: 'RECTANGLE',
    label: 'Rectangle',
    shortcut: 'R'
  }

  expect(getToolbarToolSelection(rectangleWithoutEllipse, 'SELECT', remembered)).toBe('RECTANGLE')
  expect(getToolbarToolSelection(standaloneRectangle, 'SELECT', remembered)).toBe('RECTANGLE')
})
