import { describe, expect, test } from 'bun:test'

import { hasAutoLayoutParent } from '@/components/properties/layout/absolute-position'

describe('the absolute position offer', () => {
  test('appears only for a child an auto layout would place', () => {
    expect(hasAutoLayoutParent(undefined)).toBe(false)
    expect(hasAutoLayoutParent({})).toBe(false)
    expect(hasAutoLayoutParent({ layoutMode: 'NONE' })).toBe(false)
    expect(hasAutoLayoutParent({ layoutMode: 'HORIZONTAL' })).toBe(true)
    expect(hasAutoLayoutParent({ layoutMode: 'VERTICAL' })).toBe(true)
    expect(hasAutoLayoutParent({ layoutMode: 'GRID' })).toBe(true)
  })
})
