import { describe, expect, it } from 'bun:test'

import { createBrowserCSSRuntime } from '#dom-css/runtime/browser/runtime'
import { Window } from 'happy-dom'

function isDocument(value: unknown): value is Document {
  return typeof value === 'object' && value !== null && 'documentElement' in value
}

function documentOf(): Document {
  const browser = new Window({ url: 'https://pairdraw.test/' })
  const document: unknown = browser.document
  if (!isDocument(document)) throw new Error('happy-dom has no document')
  return document
}

describe('the browser CSS runtime and grid layout', () => {
  it('computes the tracks and placement an HTML paste carries', async () => {
    const runtime = createBrowserCSSRuntime({ document: documentOf(), sandbox: 'iframe' })
    const document = runtime.parseHTML(
      '<div style="display:grid;grid-template-columns:1fr 1fr;grid-template-rows:40px;gap:8px;width:600px">' +
        '<div style="grid-column:span 2">wide</div><div>a</div><div>b</div></div>'
    )

    const styled = await runtime.computeStyles(document)
    const [grid] = styled.children
    if (grid?.type !== 'element') throw new Error('expected an element')
    const [cell] = grid.children
    if (cell?.type !== 'element') throw new Error('expected an element')
    expect(grid.computedStyle?.['display']).toBe('grid')
    expect(grid.computedStyle?.['grid-template-columns']).toContain('1fr')
    expect(grid.computedStyle?.['grid-template-rows']).toContain('40px')
    expect(cell.computedStyle?.['grid-column']).toContain('span 2')
  })
})
