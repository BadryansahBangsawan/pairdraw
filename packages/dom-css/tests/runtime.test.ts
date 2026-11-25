import { describe, expect, it } from 'bun:test'

import { exportHTMLBundle } from '#dom-css/export/bundle'
import { serializeHTML } from '#dom-css/export/html'

import { createCSSRuntime, createHeadlessCSSRuntime } from '../src/index'
import { cardDocument, TEST_COLORS } from './helpers'

describe('@pairdraw/dom-css runtime', () => {
  it('serializes DesignDOM as HTML', () => {
    expect(serializeHTML(cardDocument)).toContain('<article class="card">')
    expect(serializeHTML(cardDocument)).toContain('Pairdraw')
  })

  it('keeps images with invalid Base64 inline instead of extracting them', async () => {
    const src = 'data:image/png;base64,A!QID'
    const bundle = await exportHTMLBundle(
      {
        type: 'document',
        children: [{ type: 'element', tagName: 'img', attrs: { src }, children: [] }]
      },
      { html: 'standalone', assets: 'external' }
    )
    const page = bundle.files.find((file) => file.path === bundle.entrypoint)

    expect(bundle.files.some((file) => file.path.includes('/images/'))).toBe(false)
    expect(String(page?.content)).toContain(src)
  })

  it('serializes inline styles as Tailwind classes when requested', () => {
    const html = serializeHTML(
      {
        type: 'document',
        children: [
          {
            type: 'element',
            tagName: 'section',
            attrs: { class: 'card' },
            inlineStyle: {
              display: 'flex',
              padding: '16px',
              gap: '8px',
              'background-color': 'white'
            },
            children: [{ type: 'text', text: 'Pairdraw' }]
          }
        ]
      },
      { style: 'tailwind' }
    )

    expect(html).toBe('<section class="card flex p-4 gap-2 bg-white">Pairdraw</section>')
  })

  it('exports standalone HTML documents when requested', async () => {
    const bundle = await exportHTMLBundle(cardDocument, { html: 'standalone' })
    const html = String(bundle.files[0]?.content)

    expect(html).toContain('<!doctype html>')
    expect(html).toContain('data-pairdraw-html="standalone"')
    expect(html).toContain('Pairdraw')
    expect(html).not.toContain('@tailwindcss/browser@4')
  })

  it('precompiles Tailwind CSS for standalone Tailwind HTML', async () => {
    const bundle = await exportHTMLBundle(cardDocument, { html: 'standalone', style: 'tailwind' })
    const html = String(bundle.files[0]?.content)

    expect(html).toContain('<style>')
    expect(html).not.toContain('@tailwindcss/browser@4')
  })

  it('uses the headless runtime outside browser contexts', () => {
    const runtime = createCSSRuntime()

    expect(runtime.kind).toBe('headless')
    expect(runtime.serializeHTML(cardDocument)).toContain('Pairdraw')
  })

  it('parses HTML with inline styles', () => {
    const runtime = createHeadlessCSSRuntime()
    const document = runtime.parseHTML(
      '<section class="card" style="width: 320px; color: rgb(17, 24, 39)">Pairdraw</section>'
    )
    const section = document.children[0]

    expect(section?.type).toBe('element')
    if (section?.type !== 'element') return
    expect(section.tagName).toBe('section')
    expect(section.attrs.class).toBe('card')
    expect(section.inlineStyle?.width).toBe('320px')
    expect(section.inlineStyle?.color).toBe('rgb(17, 24, 39)')
    expect(section.children[0]).toEqual({ type: 'text', text: 'Pairdraw' })
  })

  it('parses inline style values with embedded semicolons', () => {
    const runtime = createHeadlessCSSRuntime()
    const document = runtime.parseHTML(
      '<section style="background-image: url(\'data:image/svg+xml;utf8,<svg></svg>\'); width: 320px">Pairdraw</section>'
    )
    const section = document.children[0]

    expect(section?.type).toBe('element')
    if (section?.type !== 'element') return
    expect(section.inlineStyle?.['background-image']).toBe(
      "url('data:image/svg+xml;utf8,<svg></svg>')"
    )
    expect(section.inlineStyle?.width).toBe('320px')
  })

  it('applies the universal selector below any tag or class', async () => {
    const runtime = createHeadlessCSSRuntime()
    const parsed = runtime.parseHTML('<div class="card"><p>Text</p></div>')
    const document = await runtime.computeStyles(
      parsed,
      `*, ::before, ::after { box-sizing: border-box; margin: 0; }
       p { margin: 4px; }`
    )
    const card = document.children[0]
    expect(card?.type).toBe('element')
    if (card?.type !== 'element') return
    expect(card.computedStyle?.['box-sizing']).toBe('border-box')
    const text = card.children.find((child) => child.type === 'element')
    expect(text?.type === 'element' ? text.computedStyle?.margin : undefined).toBe('4px')
  })

  it('matches a class whose name Tailwind escapes, as an arbitrary value is', async () => {
    const runtime = createHeadlessCSSRuntime()
    const parsed = runtime.parseHTML('<div class="w-[1024px] bg-[#4F46E5] md:flex-row">Box</div>')
    const document = await runtime.computeStyles(
      parsed,
      `.w-\\[1024px\\] { width: 1024px; }
       .bg-\\[\\#4F46E5\\] { background-color: #4F46E5; }
       .md\\:flex-row { flex-direction: row; }`
    )
    const box = document.children[0]
    expect(box?.type).toBe('element')
    if (box?.type !== 'element') return
    expect(box.computedStyle?.width).toBe('1024px')
    expect(box.computedStyle?.['background-color']).toBe('#4F46E5')
    expect(box.computedStyle?.['flex-direction']).toBe('row')
  })

  it('lets the later declaration of a side win, whether it is logical or physical', async () => {
    const runtime = createHeadlessCSSRuntime()
    const parsed = runtime.parseHTML('<div class="a">A</div><div class="b">B</div>')
    const document = await runtime.computeStyles(
      parsed,
      `.a { padding-left: 4px; padding-inline: 12px; }
       .b { padding: 8px; padding-left: 2px; }`
    )
    const [a, b] = document.children
    expect(a?.type === 'element' ? a.computedStyle?.['padding-left'] : undefined).toBe('12px')
    expect(b?.type === 'element' ? b.computedStyle?.['padding-left'] : undefined).toBe('2px')
  })

  it('falls back to the var() fallback when the custom property is undefined', async () => {
    const runtime = createHeadlessCSSRuntime()
    const parsed = runtime.parseHTML(
      '<div class="a">A</div><div style="padding-left: var(--missing, 6px)">B</div>'
    )
    const document = await runtime.computeStyles(
      parsed,
      ':root { --known: 3px; } .a { padding-left: var(--missing, 8px); margin-left: var(--known, 9px); }'
    )
    const [a, b] = document.children
    expect(a?.type === 'element' ? a.computedStyle?.['padding-left'] : undefined).toBe('8px')
    expect(a?.type === 'element' ? a.computedStyle?.['margin-left'] : undefined).toBe('3px')
    expect(b?.type === 'element' ? b.computedStyle?.['padding-left'] : undefined).toBe('6px')
  })

  it('resolves a var() fallback that holds parentheses or another var()', async () => {
    const runtime = createHeadlessCSSRuntime()
    const parsed = runtime.parseHTML('<div class="a">A</div>')
    const document = await runtime.computeStyles(
      parsed,
      ':root { --b: 4px; } .a { width: var(--a, calc(1px + 2px)); padding-left: var(--a, var(--c, 5px)); margin-left: var(--a, var(--b, 1px)); }'
    )
    const [a] = document.children
    const style = a?.type === 'element' ? a.computedStyle : undefined
    expect(style?.width).toBe('calc(1px + 2px)')
    expect(style?.['padding-left']).toBe('5px')
    expect(style?.['margin-left']).toBe('4px')
  })

  it('matches selectors that mix child and descendant combinators', async () => {
    const runtime = createHeadlessCSSRuntime()
    const parsed = runtime.parseHTML(
      '<div class="a"><div class="b"><p><span class="c">A</span></p></div></div><div class="b"><span class="c">B</span></div>'
    )
    const document = await runtime.computeStyles(parsed, '.a > .b .c { margin-left: 7px; }')
    const [a, b] = document.children
    const inner = (node: (typeof document.children)[number] | undefined): string | undefined => {
      let current = node
      while (current?.type === 'element' && current.children.length > 0) {
        if (current.attrs.class === 'c') return current.computedStyle?.['margin-left']
        current = current.children.find((child) => child.type === 'element')
      }
      return undefined
    }
    expect(inner(a)).toBe('7px')
    expect(inner(b)).toBeUndefined()
  })

  it('resolves custom properties declared on any rule, scoped to the matching subtree', async () => {
    const runtime = createHeadlessCSSRuntime()
    const parsed = runtime.parseHTML(
      '<span class="box">A</span><div class="light"><p class="t">B</p></div><div class="dark"><p class="t">C</p></div>'
    )
    const document = await runtime.computeStyles(
      parsed,
      `.box { --c: #ff0000; } .box { color: var(--c); }
       .light { --fg: #ffffff; } .dark { --fg: #000000; } .t { color: var(--fg); }`
    )
    const [box, light, dark] = document.children
    const textColor = (node: (typeof document.children)[number] | undefined) => {
      const text = node?.type === 'element' ? node.children[0] : undefined
      return text?.type === 'element' ? text.computedStyle?.color : undefined
    }
    expect(box?.type === 'element' ? box.computedStyle?.color : undefined).toBe('#ff0000')
    expect(textColor(light)).toBe('#ffffff')
    expect(textColor(dark)).toBe('#000000')
  })

  it('inherits :root properties without applying box properties to every top-level element', async () => {
    const runtime = createHeadlessCSSRuntime()
    const parsed = runtime.parseHTML('<div class="a">A</div><p>B</p>')
    const document = await runtime.computeStyles(
      parsed,
      ':root { color: #ff0000; padding: 8px; } .a { color: #0000ff; }'
    )
    const [a, p] = document.children
    expect(a?.type === 'element' ? a.computedStyle?.color : undefined).toBe('#0000ff')
    expect(p?.type === 'element' ? p.computedStyle?.color : undefined).toBe('#ff0000')
    expect(p?.type === 'element' ? p.computedStyle?.['padding-top'] : undefined).toBeUndefined()
  })

  it('resolves a calc() product whichever side carries the length', async () => {
    const runtime = createHeadlessCSSRuntime()
    const parsed = runtime.parseHTML('<div class="a">A</div>')
    const document = await runtime.computeStyles(
      parsed,
      '.a { width: calc(2 * 10px); height: calc(10px * 3); min-width: calc(2 * 1rem); }'
    )
    const style = document.children[0]?.type === 'element' ? document.children[0].computedStyle : {}
    expect(style?.width).toBe('20px')
    expect(style?.height).toBe('30px')
    expect(style?.['min-width']).toBe('32px')
  })

  it('scores *.card like .card, so the later rule wins', async () => {
    const runtime = createHeadlessCSSRuntime()
    const parsed = runtime.parseHTML('<div class="card">A</div>')
    const document = await runtime.computeStyles(
      parsed,
      '*.card { color: #0000ff; } .card { color: #ff0000; }'
    )
    const card = document.children[0]
    expect(card?.type === 'element' ? card.computedStyle?.color : undefined).toBe('#ff0000')
  })

  it('computes selector specificity, inheritance, and shorthands', async () => {
    const runtime = createHeadlessCSSRuntime()
    const parsed = runtime.parseHTML(`
      <article id="hero" class="card featured">
        <header><h1 class="title">Pairdraw</h1></header>
      </article>
    `)
    const document = await runtime.computeStyles(
      parsed,
      `
        article { color: ${TEST_COLORS.slate900}; padding: 8px 16px; }
        .card { width: 300px; color: ${TEST_COLORS.slate700}; }
        article.card > header { gap: 12px; }
        .card .title { font-size: 24px; }
        #hero { width: 320px; background: white; }
      `
    )
    const card = document.children[0]

    expect(card?.type).toBe('element')
    if (card?.type !== 'element') return
    expect(card.computedStyle?.width).toBe('320px')
    expect(card.computedStyle?.color).toBe(TEST_COLORS.slate700)
    expect(card.computedStyle?.['padding-right']).toBe('16px')

    const header = card.children.find((child) => child.type === 'element')
    expect(header?.type).toBe('element')
    if (header?.type !== 'element') return
    expect(header.computedStyle?.gap).toBe('12px')
    expect(header.computedStyle?.color).toBe(TEST_COLORS.slate700)
  })
})
