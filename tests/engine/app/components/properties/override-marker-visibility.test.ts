import { describe, expect, test } from 'bun:test'

import { canShowOverrideMarker } from '@/app/editor/overrides/marker-visibility'

const override = () => true

describe('when a row shows its override marker', () => {
  test('only for the one selected layer with something to reset', () => {
    const selected = new Set(['1:1'])
    expect(canShowOverrideMarker('1:1', selected, override)).toBe(true)
    expect(canShowOverrideMarker('1:1', new Set(['1:1', '1:2']), override)).toBe(false)
    expect(canShowOverrideMarker('1:2', selected, override)).toBe(false)
    expect(canShowOverrideMarker(undefined, selected, override)).toBe(false)
    expect(canShowOverrideMarker('1:1', selected, () => false)).toBe(false)
  })
})
