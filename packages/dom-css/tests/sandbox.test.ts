import { describe, expect, it } from 'bun:test'

import { serializeHTML } from '#dom-css/export/html'
import { jsx } from '#dom-css/import/jsx/core'
import { jsxToDesignDocument } from '#dom-css/import/jsx/runtime'
import { createBrowserCSSRuntime } from '#dom-css/runtime/browser/runtime'
import { sandboxContent } from '#dom-css/runtime/browser/sandbox'
import { Window } from 'happy-dom'

import type { DesignNode } from '@pairdraw/dom-css/export'

/** Markup a code paste can carry: every URL here would be fetched once it is live. */
const PASTED_HTML = [
  '<div style="background-image: url(https://cdn.test/inline.png)">',
  '<img src="https://cdn.test/beacon.gif" alt="beacon">',
  '<img srcset="https://cdn.test/a.png 1x, data:image/png;base64,AA== 2x" src="data:image/png;base64,AA==">',
  '<picture><source srcset="https://cdn.test/c.png 1x"><img src="data:image/png;base64,AA=="></picture>',
  '<iframe src="https://evil.test/frame"></iframe>',
  '<a href="https://example.test/page">link</a>',
  '</div>'
].join('')

/** CSS from a paste's `<style>` block, applied to the styling sandbox beside the markup. */
const PASTED_CSS = [
  '@import url("https://evil.test/theme.css");',
  '@font-face { font-family: Pasted; src: url("https://cdn.test/f.woff2") format("woff2"); }',
  '.card { background-image: url(https://img.test/a.png); filter: url(#blur); }',
  '.ok { background-image: url(data:image/png;base64,AA==); }'
].join('\n')

/** happy-dom's documents implement the DOM the runtime reads, without lib.dom's declarations. */
function isDocument(value: unknown): value is Document {
  return typeof value === 'object' && value !== null && 'documentElement' in value
}

