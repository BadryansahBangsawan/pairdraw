import { describe, expect, test } from 'bun:test'

import { expectDefined, getNodeOrThrow } from '#core-tests/helpers/assert'
import { runTool, setupToolTest } from '#core-tests/helpers/tools'

function setup() {
  const { graph, figma } = setupToolTest()
  const page = expectDefined(graph.getPages()[0], 'page')
  const text = graph.createNode('TEXT', page.id, {
    name: 'Ranged',
    width: 300,
    height: 20,
    text: 'Hamburgefonts',
    fontSize: 16
  })
  return { graph, figma, text }
}

describe('set_text_range_style', () => {
  test('gives the characters in the range their own line height, spacing, case and decoration', async () => {
    const { graph, figma, text } = setup()
    const result = await runTool(figma, 'set_text_range_style', {
      id: text.id,
      start: 0,
      end: 5,
      line_height: 24,
      letter_spacing: 2,
      text_case: 'UPPER',
      text_decoration: 'UNDERLINE'
    })
    expect(result).toEqual({ id: text.id, range: { start: 0, end: 5 }, updated: expect.any(Array) })
    const runs = getNodeOrThrow(graph, text.id).styleRuns
    expect(runs.map((run) => [run.start, run.length])).toEqual([[0, 5]])
    expect(runs[0]?.style).toMatchObject({
      lineHeight: { unit: 'PIXELS', value: 24 },
      letterSpacing: { unit: 'PIXELS', value: 2 },
      textCase: 'UPPER',
      textDecoration: 'UNDERLINE'
    })
    // The characters after the range keep the layer's own style, so no run covers them.
  })

  test('refuses an empty or past-the-end range before changing anything', async () => {
    const { graph, figma, text } = setup()
    expect(
      await runTool(figma, 'set_text_range_style', { id: text.id, start: 3, end: 3, letter_spacing: 1 })
    ).toEqual({ error: 'start must be before end' })
    expect(
      await runTool(figma, 'set_text_range_style', { id: text.id, start: 0, end: 99, letter_spacing: 1 })
    ).toEqual({ error: "end 99 is past the text's 13 characters" })
    expect(getNodeOrThrow(graph, text.id).styleRuns).toEqual([])
  })

  test('needs one style to change', async () => {
    const { figma, text } = setup()
    expect(
      await runTool(figma, 'set_text_range_style', { id: text.id, start: 0, end: 5 })
    ).toEqual({ error: expect.stringContaining('at least one of') })
  })
})

describe('range guard shared with set_font_range', () => {
  function emoji() {
    const { graph, figma } = setupToolTest()
    const page = expectDefined(graph.getPages()[0], 'page')
    const text = graph.createNode('TEXT', page.id, {
      name: 'Emoji',
      width: 300,
      height: 20,
      text: '👍ab',
      fontSize: 16
    })
    return { graph, figma, text }
  }

  test('refuses a fractional index instead of reporting a no-op as done', async () => {
    const { graph, figma, text } = emoji()
    for (const tool of ['set_text_range_style', 'set_font_range'] as const) {
      const args =
        tool === 'set_text_range_style'
          ? { id: text.id, start: 0.5, end: 3.5, line_height: 20 }
          : { id: text.id, start: 0.5, end: 3.5, size: 18 }
      await expect(runTool(figma, tool, args)).rejects.toThrow(/integer/i)
    }
    expect(getNodeOrThrow(graph, text.id).styleRuns).toEqual([])
  })

  test('refuses an edge inside a surrogate pair and names the nearest edges', async () => {
    const { graph, figma, text } = emoji()
    for (const [start, end] of [
      [0, 1],
      [1, 2]
    ] as const) {
      expect(
        await runTool(figma, 'set_text_range_style', { id: text.id, start, end, line_height: 20 })
      ).toMatchObject({ error: expect.stringContaining(`inside the character from 0 to 2`) })
      expect(
        await runTool(figma, 'set_font_range', { id: text.id, start, end, size: 18 })
      ).toMatchObject({ error: expect.stringContaining(`inside the character from 0 to 2`) })
    }
    expect(getNodeOrThrow(graph, text.id).styleRuns).toEqual([])
  })

  test('refuses a join emoji split and accepts the whole cluster', async () => {
    const { graph, figma } = setupToolTest()
    const page = expectDefined(graph.getPages()[0], 'page')
    const family = '\u{1F468}\u200D\u{1F469}\u200D\u{1F467}'
    const text = graph.createNode('TEXT', page.id, {
      name: 'Family',
      width: 300,
      height: 20,
      text: `${family}x`,
      fontSize: 16
    })
    const length = family.length
    expect(
      await runTool(figma, 'set_text_range_style', { id: text.id, start: 0, end: 2, line_height: 20 })
    ).toMatchObject({ error: expect.stringContaining(`inside the character from 0 to ${length}`) })
    expect(getNodeOrThrow(graph, text.id).styleRuns).toEqual([])

    expect(
      await runTool(figma, 'set_text_range_style', {
        id: text.id,
        start: 0,
        end: length,
        line_height: 20
      })
    ).toMatchObject({ range: { start: 0, end: length } })
    expect(getNodeOrThrow(graph, text.id).styleRuns?.[0]).toMatchObject({ start: 0, length })
  })
})
