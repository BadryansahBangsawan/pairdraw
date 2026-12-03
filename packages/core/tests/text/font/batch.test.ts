import { expect, test } from 'bun:test'

import { createFontFaceBatch } from '@pairdraw/core/text'

test('faces that arrive together are added in one batch, in order', () => {
  const added: string[] = []
  const scheduled: Array<() => void> = []
  const batch = createFontFaceBatch<string>({
    add: (face) => added.push(face),
    schedule: (run) => scheduled.push(run)
  })

  batch.push('regular')
  batch.push('bold')
  batch.push('italic')

  // Nothing reaches the page until the batch runs, so WebKit rebuilds its style resolver once.
  expect(added).toEqual([])
  expect(scheduled).toHaveLength(1)
  scheduled[0]?.()
  expect(added).toEqual(['regular', 'bold', 'italic'])
})

test('a face that arrives after a batch starts a new one', () => {
  const added: string[] = []
  const scheduled: Array<() => void> = []
  const batch = createFontFaceBatch<string>({
    add: (face) => added.push(face),
    schedule: (run) => scheduled.push(run)
  })

  batch.push('first')
  scheduled[0]?.()
  batch.push('second')
  batch.push('third')
  expect(added).toEqual(['first'])
  expect(scheduled).toHaveLength(2)
  scheduled[1]?.()
  expect(added).toEqual(['first', 'second', 'third'])
})

test('an empty batch adds nothing', () => {
  const added: string[] = []
  const scheduled: Array<() => void> = []
  const batch = createFontFaceBatch<string>({
    add: (face) => added.push(face),
    schedule: (run) => scheduled.push(run)
  })

  batch.flush()
  expect(added).toEqual([])
  expect(scheduled).toHaveLength(0)
})
