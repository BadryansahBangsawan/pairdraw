import { describe, expect, test } from 'bun:test'

import { FigmaAPI } from '@pairdraw/core/figma-api'
import { htmlFormat } from '@pairdraw/core/io'
import { ALL_TOOLS } from '@pairdraw/core/tools'
import { SceneGraph } from '@pairdraw/scene-graph'

const exportHTML = ALL_TOOLS.find((tool) => tool.name === 'export_html')
if (!exportHTML) throw new Error('export_html tool missing')

describe('HTML export on empty or hidden selections', () => {
  test('export_html refuses standalone HTML export when every node is hidden', async () => {
    const graph = new SceneGraph()
    const figma = new FigmaAPI(graph)
    const hidden = graph.createNode('RECTANGLE', figma.currentPage.id, {
      width: 100,
      height: 50,
      visible: false
    })

    const result = (await exportHTML.execute(figma, {
      ids: [hidden.id],
      html: 'standalone'
    })) as { html?: string; error?: string }

    expect(result.error).toBe('No visible nodes to export')
    expect(result.html).toBeUndefined()
  })

  test('html format export rejects an empty page like other export formats', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]

    await expect(
      htmlFormat.exportContent?.({ graph, target: { scope: 'page', pageId: page.id } })
    ).rejects.toThrow('Nothing to export')
  })

  test('html format export rejects a page with only hidden nodes', async () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    graph.createNode('RECTANGLE', page.id, {
      width: 100,
      height: 50,
      visible: false
    })

    await expect(
      htmlFormat.exportContent?.(
        { graph, target: { scope: 'page', pageId: page.id } },
        { html: 'standalone' }
      )
    ).rejects.toThrow('Nothing to export')
  })

  test('export_html without ids refuses a page with only hidden or slice nodes', async () => {
    const graph = new SceneGraph()
    const figma = new FigmaAPI(graph)
    graph.createNode('RECTANGLE', figma.currentPage.id, {
      width: 100,
      height: 50,
      visible: false
    })
    graph.createNode('SLICE', figma.currentPage.id, {
      width: 100,
      height: 50
    })

    const result = (await exportHTML.execute(figma, { html: 'standalone' })) as {
      html?: string
      error?: string
    }

    expect(result.error).toBe('No visible nodes to export')
    expect(result.html).toBeUndefined()
  })
})
