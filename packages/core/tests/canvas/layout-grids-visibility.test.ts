import { describe, expect, test } from 'bun:test'

import { layoutGridsVisible } from '#core/canvas/layout-grids'

// Figma's View › Layout grids hides every guide at once without touching the frame's own grids.
describe('layout grids as a view', () => {
  test('draw unless the view turned every guide off', () => {
    expect(layoutGridsVisible({})).toBe(true)
    expect(layoutGridsVisible({ showLayoutGrids: true })).toBe(true)
    expect(layoutGridsVisible({ showLayoutGrids: false })).toBe(false)
  })
})
