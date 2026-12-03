import type { FontManager } from '#core/text/font/manager'

import { expect, test, useFreshEditor } from '#tests/e2e/fixtures'

const editor = useFreshEditor('/?test&no-chrome&no-rulers')

/**
 * Every face added to the page makes WebKit throw away its style resolver and rebuild it, which
 * walks each `@property` rule across every live animation. A run that loads several faces for new
 * text must therefore reach the page as one change, not one per face.
 */
test('a burst of loaded faces reaches the page as one change', async () => {
  test.setTimeout(60_000)
  const result = await editor.page.evaluate(async () => {
    // The running app's own module instance, found by URL as other font specs do.
    const fontModuleURL = performance
      .getEntriesByType('resource')
      .map((entry) => entry.name)
      .find((url) => url.includes('/packages/core/src/text/font/manager.ts'))
    if (!fontModuleURL) throw new Error('Font manager module not found')
    const { fontManager }: { fontManager: FontManager } = await import(
      /* @vite-ignore */ fontModuleURL
    )
    const data = await fetch('/tests/fixtures/fonts/InterVariable-Latin.ttf').then((response) =>
      response.arrayBuffer()
    )
    // Warm the font pipeline first, so the burst below is only the registrations themselves.
    await fontManager.markLoaded('Batch Probe Warm', 'Regular', data)
    await new Promise((resolve) => {
      setTimeout(resolve, 400)
    })

    const families = ['Batch Probe One', 'Batch Probe Two', 'Batch Probe Three', 'Batch Probe Four']
    const before = document.fonts.size
    await Promise.all(families.map((family) => fontManager.markLoaded(family, 'Regular', data)))
    const immediately = document.fonts.size
    await new Promise((resolve) => {
      setTimeout(resolve, 400)
    })
    const present = new Set([...document.fonts].map((face) => face.family))
    return {
      before,
      immediately,
      later: families.filter((family) => present.has(family)).length
    }
  })

  // The faces wait for the batch window instead of clearing the resolver face by face.
  expect(result.immediately).toBe(result.before)
  expect(result.later).toBe(4)
})
