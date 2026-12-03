import type { FontManager } from '#core/text/font/manager'

import { expect, test } from '#tests/e2e/fixtures'
import { CanvasHelper } from '#tests/helpers/canvas'
import { trackFontModuleResources } from '#tests/helpers/fonts/runtime'

test.beforeEach(async ({ page }) => {
  await trackFontModuleResources(page)
})

/**
 * Every face added to the page makes WebKit throw away its style resolver and rebuild it, which
 * walks each `@property` rule across every live animation. A run that loads several faces for new
 * text must therefore reach the page as one change, not one per face.
 */
test('a burst of loaded faces reaches the page as one change', async ({ page }) => {
  test.setTimeout(60_000)
  await page.goto('/?test&no-chrome&no-rulers')
  await new CanvasHelper(page).waitForInit()

  const result = await page.evaluate(async () => {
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

    const families = ['Batch Probe One', 'Batch Probe Two', 'Batch Probe Three', 'Batch Probe Four']
    // Time each face from its load finishing to its add. A batched add waits for the window first;
    // an unbatched one lands in the same task as the load, so this is zero.
    const loadedAt = new WeakMap<FontFace, number>()
    const adds: Array<{ family: string; waitedMs: number }> = []
    const fontSet = document.fonts
    const originalLoad = FontFace.prototype.load
    const originalAdd = fontSet.add
    try {
      FontFace.prototype.load = function (this: FontFace) {
        const loading = originalLoad.call(this)
        void loading.then(() => loadedAt.set(this, performance.now()))
        return loading
      }
      fontSet.add = function (this: FontFaceSet, face: FontFace) {
        if (families.includes(face.family)) {
          const loaded = loadedAt.get(face)
          adds.push({
            family: face.family,
            waitedMs: loaded === undefined ? -1 : performance.now() - loaded
          })
        }
        return originalAdd.call(this, face)
      }

      await Promise.all(families.map((family) => fontManager.markLoaded(family, 'Regular', data)))
      // Poll until every face has reached the page, so the sizes below are not read mid-load.
      const pause = (ms: number) => {
        const { promise, resolve } = Promise.withResolvers<undefined>()
        setTimeout(resolve, ms)
        return promise
      }
      const deadline = performance.now() + 5000
      while (adds.length < families.length && performance.now() < deadline) await pause(10)
      const present = [...document.fonts]
        .map((face) => face.family)
        .filter((family) => families.includes(family))
      return { families, adds: [...adds], present }
    } finally {
      FontFace.prototype.load = originalLoad
      fontSet.add = originalAdd
    }
  })

  expect(result.present).toHaveLength(result.families.length)
  expect(result.adds).toHaveLength(result.families.length)
  // The faces wait for the batch window after loading instead of clearing the resolver face by
  // face; without batching each add follows its own load within the same task.
  for (const add of result.adds) expect(add.waitedMs).toBeGreaterThanOrEqual(80)
})
