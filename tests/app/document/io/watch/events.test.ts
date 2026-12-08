import { describe, expect, test } from 'bun:test'

import { watchEventAction } from '@/app/document/io/watch/targets'

describe('desktop watch events', () => {
  test('a content change is inspected against the disk', () => {
    expect(watchEventAction({ modify: { kind: 'data', mode: 'content' } })).toBe('inspect')
    expect(watchEventAction({ modify: { kind: 'any' } })).toBe('inspect')
  })

  test('a metadata-only change is ignored', () => {
    expect(watchEventAction({ modify: { kind: 'metadata', mode: 'access-time' } })).toBe('ignore')
  })

  test('a rename is inspected, so the file is followed or found gone', () => {
    expect(watchEventAction({ modify: { kind: 'rename', mode: 'any' } })).toBe('inspect')
  })

  test('a removal is inspected, so the document is not left pointing at a missing file', () => {
    expect(watchEventAction({ remove: { kind: 'file' } })).toBe('inspect')
  })

  test('a create, an access, and an untyped event are ignored', () => {
    expect(watchEventAction({ create: { kind: 'file' } })).toBe('ignore')
    expect(watchEventAction({ access: { kind: 'open' } })).toBe('ignore')
    expect(watchEventAction('other')).toBe('ignore')
    expect(watchEventAction(undefined)).toBe('ignore')
  })
})
