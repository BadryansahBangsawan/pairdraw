import { describe, expect, test } from 'bun:test'

import {
  getStyleAt,
  toggleBoldInRange,
  toggleDecorationInRange,
  toggleItalicInRange
} from '@pairdraw/core/text'

// A text layer whose own style is bold, italic or underlined, with one word selected: the
// toggle turns the style off for that word, as Figma's Cmd+B / Cmd+I / Cmd+U do.
describe('toggling a style off for a selection on a layer that has it', () => {
  test('Cmd+B on a word of a bold layer makes the word regular', () => {
    const { runs } = toggleBoldInRange([], 0, 5, 700, 11)
    for (let i = 0; i < 5; i++) expect(getStyleAt(runs, i).fontWeight ?? 700).toBe(400)
    expect(getStyleAt(runs, 6).fontWeight ?? 700).toBe(700)
  })

  test('Cmd+I on a word of an italic layer makes the word upright', () => {
    const { runs } = toggleItalicInRange([], 0, 5, true, 11)
    for (let i = 0; i < 5; i++) expect(getStyleAt(runs, i).italic ?? true).toBe(false)
  })

  test('Cmd+U on a word of an underlined layer removes its underline', () => {
    const { runs } = toggleDecorationInRange([], 0, 5, 'UNDERLINE', 'UNDERLINE', 11)
    for (let i = 0; i < 5; i++)
      expect(getStyleAt(runs, i).textDecoration ?? 'UNDERLINE').toBe('NONE')
  })
})
