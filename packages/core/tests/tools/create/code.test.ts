import { describe, expect, test } from 'bun:test'

import { FigmaAPI } from '@pairdraw/core/figma-api'
import { ALL_TOOLS } from '@pairdraw/core/tools'
import { SceneGraph } from '@pairdraw/scene-graph'

function tool(name: string) {
  const found = ALL_TOOLS.find((item) => item.name === name)
  if (!found) throw new Error(`No tool ${name}`)
  return (figma: FigmaAPI, args: Record<string, unknown>) => found.execute(figma, args)
}

const importCode = { execute: tool('import_code') }

interface ImportCodeResult {
  ids: string[]
  report: { tokensBound: number }
}

/** A document whose colour variable holds the colour the pasted class names. */
function documentWithPrimary() {
  const graph = new SceneGraph()
  const figma = new FigmaAPI(graph)
  const collection = graph.createCollection('Colors')
  const primary = graph.createVariable('primary', 'COLOR', collection.id, {
    r: 79 / 255,
    g: 70 / 255,
    b: 229 / 255,
    a: 1
  })
  return { figma, primary }
}

describe('import_code', () => {
  test('binds the document token that holds a pasted colour', async () => {
    const { figma, primary } = documentWithPrimary()

    const result = (await importCode.execute(figma, {
      code: '<div class="bg-[#4F46E5] p-4">Hi</div>',
      language: 'html'
    })) as ImportCodeResult

    expect(result.report.tokensBound).toBeGreaterThan(0)
    const [id] = result.ids
    expect(id).toBeDefined()
    expect(figma.graph.getNode(id as string)?.boundVariables['fills/0/color']).toBe(primary.id)
  })

  test('takes the language a caller names and reads without Tailwind when asked', async () => {
    const { figma } = documentWithPrimary()

    const result = (await importCode.execute(figma, {
      code: '<div class="p-4">Hi</div>',
      language: 'html',
      tailwind: false
    })) as ImportCodeResult

    expect(result.ids).toHaveLength(1)
    expect(figma.graph.getNode(result.ids[0] as string)?.paddingLeft).toBe(0)
  })
})
