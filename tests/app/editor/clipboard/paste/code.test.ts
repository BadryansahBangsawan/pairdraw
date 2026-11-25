import { describe, expect, it } from 'bun:test'
import { readFileSync } from 'node:fs'

import { isCodeText } from '@/app/editor/clipboard/paste/code'
import { isLayerText } from '@/app/editor/clipboard/paste/content'
import { testPath } from '#tests/helpers/paths'

function fixture(name: string): string {
  return readFileSync(testPath('fixtures', 'paste-code', name), 'utf8')
}

describe('routing a pasted text', () => {
  it('reads a component or markup paste as layers of its own', () => {
    const jsx = fixture('paper-tailwind.tsx')
    expect(isCodeText(jsx)).toBe(true)
    expect(isLayerText(jsx)).toBe(true)
    expect(isLayerText(fixture('plain-changelog.html'))).toBe(true)
  })

  it('leaves prose, plain code, and stylesheets as text', () => {
    for (const name of ['negative-prose.txt', 'negative-typescript.txt', 'negative-css-only.css']) {
      const text = fixture(name)
      expect(isCodeText(text)).toBe(false)
      expect(isLayerText(text)).toBe(false)
    }
  })
})
