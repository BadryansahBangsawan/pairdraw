import { Buffer } from 'node:buffer'

import type { Page } from '@playwright/test'

import type { FontManager } from '#core/text/font/manager'

import { expect, test } from '#tests/e2e/fixtures'
import { CanvasHelper } from '#tests/helpers/canvas'
import { mockFontsource } from '#tests/helpers/fonts/fontsource'
import { trackFontModuleResources } from '#tests/helpers/fonts/runtime'

/**
 * One painted case per writing system, pinned as a committed PNG. The fonts are the repository's
 * fixtures, registered by hand before the paint, so the image never depends on the network or the
 * host's installed fonts.
 *
 * `NotoSansDevanagari-Test.ttf` (18.6 KB) and `NotoSansThai-Test.ttf` (7.6 KB) were cut from Noto
 * Sans with fonttools' recommended glyphs and every layout feature, so conjuncts and matras still
 * shape; the Arabic and CJK files come with the existing font tests (`NotoSansCJK-Test.otf`
 * subsets only the characters used by `cjk-rendering-visual.spec.ts`).
 */
const ARABIC = 'مرحبا بالعالم'
const DEVANAGARI = 'क्ष कि नमस्ते'
const THAI = 'ภาษาไทยภาษาไทยภาษาไทย'
const CJK = '日本語かなカナ'
const MIXED = 'Hello مرحبا 123'

async function openEditor(page: Page): Promise<void> {
  // The font manager's module URL is read from resource timing, whose buffer has to be raised first.
  await trackFontModuleResources(page)
  // Fixture fonts arrive by hand; a remote font must not race them.
  await mockFontsource(page, [])
  await page.goto('/?test&no-chrome&no-rulers')
  const canvas = new CanvasHelper(page)
  await canvas.waitForInit()
  await page.evaluate(() => {
    const store = window.pairdraw?.getStore?.()
    if (!store) throw new Error('Pairdraw store not initialized')
    const pageNode = store.graph.getNode(store.state.currentPageId)
    for (const id of pageNode?.childIds.slice() ?? []) store.graph.deleteNode(id)
    store.clearSelection()
    store.requestRender()
  })
}

test('international text paints each script as its own snapshot', async ({ page }) => {
  await openEditor(page)

  const shots = await page.evaluate(
    async ({
      arabic,
      devanagari,
      thai,
      cjk,
      mixed
    }: {
      arabic: string
      devanagari: string
      thai: string
      cjk: string
      mixed: string
    }) => {
      const store = window.pairdraw?.getStore?.()
      if (!store?.renderer) throw new Error('Pairdraw renderer not initialized')
      // The app's module URL is runtime-selected (Vite gives it a hash), so this cannot be a
      // static import from the spec.
      const moduleURL = performance
        .getEntriesByType('resource')
        .map((entry) => entry.name)
        .find((url) => url.includes('/packages/core/src/text/font/manager.ts'))
      if (!moduleURL) throw new Error('Active font manager module not found')
      const { fontManager } = (await import(/* @vite-ignore */ moduleURL)) as {
        fontManager: FontManager
      }
      const fixtures = [
        ['Noto Sans CJK SC', '/tests/fixtures/fonts/NotoSansCJK-Test.otf'],
        ['Noto Naskh Arabic', '/tests/fixtures/fonts/NotoNaskhArabic-Regular.ttf'],
        ['Noto Sans Devanagari', '/tests/fixtures/fonts/NotoSansDevanagari-Test.ttf'],
        ['Noto Sans Thai', '/tests/fixtures/fonts/NotoSansThai-Test.ttf']
      ] as const
      await Promise.all(
        fixtures.map(async ([family, path]) => {
          const bytes = await fetch(path).then((response) => response.arrayBuffer())
          await fontManager.markLoaded(family, 'Regular', bytes)
        })
      )
      fontManager.setCJKFallbackFamily('Noto Sans CJK SC')
      fontManager.setLetterFallbackFamily('arabic', 'Noto Naskh Arabic')
      fontManager.setLetterFallbackFamily('devanagari', 'Noto Sans Devanagari')
      fontManager.setLetterFallbackFamily('thai', 'Noto Sans Thai')

      const pageId = store.state.currentPageId
      const fill = [
        {
          type: 'SOLID' as const,
          color: { r: 0.04, g: 0.06, b: 0.12, a: 1 },
          visible: true,
          opacity: 1
        }
      ]
      const samples = [
        {
          name: 'arabic',
          text: arabic,
          family: 'Noto Naskh Arabic',
          width: 320,
          direction: 'RTL' as const
        },
        {
          name: 'devanagari',
          text: devanagari,
          family: 'Noto Sans Devanagari',
          width: 320,
          direction: 'LTR' as const
        },
        {
          name: 'thai',
          text: thai,
          family: 'Noto Sans Thai',
          width: 120,
          direction: 'LTR' as const
        },
        {
          name: 'cjk',
          text: cjk,
          family: 'Noto Sans CJK SC',
          width: 120,
          direction: 'LTR' as const
        },
        { name: 'mixed', text: mixed, family: 'Inter', width: 360, direction: 'AUTO' as const }
      ]
      const ids = samples.map(
        (sample, index) =>
          store.graph.createNode('TEXT', pageId, {
            name: `${sample.name} sample`,
            x: 48,
            y: 48 + index * 90,
            width: sample.width,
            height: 72,
            text: sample.text,
            fontFamily: sample.family,
            fontSize: 26,
            textAutoResize: 'NONE',
            textDirection: sample.direction,
            styleRuns:
              sample.name === 'mixed'
                ? [
                    {
                      start: sample.text.indexOf(arabic),
                      length: arabic.length,
                      style: { fontFamily: 'Noto Naskh Arabic', textLanguage: 'ar' }
                    }
                  ]
                : [],
            fills: fill
          }).id
      )
      await store.loadFontsForNodes(ids)
      fontManager.unblockNodes(ids)
      store.renderer.invalidateAllPictures()
      store.requestRender()

      const images: { name: string; image: number[] }[] = []
      for (const [index, sample] of samples.entries()) {
        const image = await store.renderExportImage([ids[index]], 2, 'PNG')
        if (!image) throw new Error(`${sample.name} export failed`)
        images.push({ name: sample.name, image: Array.from(image) })
      }
      return images
    },
    { arabic: ARABIC, devanagari: DEVANAGARI, thai: THAI, cjk: CJK, mixed: MIXED }
  )

  for (const shot of shots) {
    expect(Buffer.from(shot.image)).toMatchSnapshot(`intl-${shot.name}.png`)
  }
})
