import { describe, expect, it } from 'bun:test'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

import { FIXTURES } from '#core-tests/helpers/paths'

import { CODE_TOO_LARGE, detectCode, detectCodeText } from '#core/io/formats/code/detect'

function fixture(name: string): string {
  return readFileSync(join(FIXTURES, 'paste-code', name), 'utf8')
}

describe('detecting code a paste should turn into layers', () => {
  it('reads a React or JSX component as JSX source', () => {
    expect(detectCodeText(fixture('paper-tailwind.tsx'))).toBe('jsx')
    expect(detectCodeText(fixture('paper-react-css.tsx'))).toBe('jsx')
    expect(detectCodeText(fixture('card-usage.tsx'))).toBe('jsx')
    expect(detectCodeText(fixture('card-source.tsx'))).toBe('jsx')
    expect(detectCodeText(fixture('login-page.tsx'))).toBe('jsx')
    expect(detectCodeText(fixture('v0-pricing-cards.tsx'))).toBe('jsx')
  })

  it('reads plain HTML and CSS as HTML', () => {
    expect(detectCodeText(fixture('plain-changelog.html'))).toBe('html')
    expect(detectCodeText('<div class="card"><h1>Hi</h1></div>')).toBe('html')
    expect(detectCodeText('<span>3 < 5</span>')).toBe('html')
  })

  it('leaves ordinary text as text', () => {
    expect(detectCodeText(fixture('negative-prose.txt'))).toBeNull()
    expect(detectCodeText(fixture('negative-typescript.txt'))).toBeNull()
    expect(detectCodeText(fixture('negative-css-only.css'))).toBeNull()
    expect(detectCodeText('a < b and b > c')).toBeNull()
    expect(detectCodeText('{"name": "pairdraw"}')).toBeNull()
    expect(detectCodeText('')).toBeNull()
  })

  it('refuses a paste above the size it will read', () => {
    const element = '<div>hello</div>'
    const huge = element.repeat(Math.ceil(200_001 / element.length))
    expect(huge.length).toBeGreaterThan(200_000)
    expect(detectCodeText(huge)).toBeNull()
  })

  it('marks code above the size it reads, and leaves large prose as text', () => {
    const element = '<div>hello</div>'
    const huge = element.repeat(Math.ceil(200_001 / element.length))
    expect(detectCode(huge)).toBe(CODE_TOO_LARGE)
    expect(detectCode('word '.repeat(50_000))).toBeNull()
  })
})
