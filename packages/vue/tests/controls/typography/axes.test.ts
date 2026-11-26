import { afterAll, beforeAll, expect, test } from 'bun:test'

import { computed } from 'vue'

import { createEditor } from '@pairdraw/core'
import { drawnFontAxes } from '@pairdraw/core/canvas'
import { fontManager, WEB_FONT_PROVIDER_IDS } from '@pairdraw/core/text'
import type { SceneNode } from '@pairdraw/scene-graph'

import { MIXED } from '#vue/controls/node-props/use'
import { createTypographyAxes, styleFontVariations } from '#vue/controls/typography/axes'

const providers = fontManager.enabledOnlineFontProviders()

beforeAll(async () => {
  fontManager.setOnlineFontProviders({})
  const inter = await fontManager.fetchBundledFont('/InterVariable.ttf')
  if (!inter) throw new Error('bundled Inter missing')
  await fontManager.markLoaded('Inter', 'Regular', inter)
})

afterAll(() => {
  fontManager.setOnlineFontProviders(
    Object.fromEntries(WEB_FONT_PROVIDER_IDS.map((id) => [id, providers.includes(id)]))
  )
})

function setup(family = 'Inter', nodes?: SceneNode[]) {
  const editor = createEditor()
  const text =
    nodes?.at(0) ??
    editor.graph.createNode('TEXT', editor.state.currentPageId, {
      text: 'Hamburgefonts',
      fontFamily: family
    })
  const axes = createTypographyAxes(
    editor,
    computed(() => nodes ?? [text])
  )
  return { editor, text, axes }
}

test('the axes follow a font whose faces arrive after selection', async () => {
  const { axes } = setup('Axes Late Family')
  expect(axes.axes.value).toEqual([])

  const data = await fontManager.fetchBundledFont('/InterVariable.ttf')
  if (!data) throw new Error('bundled Inter missing')
  await fontManager.markLoaded('Axes Late Family', 'Regular', data)

  // A face arriving by any path, the renderer included, re-reads the axes.
  const tags = axes.axes.value.map((axis) => axis.tag)
  expect(tags).toContain('wght')
  expect(tags).toContain('opsz')
})

test('an axis reads MIXED when the selected layers differ', () => {
  const editor = createEditor()
  const first = editor.graph.createNode('TEXT', editor.state.currentPageId, {
    text: 'a',
    fontVariations: [{ axis: 'wght', value: 400 }]
  })
  const second = editor.graph.createNode('TEXT', editor.state.currentPageId, {
    text: 'b',
    fontVariations: [{ axis: 'wght', value: 700 }]
  })
  const { axes } = setup('Inter', [first, second])

  const weight = axes.axes.value.find((axis) => axis.tag === 'wght')
  expect(weight?.value).toBe(MIXED)
})

test('a style change keeps only an optical size set by hand', () => {
  const { text } = setup()
  text.fontVariations = [
    { axis: 'wght', value: 700 },
    { axis: 'opsz', value: 40 }
  ]
  text.opticalSizeFromFontSize = false
  expect(styleFontVariations(text)).toEqual([{ axis: 'opsz', value: 40 }])

  text.opticalSizeFromFontSize = true
  expect(styleFontVariations(text)).toEqual([])
})

test('the drawn axis value stays within the font range', () => {
  const { text } = setup()
  text.fontVariations = [{ axis: 'wght', value: 1200 }]
  const drawn = drawnFontAxes({
    family: text.fontFamily,
    weight: text.fontWeight,
    italic: text.italic,
    fontSize: text.fontSize,
    variations: text.fontVariations,
    opticalSizeFromFontSize: text.opticalSizeFromFontSize
  })
  expect(drawn?.find((axis) => axis.tag === 'wght')?.value).toBe(900)
})
