import { afterAll, beforeAll, expect, test } from 'bun:test'

import type { CanvasKit, TypefaceFontProvider } from 'canvaskit-wasm'

import { SceneGraph, type SceneNode, type TextParagraphStyle } from '@pairdraw/scene-graph'

import { buildParagraph } from '#core/canvas/text/layout/build'
import { getCanvasKit } from '#core/canvaskit'
import { fontManager } from '#core/text/font/manager'

/**
 * Justification at the layout seam: the widths Skia gives each line under our paragraph style.
 * Measured against live Figma's rule — a justified line fills the box, while the last line of a
 * paragraph (text end or a hard break) stays at its start. Figma's help page states the rule
 * without naming the last-line exception, so the exception is marked unverified in the roadmap.
 */
const ul = (indentation = 1): TextParagraphStyle => ({ listType: 'UNORDERED', indentation })
let ck: CanvasKit
let provider: TypefaceFontProvider

function widths(props: Partial<SceneNode>, width: number): number[] {
  const graph = new SceneGraph()
  const node = graph.createNode('TEXT', graph.getPages()[0].id, {
    fontFamily: 'Inter',
    fontSize: 20,
    width,
    height: 400,
    textAutoResize: 'HEIGHT',
    ...props
  })
  const layout = buildParagraph(
    { ck, fontProvider: provider, fontsLoaded: true },
    node,
    undefined,
    {
      halfLeading: true
    }
  )
  try {
    layout.layout(width)
    return layout.getLineMetrics().map((line) => line.width)
  } finally {
    layout.delete()
  }
}

beforeAll(async () => {
  ck = await getCanvasKit()
  provider = ck.TypefaceFontProvider.Make()
  const inter = await fontManager.fetchBundledFont('/InterVariable.ttf')
  if (!inter) throw new Error('bundled Inter font is missing')
  provider.registerFont(inter, 'Inter')
  const arabic = await Bun.file('tests/fixtures/fonts/NotoNaskhArabic-Regular.ttf').arrayBuffer()
  // Registered for layout only: registering the face with the manager would also make its glyph
  // outlines available, which the derived-text export test next door relies on not happening.
  provider.registerFont(arabic, 'Noto Naskh Arabic')
})

afterAll(() => {
  provider?.delete()
})

test('fills every line of a wrapped paragraph except its last', () => {
  const lines = widths(
    { text: 'one two three four five six seven', textAlignHorizontal: 'JUSTIFIED' },
    160
  )
  expect(lines).toHaveLength(3)
  expect(lines[0]).toBeCloseTo(160, 0)
  expect(lines[1]).toBeCloseTo(160, 0)
  // The last line is as wide as its words, at the start.
  expect(lines[2]).toBeLessThan(80)
})

test('leaves the line before a hard break at the start, as a paragraph end', () => {
  const justified = widths(
    { text: 'one two three\nfour five six\nseven', textAlignHorizontal: 'JUSTIFIED' },
    160
  )
  const left = widths(
    { text: 'one two three\nfour five six\nseven', textAlignHorizontal: 'LEFT' },
    160
  )
  expect(justified).toEqual(left)
  expect(justified[0]).toBeLessThan(160)
})

test('does not stretch a line holding one word', () => {
  const lines = widths(
    { text: 'aaa bbb\nccc\nddd eee fff ggg', textAlignHorizontal: 'JUSTIFIED' },
    120
  )
  expect(lines[1]).toBeLessThan(60)
})

test('justifies past trailing spaces and keeps the last line short', () => {
  const lines = widths(
    { text: 'alpha beta gamma   delta epsilon', textAlignHorizontal: 'JUSTIFIED' },
    140
  )
  expect(lines[0]).toBeCloseTo(140, 0)
  expect(lines.at(-1)).toBeLessThan(100)
})

test('justifies RTL lines to the right edge and starts the last line there', () => {
  const graph = new SceneGraph()
  const node = graph.createNode('TEXT', graph.getPages()[0].id, {
    fontFamily: 'Noto Naskh Arabic',
    fontSize: 20,
    width: 150,
    height: 200,
    textAutoResize: 'HEIGHT',
    text: 'مرحبا بالعالم جميل جدا',
    textDirection: 'RTL',
    textAlignHorizontal: 'JUSTIFIED'
  })
  const layout = buildParagraph({ ck, fontProvider: provider, fontsLoaded: true }, node)
  try {
    layout.layout(150)
    const lines = layout.getLineMetrics()
    expect(lines).toHaveLength(2)
    expect(lines[0]?.width).toBeCloseTo(150, 0)
    expect(lines[1]?.left).toBeGreaterThan(100)
    expect(lines[1]?.width).toBeLessThan(60)
  } finally {
    layout.delete()
  }
})

test('keeps justification with letter spacing and mixed runs', () => {
  const spaced = widths(
    { text: 'one two three four five', textAlignHorizontal: 'JUSTIFIED', letterSpacing: { value: 3, unit: 'PIXELS' } },
    220
  )
  // Skia excludes the trailing letter spacing from the line, so it lands a few pixels short.
  expect(spaced[0]).toBeGreaterThan(200)
  expect(spaced[0]).toBeLessThanOrEqual(220.5)
  const mixed = new SceneGraph()
  const node = mixed.createNode('TEXT', mixed.getPages()[0].id, {
    fontFamily: 'Inter',
    fontSize: 20,
    width: 160,
    height: 200,
    textAutoResize: 'HEIGHT',
    text: 'small words LARGE then wraps',
    textAlignHorizontal: 'JUSTIFIED',
    styleRuns: [{ start: 12, length: 5, style: { fontSize: 40 } }]
  })
  const layout = buildParagraph({ ck, fontProvider: provider, fontsLoaded: true }, node)
  try {
    layout.layout(160)
    const lines = layout.getLineMetrics()
    expect(lines[0]?.width).toBeCloseTo(160, 0)
    expect(lines.at(-1)?.width).toBeLessThan(160)
  } finally {
    layout.delete()
  }
})

test('justifies list items inside their indent and by the paragraph end', () => {
  const lines = widths(
    {
      text: 'Alpha beta gamma delta epsilon zeta\nZeta eta theta iota kappa mu',
      textParagraphs: [ul(), ul()],
      textAlignHorizontal: 'JUSTIFIED'
    },
    170
  )
  expect(lines).toHaveLength(5)
  // The box is 170 wide and the list indents the text by 30, so justified item lines span ~140.
  expect(lines[0]).toBeGreaterThan(135)
  expect(lines[1]).toBeGreaterThan(135)
  expect(lines[2]).toBeLessThan(120)
  expect(lines[3]).toBeGreaterThan(135)
})

test('leaves a truncated last line as it is', () => {
  const lines = widths(
    {
      text: 'alpha beta gamma delta epsilon zeta eta theta',
      textAlignHorizontal: 'JUSTIFIED',
      textTruncation: 'ENDING',
      maxLines: 2
    },
    160
  )
  expect(lines[0]).toBeCloseTo(160, 0)
  expect(lines[1]).toBeLessThan(150)
})
