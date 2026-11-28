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
