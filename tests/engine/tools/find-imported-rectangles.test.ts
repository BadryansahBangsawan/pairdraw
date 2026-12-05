import { describe, expect, test } from 'bun:test'

import { FigmaAPI } from '@pairdraw/core/figma-api'

import { loadFixtureGraph } from '#tests/helpers/layout'
import { getTool, type ToolResult } from '#tests/helpers/tools'

// gold-preview.fig holds 59 rectangles, which Figma stores as ROUNDED_RECTANGLE.
async function goldPreview() {
  const graph = await loadFixtureGraph('gold-preview.fig')
  return new FigmaAPI(graph)
}

describe('rectangles read from a .fig file', () => {
  test('find_nodes with type RECTANGLE finds them', async () => {
    const figma = await goldPreview()
    const result = getTool('find_nodes').execute(figma, { type: 'RECTANGLE' }) as ToolResult
    expect(result.count).toBe(59)
  })
})
