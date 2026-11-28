import { describe, expect, test } from 'bun:test'

import { saveFileName, saveFilters, saveFormatForPath } from '@/app/document/io/save/format'

describe('choosing the format a save writes', () => {
  test('a .pen target saves Pencil.dev and everything else keeps Figma', () => {
    expect(saveFormatForPath('/tmp/Notes.pen')).toBe('pen')
    expect(saveFormatForPath('/tmp/Notes.PEN')).toBe('pen')
    expect(saveFormatForPath('/tmp/Notes.fig')).toBe('fig')
    expect(saveFormatForPath('/tmp/Notes', 'pen')).toBe('pen')
    // An explicit Figma name wins even while the document is a Pencil.dev one.
    expect(saveFormatForPath('/tmp/Notes.fig', 'pen')).toBe('fig')
    expect(saveFormatForPath('/tmp/Notes.jam', 'pen')).toBe('fig')
  })

  test('the dialog offers both formats and names each default file', () => {
    expect(saveFilters('design')).toEqual([
      { name: 'Figma file', extensions: ['fig'] },
      { name: 'Pencil.dev file', extensions: ['pen'] }
    ])
    expect(saveFileName('Notes', 'design', 'pen')).toBe('Notes.pen')
    expect(saveFileName('Notes', 'board', 'fig')).toBe('Notes.jam')
  })
})
