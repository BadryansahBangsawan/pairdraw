import { expect, test } from 'bun:test'

import { layoutPlacesPosition } from '@pairdraw/vue/controls/position'

test('layout that places a layer leaves X and Y without a variable offer', () => {
  expect(layoutPlacesPosition(true, false)).toBe(true)
})

test('a layer that ignores its layout places itself again', () => {
  expect(layoutPlacesPosition(true, true)).toBe(false)
})

test('a layer outside layout places itself', () => {
  expect(layoutPlacesPosition(false, false)).toBe(false)
})
