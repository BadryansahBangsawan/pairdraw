import { describe, expect, test } from 'bun:test'

import { saveDialogDefaultPath } from '@/app/document/io/save/targets'

describe('Save As panel location', () => {
  test('a document with a file opens in that file’s folder with its current name', () => {
    expect(
      saveDialogDefaultPath('design', {
        name: 'landing',
        directory: '/Users/person/Documents/Designs'
      })
    ).toBe('/Users/person/Documents/Designs/landing.fig')
  })

  test('a document without a file keeps a bare file name', () => {
    expect(saveDialogDefaultPath('design', { name: 'landing', directory: null })).toBe(
      'landing.fig'
    )
  })

  test('the target format decides the extension', () => {
    expect(
      saveDialogDefaultPath('board', { name: 'flows', format: 'pen', directory: '/tmp/work' })
    ).toBe('/tmp/work/flows.pen')
  })
})
