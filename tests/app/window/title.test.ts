import { describe, expect, test } from 'bun:test'

import { windowTitleFor } from '@/app/window/title'
import { APP_NAME } from '@/constants'

describe('windowTitleFor', () => {
  test('names the window after the document in front', () => {
    expect(windowTitleFor({ kind: 'document', documentName: 'Checkout flow' })).toBe(
      'Checkout flow'
    )
  })

  test('uses the app name where no document is open', () => {
    expect(windowTitleFor(undefined)).toBe(APP_NAME)
    expect(windowTitleFor({ kind: 'home' })).toBe(APP_NAME)
    expect(windowTitleFor({ kind: 'new-file' })).toBe(APP_NAME)
  })

  test('falls back to the app name for a document still without a name', () => {
    expect(windowTitleFor({ kind: 'document', documentName: '   ' })).toBe(APP_NAME)
  })
})