describe('the styling sandbox pasted code reaches', () => {
  const browser = new Window({ url: 'https://pairdraw.test/' })
  const document: unknown = browser.document
  if (!isDocument(document)) throw new Error('happy-dom has no document')
  const runtime = createBrowserCSSRuntime({ document, sandbox: 'iframe' })

  it('holds no fetchable URL, while the design document keeps the asset reference', () => {
    const document = runtime.parseHTML(PASTED_HTML)

    const sandbox = sandboxContent(document, PASTED_CSS)

    // A link address is only read when a person clicks it; everything else would load on insert.
    expect(sandbox.html.replaceAll(/href="[^"]*"/g, '')).not.toMatch(/https?:\/\//)
    expect(sandbox.css).not.toMatch(/https?:\/\//)
    expect(sandbox.css).not.toContain('@import')
    // Structure survives so computed styles pair with the design tree; only sources are gone.
    expect(sandbox.html).toContain('<img')
    // An embedded document becomes a plain box: the sandbox never shows a frame it cannot read.
    expect(sandbox.html).not.toContain('<iframe')
    // Same-document fragments and inline images are not fetches, so they stay.
    expect(sandbox.css).toContain('url(#blur)')
    expect(sandbox.css).toContain('url(data:image/png;base64,AA==)')
    // The importer writes the asset reference from the design element, which is untouched.
    expect(serializeHTML(document)).toContain('https://cdn.test/beacon.gif')
  })

  it('neutralizes image-set strings, which name an image without url()', () => {
    const css = [
      '.a { background-image: image-set("https://cdn.test/a.png" 1x, "https://cdn.test/b.png" 2x); }',
      ".b { background-image: -webkit-image-set('https://cdn.test/c.png' 1x); }",
      '.c { background-image: image-set(url("https://cdn.test/d.png") 1x, "https://cdn.test/e.png" 2x); }',
      '.d { background-image: image-set("data:image/png;base64,AA==" 1x); }'
    ].join('\n')

    const sandbox = sandboxContent({ type: 'document', children: [] }, css)

    expect(sandbox.css).not.toMatch(/https?:\/\//)
    // Every external candidate, including the url() one, is replaced; the inline image stays.
    expect(sandbox.css.match(/data:,/g)).toHaveLength(5)
    expect(sandbox.css).toContain('image-set("data:image/png;base64,AA==" 1x)')
  })

  it('computes styles from the markup the sandbox inserts, not the original', async () => {
    const document = runtime.parseHTML(
      `<div style="background-image: url(https://img.test/a.png)">Hi</div>`
    )

    const styled = await runtime.computeStyles(document, 'div { width: 120px; }')

    expect(styled.children).toHaveLength(1)
    const [div] = styled.children
    if (div?.type !== 'element') throw new Error('expected an element')
    expect(div).toMatchObject({ computedStyle: { width: '120px' } })
    // An inline `url()` is dropped outright rather than rewritten, so the sandbox never loads it.
    expect(div.computedStyle).not.toHaveProperty('background-image')
  })

  it('neutralizes the elements only a JSX paste can bring, since it is not sanitized', async () => {
    const document = await jsxToDesignDocument(
      jsx('div', {
        children: [
          jsx('iframe', { src: 'https://evil.test/frame' }),
          jsx('img', { src: 'https://cdn.test/jsx.png', srcSet: 'https://cdn.test/a.png 1x' }),
          jsx('link', { rel: 'stylesheet', href: 'https://cdn.test/app.css' }),
          jsx('a', { href: 'https://example.test/page', children: 'link' })
        ]
      })
    )

    const sandbox = sandboxContent(document, '')

    expect(sandbox.html.replaceAll(/href="[^"]*"/g, '')).not.toMatch(/https?:\/\//)
    expect(sandbox.html).not.toContain('<iframe')
    expect(sandbox.html).toContain('<link rel="stylesheet"')
    expect(sandbox.html).toContain('href="https://example.test/page"')
  })
})

describe('escaped and nested CSS in a JSX paste', () => {
  const styled = (body: string | DesignNode | DesignNode[]) =>
    jsxToDesignDocument(
      jsx('div', { children: [jsx('style', { children: body }), jsx('div', { children: 'x' })] })
    )

  it('keeps only the text children of a style element', async () => {
    const block = 'div { background: url(https://evil.test/a.png); color: red; }'
    const document = await styled(jsx('b', { children: block }))
    const nested = await styled(jsx('style', { children: block }))

    for (const pasted of [document, nested]) {
      const sandbox = sandboxContent(pasted, '')
      expect(sandbox.html).not.toContain('evil.test')
    }
  })

  it('drops escaped and commented url() from style text', async () => {
    const css = [
      String.raw`div { background: u\72l(https://evil.test/d.png); color: blue; }`,
      String.raw`div { background: u/**/rl(https://evil.test/c.png); }`,
      String.raw`div { background: \75rl(https://evil.test/u.png); }`,
      String.raw`div { background: URL(https://evil.test/upper.png); }`
    ].join('\n')
    const sandbox = sandboxContent(await styled(css), '')

    expect(sandbox.html).not.toContain('evil.test')
  })

  it('drops escaped url() from inline styles and style attributes', async () => {
    const element = jsx('div', {
      style: { background: String.raw`u\72l(https://evil.test/e.png)`, color: 'red' },
      children: 'x'
    })
    if (Array.isArray(element) || element.type !== 'element') throw new Error('expected an element')
    element.attrs.style = 'background: URL("https://evil.test/f.png"); color: red'
    const document = await jsxToDesignDocument(element)
    const sandbox = sandboxContent(document, '')

    expect(sandbox.html).not.toContain('evil.test')
    expect(sandbox.html).toContain('red')
  })

  it('drops escaped image-set() and @import from style text', async () => {
    const css = [
      String.raw`div { background-image: \69mage-set("https://evil.test/g.png" 1x); }`,
      `.a { background: image-set("data:image/png;base64,AA==" 1x); }`,
      String.raw`@\69mport url("https://evil.test/theme.css");`,
      String.raw`.b { color: green; }`
    ].join('\n')
    const sandbox = sandboxContent(await styled(css), '')

    expect(sandbox.html).not.toContain('evil.test')
    expect(sandbox.html).toContain('green')
  })
})

describe('resources that load nothing stay in the styling sandbox', () => {
  it('keeps a data URL and a quoted semicolon in a style attribute', async () => {
    const document = {
      type: 'document' as const,
      children: [
        {
          type: 'element' as const,
          tagName: 'div',
          attrs: {
            style: 'background-image:url(data:image/png;base64,AA==);content:"a;b";color:red'
          },
          children: [{ type: 'text' as const, text: 'x' }]
        }
      ]
    }
    const sandbox = sandboxContent(document, '')
    expect(sandbox.html).toContain('url(data:image/png;base64,AA==)')
    expect(sandbox.html).toContain('a;b')
    expect(sandbox.html).toContain('color:red')
  })

  it('keeps an inline style data URL', async () => {
    const document = await jsxToDesignDocument(
      jsx('div', {
        style: { backgroundImage: 'url(data:image/png;base64,AA==)', color: 'red' },
        children: 'x'
      })
    )
    const sandbox = sandboxContent(document, '')
    expect(sandbox.html).toContain('url(data:image/png;base64,AA==)')
  })

  it('keeps a same-document paint in an SVG attribute', async () => {
    const document = await jsxToDesignDocument(
      jsx('svg', { children: jsx('rect', { fill: 'url(#g)', width: '10', height: '10' }) })
    )
    const sandbox = sandboxContent(document, '')
    expect(sandbox.html).toContain('url(#g)')
  })

  it('still drops an external paint in each channel', async () => {
    const document = await jsxToDesignDocument(
      jsx('div', {
        style: { backgroundImage: 'url(https://evil.test/e.png)' },
        attrs: { style: 'background-image:url(https://evil.test/a.png)' },
        children: jsx('svg', { children: jsx('rect', { fill: 'url(https://evil.test/f.svg)' }) })
      } as never)
    )
    const sandbox = sandboxContent(document, '')
    expect(sandbox.html).not.toContain('evil.test')
  })
})
