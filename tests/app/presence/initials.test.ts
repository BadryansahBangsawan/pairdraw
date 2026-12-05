import { describe, expect, test } from 'bun:test'

import { initials } from '@/app/presence/initials'

/** A UTF-16 half of a character with no partner, which renders as a replacement glyph. */
const LONE_SURROGATE = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/u

describe('avatar initials', () => {
  test('a name that starts with an emoji or astral letter keeps whole characters', () => {
    for (const name of ['😀 Ana', '𝓐lice Bob', 'Ana 🎨']) {
      expect(initials(name)).not.toMatch(LONE_SURROGATE)
    }
  })

  test('two initials never split a character in half', () => {
    expect(initials('😀 🎨 Ana')).not.toMatch(LONE_SURROGATE)
  })
})
