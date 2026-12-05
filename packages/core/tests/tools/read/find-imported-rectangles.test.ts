import { describe, expect, test } from 'bun:test'

import { readFixtureArrayBuffer } from '#core-tests/helpers/fig/fixtures'
import { runTool } from '#core-tests/helpers/tools'
import * as v from 'valibot'

import { FigmaAPI } from '@pairdraw/core/figma-api'
import { readFigFile } from '@pairdraw/core/io/formats/fig'

// gold-preview.fig holds 59 rectangles, which Figma stores as ROUNDED_RECTANGLE.
async function goldPreview() {
  const buffer = readFixtureArrayBuffer('gold-preview.fig')
  const graph = await readFigFile(new File([buffer], 'gold-preview.fig'))
  return new FigmaAPI(graph)
}

describe('rectangles read from a .fig file', () => {
  test('find_nodes with type RECTANGLE finds them', async () => {
    const figma = await goldPreview()
    const result = v.parse(
      v.object({ count: v.number() }),
      await runTool(figma, 'find_nodes', { type: 'RECTANGLE' })
    )
    expect(result.count).toBe(59)
  })
})
