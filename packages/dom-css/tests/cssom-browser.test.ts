import { afterEach, describe, expect, it } from 'bun:test'

import { parse } from '#dom-css/cssom/browser'

interface DeclaredStyle {
  readonly length: number
  readonly [index: number]: string
  getPropertyValue(property: string): string
}

/** A DOM declaration is array-like: names by index, values through `getPropertyValue`. */
function styleOf(text: string): DeclaredStyle {
  const values = new Map(
    text.split(';').flatMap((entry) => {
      const [property, value] = entry.split(':')
      return property && value ? [[property.trim(), value.trim()] as const] : []
    })
  )
  // The fake mirrors the DOM's array-like shape; no DOM class to construct here.
  const style = {
    length: values.size,
    getPropertyValue: (property: string) => values.get(property) ?? ''
  } as DeclaredStyle
  for (const [index, property] of [...values.keys()].entries()) {
    Object.defineProperty(style, index, { value: property })
  }
  return style
}

class FakeSheet {
  cssRules: unknown[] = []

  replaceSync(cssText: string): void {
    this.cssRules = cssText.includes('@media')
      ? [
          // A native rule list is array-like, not an array.
          { cssRules: { 0: { selectorText: '.a', style: styleOf('color: blue') }, length: 1 } }
        ]
      : [{ selectorText: '*', style: styleOf(cssText.slice(2, -1)) }]
  }
}

function installSheet(Constructor: unknown): void {
  Reflect.set(globalThis, 'CSSStyleSheet', Constructor)
}

afterEach(() => {
  installSheet(undefined)
})

describe('browser CSS object model', () => {
  it('parses a style rule with the browser parser', () => {
    installSheet(FakeSheet)
    const sheet = parse('*{color: red}')

    expect(sheet.cssRules).toHaveLength(1)
    expect(sheet.cssRules[0]?.selectorText).toBe('*')
    expect(sheet.cssRules[0]?.style?.getPropertyValue('color')).toBe('red')
  })

  it('turns a grouping rule list into an array', () => {
    installSheet(FakeSheet)
    const [group] = parse('@media (min-width: 1px){.a{color: blue}}').cssRules

    expect(Array.isArray(group?.cssRules)).toBe(true)
    expect(group?.cssRules?.[0]?.selectorText).toBe('.a')
  })

  it('refuses a runtime without a constructable stylesheet', () => {
    installSheet(undefined)
    expect(() => parse('*{}')).toThrow('no constructable CSSStyleSheet')
  })
})
