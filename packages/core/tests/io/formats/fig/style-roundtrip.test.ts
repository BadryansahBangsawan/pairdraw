import { beforeAll, describe, expect, setDefaultTimeout, test } from 'bun:test'

import { createEditor } from '@pairdraw/core'
import { getSharedStyles } from '@pairdraw/scene-graph/shared-styles'
import { initCodec } from '@pairdraw/kiwi/fig/codec'

import { exportFigFile, parseFigFile } from '#core/io/formats/fig'

setDefaultTimeout(60_000)

describe('a created fill style in a .fig file', () => {
  beforeAll(async () => {
    await initCodec()
  })

  test('survives save and reopen and stays bound to its layer', async () => {
    const editor = createEditor()
    const pageId = editor.graph.getPages()[0].id
    const rect = editor.graph.createNode('RECTANGLE', pageId, {
      name: 'Button',
      x: 0,
      y: 0,
      width: 100,
      height: 40,
      fills: [{ type: 'SOLID', color: { r: 0.2, g: 0.4, b: 1, a: 1 }, opacity: 1, visible: true }]
    })
    editor.select([rect.id])
    const created = editor.createStyleFromSelection('fill', 'Brand/Primary')
    expect(created).not.toBeNull()

    const exported = await exportFigFile(editor.graph)
    const reopened = await parseFigFile(exported.slice().buffer)

    const styles = getSharedStyles(reopened, 'fill')
    expect(styles.map((entry) => entry.name)).toEqual(['Brand/Primary'])
    const layer = reopened
      .getPages()
      .flatMap((page) => reopened.getChildren(page.id))
      .find((node) => node.name === 'Button')
    expect(layer?.fillStyleId).toBe(styles[0]?.id)
    expect(reopened.getNode(styles[0]?.nodeId ?? '')?.fills).toEqual(layer?.fills)
  })
})
