import { describe, expect, it, mock, test } from 'bun:test'
import { readFileSync } from 'node:fs'

import { Window } from 'happy-dom'
import { decode } from 'js-base64'

import { readCodeDocument, type PasteCodeKind } from '@pairdraw/core/io/formats/code'
import { CodeTooLargeError } from '@pairdraw/dom-css'
import { filesMessages } from '@pairdraw/vue/i18n'

import { safeMarkupForStyling } from '@/app/code/code-styler'
import { isCodeText, pasteCodeText, type CodeBuilder } from '@/app/editor/clipboard/paste/code'
import { isLayerText, pasteTextOrLayer } from '@/app/editor/clipboard/paste/content'
import { createEditorStore } from '@/app/editor/session/create'
import { toast } from '@/app/shell/ui'

import { testPath } from '#tests/helpers/paths'

function fixture(name: string): string {
  return readFileSync(testPath('fixtures', 'paste-code', name), 'utf8')
}

function topLevelLayers(store: ReturnType<typeof createEditorStore>) {
  return store.graph.getChildren(store.state.currentPageId)
}

/** A builder that cannot draw the paste, as a syntax error or a refused source would be. */
function failingBuilder(): CodeBuilder {
  return async () => {
    throw new Error('the reader cannot draw this')
  }
}

function withErrorToast(run: () => Promise<void>) {
  const error = mock((_message: string) => 0)
  const original = toast.error
  toast.error = error
  return run()
    .finally(() => {
      toast.error = original
    })
    .then(() => error)
}

describe('routing a pasted text', () => {
  it('reads a component or markup paste as layers of its own', () => {
    const jsx = fixture('paper-tailwind.tsx')
    expect(isCodeText(jsx)).toBe(true)
    expect(isLayerText(jsx)).toBe(true)
    expect(isLayerText(fixture('plain-changelog.html'))).toBe(true)
  })

  it('routes markup past the size ceiling to the refusal, not to a text layer', () => {
    const huge = `<div class="p-4">${'x'.repeat(210_000)}</div>`
    expect(isLayerText(huge)).toBe(true)
  })

  it('leaves prose, plain code, and stylesheets as text', () => {
    for (const name of ['negative-prose.txt', 'negative-typescript.txt', 'negative-css-only.css']) {
      const text = fixture(name)
      expect(isCodeText(text)).toBe(false)
      expect(isLayerText(text)).toBe(false)
    }
  })
})

describe('a code paste that cannot draw its layers', () => {
  test('lands as one text layer instead of nothing', async () => {
    const store = createEditorStore()
    const text = '<div className="p-4">Hello</div>'

    const pasted = await pasteTextOrLayer(store, text, undefined, { build: failingBuilder() })

    expect(pasted).toBe(true)
    const layers = topLevelLayers(store)
    expect(layers).toHaveLength(1)
    expect(layers[0]?.type).toBe('TEXT')
    expect(layers[0]?.text).toBe(text)
  })

  test('refuses a paste above the size it reads, with a toast, and pastes no text', async () => {
    const store = createEditorStore()
    const huge = '<div>hello</div>'.repeat(20_000)
    const build = mock(failingBuilder())

    const error = await withErrorToast(async () => {
      expect(await pasteTextOrLayer(store, huge, undefined, { build })).toBe(true)
    })

    expect(error).toHaveBeenCalledWith(filesMessages.get().codePasteTooLarge)
    expect(build).not.toHaveBeenCalled()
    expect(topLevelLayers(store)).toEqual([])
  })

  test('refuses a paste that draws too many layers, with the same toast', async () => {
    const store = createEditorStore()
    const build: CodeBuilder = async () => {
      throw new CodeTooLargeError('too many layers')
    }

    const error = await withErrorToast(async () => {
      expect(await pasteTextOrLayer(store, '<div/>', undefined, { build })).toBe(true)
    })

    expect(error).toHaveBeenCalledWith(filesMessages.get().codePasteTooLarge)
    expect(topLevelLayers(store)).toEqual([])
  })
})

