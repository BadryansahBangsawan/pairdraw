import { beforeAll, describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { createEditor } from '@pairdraw/core'
import { buildFigmaClipboardHTML } from '@pairdraw/core/clipboard'
import { initCodec } from '@pairdraw/kiwi/fig/codec'

beforeAll(async () => {
  await initCodec()
})

/** A rectangle whose pattern fill names `sourceNodeId`, with no source node beside it. */
async function patternOnlyClipboard(sourceNodeId: string) {
  const source = createEditor()
  const target = source.graph.createNode('RECTANGLE', source.state.currentPageId, {
    name: 'Pattern target',
    width: 120,
    height: 80,
    fills: [
      {
        type: 'PATTERN',
        sourceNodeId,
        scale: 1,
        patternSpacing: { x: 0.25, y: 0.25 },
        patternTileType: 'RECTANGULAR',
        horizontalAlignment: 'START',
        verticalAlignment: 'START',
        color: { r: 0.9, g: 0.4, b: 0.1, a: 1 },
        opacity: 1,
        visible: true
      }
    ]
  })
  return expectDefined(await buildFigmaClipboardHTML([target], source.graph), 'clipboard HTML')
}

describe('a pasted pattern whose source did not travel', () => {
  test('tells the user the pattern lost its source', async () => {
    const html = await patternOnlyClipboard('999:999')
    const target = createEditor()
    const reported: Array<{ total: number; missing: number }> = []
    target.onEditorEvent('clipboard:pattern-sources-missing', (report) => reported.push(report))

    await target.pasteFromHTML(html)

    expect(reported).toEqual([{ total: 1, missing: 1 }])
  })

  test('stays quiet when the source is in the document', async () => {
    const source = createEditor()
    const pageId = source.state.currentPageId
    const dot = source.graph.createNode('ELLIPSE', pageId, {
      name: 'Dot',
      width: 8,
      height: 8,
      visible: false
    })
    // A `.fig` names a pattern source by its Figma GUID, which a node carries as `source.id`.
    dot.source.id = '12:34'
    const target = source.graph.createNode('RECTANGLE', pageId, {
      name: 'Pattern target',
      width: 120,
      height: 80,
      fills: [
        {
          type: 'PATTERN',
          sourceNodeId: '12:34',
          scale: 1,
          patternSpacing: { x: 0.25, y: 0.25 },
          patternTileType: 'RECTANGULAR',
          horizontalAlignment: 'START',
          verticalAlignment: 'START',
          color: { r: 0.9, g: 0.4, b: 0.1, a: 1 },
          opacity: 1,
          visible: true
        }
      ]
    })
    const html = expectDefined(
      await buildFigmaClipboardHTML([dot, target], source.graph),
      'clipboard HTML'
    )
    const destination = createEditor()
    const reported: unknown[] = []
    destination.onEditorEvent('clipboard:pattern-sources-missing', (report) =>
      reported.push(report)
    )

    await destination.pasteFromHTML(html)

    expect(reported).toEqual([])
  })
})