describe('Paste as code', () => {
  test('forces the code pipeline when detection would keep the text as text', async () => {
    const store = createEditorStore()
    const layers = await readCodeDocument('<div class="p-4">Forced</div>')
    const build = mock(async (_code: string, _tokens: unknown, _kind: PasteCodeKind) => ({
      graph: layers.graph,
      report: layers.report
    }))

    const text = '.card { color: red; }'
    expect(isCodeText(text)).toBe(false)
    expect(await pasteCodeText(store, text, undefined, { force: true, build })).toBe(true)

    expect(build).toHaveBeenCalledTimes(1)
    expect(build.mock.calls[0]?.[2]).toBe('html')
    expect(topLevelLayers(store)).toHaveLength(1)
  })

  test('leaves text alone when it is not forced', async () => {
    const store = createEditorStore()
    const build = mock(failingBuilder())

    expect(await pasteCodeText(store, '.card { color: red; }', undefined, { build })).toBe(false)
    expect(build).not.toHaveBeenCalled()
  })
})

describe('plain HTML pasted as code', () => {
  const window = new Window({ url: 'https://pairdraw.test/' })
  const descriptor = Object.getOwnPropertyDescriptor(globalThis, 'DOMParser')

  function installDOM() {
    Object.defineProperty(globalThis, 'DOMParser', {
      value: window.DOMParser,
      configurable: true,
      writable: true
    })
  }

  function restoreDOM() {
    if (descriptor) Object.defineProperty(globalThis, 'DOMParser', descriptor)
    else Reflect.deleteProperty(globalThis, 'DOMParser')
  }

  test('drops scripts, handlers, script URLs, frames, and imports before styling', () => {
    installDOM()
    try {
      const scheme = ['java', 'script', ':'].join('')
      const html = [
        '<script>alert("script")</script>',
        '<div onclick="alert(\'handler\')">',
        `<a href="${scheme}alert('link')">link</a>`,
        `<img src="${scheme}alert('image')" onerror="alert('error')">`,
        '<iframe src="https://evil.test/frame"></iframe>',
        '<style>@import url("https://evil.test/theme.css"); .card { color: red; }</style>',
        '<p class="card">Kept</p>',
        '</div>'
      ].join('')

      const sanitized = safeMarkupForStyling(html)

      expect(sanitized).not.toContain('<script')
      expect(sanitized).not.toContain('onclick')
      expect(sanitized).not.toContain('onerror')
      expect(sanitized).not.toContain(scheme)
      expect(sanitized).not.toContain('<iframe')
      expect(sanitized).not.toContain('@import')
      expect(sanitized).toContain('class="card"')
      expect(sanitized).toContain('Kept')
    } finally {
      restoreDOM()
    }
  })
  test('removes a url property written with an escape or a comment, keeping the rest', () => {
    installDOM()
    try {
      const escaped = 'u\\72l'
      const html = [
        `<style>.a { background: ${escaped}(https://evil.test/a(1).png); color: red; }</style>`,
        '<style>.b { background: url/**/(https://evil.test/b.png); color: blue; }</style>',
        '<style>.c { color: green; font-weight: 600; }</style>',
        '<p class="a b c">x</p>'
      ].join('')
      const sanitized = safeMarkupForStyling(html)
      expect(sanitized).not.toContain('http')
      expect(sanitized).toContain('color: red')
      expect(sanitized).toContain('color: blue')
      expect(sanitized).toContain('color: green')
      expect(sanitized).toContain('font-weight: 600')
    } finally {
      restoreDOM()
    }
  })

  test('removes an escaped url property from an inline style and keeps the rest', () => {
    installDOM()
    try {
      const escaped = 'u\\72l'
      const html = `<div style="background-image: ${escaped}(https://evil.test/a(1).png); color: red">x</div>`
      const sanitized = safeMarkupForStyling(html)
      expect(sanitized).not.toContain('http')
      expect(sanitized).toContain('color: red')
    } finally {
      restoreDOM()
    }
  })

  test('removes a url() that hides parentheses, keeping the rule’s other declarations', () => {
    installDOM()
    try {
      const html = [
        "<style>.a { background: url('https://evil.test/a(1).png'); color: red; }</style>",
        '<style>.b { color: blue; }</style>',
        '<p class="a b">x</p>'
      ].join('')
      const sanitized = safeMarkupForStyling(html)
      expect(sanitized).not.toContain('http')
      expect(sanitized).not.toContain('url(')
      expect(sanitized).toContain('color: red')
      expect(sanitized).toContain('color: blue')
    } finally {
      restoreDOM()
    }
  })

  test('clears a url-valued inline property even with parentheses in the address', () => {
    installDOM()
    try {
      const html =
        '<div style="background-image: url(https://evil.test/a(1).png); color: red">x</div>' +
        '<div style="color: green">y</div>'
      const sanitized = safeMarkupForStyling(html)
      expect(sanitized).not.toContain('http')
      expect(sanitized).not.toContain('url(')
      // The url-bearing element fails closed; a plain inline style survives.
      expect(sanitized).toContain('color: green')
    } finally {
      restoreDOM()
    }
  })

  test('keeps a group rule when a url() sits inside it', () => {
    installDOM()
    const original = Object.getOwnPropertyDescriptor(globalThis, 'CSSStyleSheet')
    class FakeDeclaration {
      private items: Map<string, string>
      constructor(entries: Record<string, string>) {
        this.items = new Map(Object.entries(entries))
      }
      get length() {
        return this.items.size
      }
      item(index: number) {
        return [...this.items.keys()][index] ?? ''
      }
      getPropertyValue(name: string) {
        return this.items.get(name) ?? ''
      }
      removeProperty(name: string) {
        const value = this.items.get(name) ?? ''
        this.items.delete(name)
        return value
      }
      toString() {
        return [...this.items].map(([name, value]) => `${name}: ${value};`).join(' ')
      }
    }
    class FakeStyleRule {
      style: FakeDeclaration
      constructor(
        private selector: string,
        entries: Record<string, string>
      ) {
        this.style = new FakeDeclaration(entries)
      }
      get cssText() {
        return `${this.selector} { ${this.style.toString()} }`
      }
    }
    class FakeGroupRule {
      cssRules: FakeStyleRule[]
      constructor(
        private header: string,
        rules: FakeStyleRule[]
      ) {
        this.cssRules = rules
      }
      get cssText() {
        return `${this.header} { ${this.cssRules.map((rule) => rule.cssText).join(' ')} }`
      }
    }
    class FakeSheet {
      cssRules: unknown[] = []
      replaceSync() {
        this.cssRules = [
          new FakeGroupRule('@media (min-width: 600px)', [
            new FakeStyleRule('.a', { background: 'url(https://evil.test/x.png)', color: 'red' })
          ]),
          new FakeStyleRule('.b', { color: 'blue' })
        ]
      }
    }
    Object.defineProperty(globalThis, 'CSSStyleSheet', {
      configurable: true,
      writable: true,
      value: FakeSheet
    })
    try {
      const html =
        '<style>@media (min-width: 600px) { .a { background: url(https://evil.test/x.png); color: red; } }</style><p class="a">x</p>'
      const sanitized = safeMarkupForStyling(html)
      expect(sanitized).not.toContain('http')
      expect(sanitized).not.toContain('url(')
      expect(sanitized).toContain('@media (min-width: 600px)')
      expect(sanitized).toContain('color: red')
    } finally {
      if (original) Object.defineProperty(globalThis, 'CSSStyleSheet', original)
      else Reflect.deleteProperty(globalThis, 'CSSStyleSheet')
      restoreDOM()
    }
  })

  test('keeps a stylesheet the CSSOM cannot construct', () => {
    installDOM()
    const original = Object.getOwnPropertyDescriptor(globalThis, 'CSSStyleSheet')
    class ThrowingSheet {
      replaceSync() {
        throw new Error('this browser refuses constructed sheets')
      }
    }
    Object.defineProperty(globalThis, 'CSSStyleSheet', {
      configurable: true,
      writable: true,
      value: ThrowingSheet
    })
    try {
      const html =
        '<style>.x { background: url(https://evil.test/x.png); color: red; font-weight: 600; }</style><p class="x">x</p>'
      const sanitized = safeMarkupForStyling(html)
      expect(sanitized).not.toContain('http')
      expect(sanitized).toContain('color: red')
      expect(sanitized).toContain('font-weight: 600')
    } finally {
      if (original) Object.defineProperty(globalThis, 'CSSStyleSheet', original)
      else Reflect.deleteProperty(globalThis, 'CSSStyleSheet')
      restoreDOM()
    }
  })

  test('neutralizes image addresses for the styling pass', () => {
    installDOM()
    try {
      const html = [
        '<img src="https://cdn.test/a.png">',
        '<div style="background-image: url(https://cdn.test/b.png)">x</div>',
        '<style>.c { background-image: url("https://img.test/c.png"); color: red; }</style>'
      ].join('')
      const sanitized = safeMarkupForStyling(html)
      expect(sanitized).not.toContain('http')
      const encoded = /data-image-source-b64="([^"]+)"/.exec(sanitized)?.[1]
      expect(decode(encoded ?? '')).toBe('https://cdn.test/a.png')
      // The url() declaration goes, the block's colour stays.
      expect(sanitized).toContain('color: red')
    } finally {
      restoreDOM()
    }
  })
})
