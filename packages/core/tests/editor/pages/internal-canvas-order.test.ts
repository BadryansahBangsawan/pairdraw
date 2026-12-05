import { describe, expect, test } from 'bun:test'

import { FIXTURES } from '#core-tests/helpers/fig/fixtures'

import { createEditor } from '@pairdraw/core'
import { parseFigFile } from '@pairdraw/core/io/formats/fig'
import { initCodec } from '@pairdraw/kiwi/fig/codec'

const VIEWPORT = { width: 800, height: 600 }

async function editorFromFigma() {
  await initCodec()
  // slots.fig keeps Figma's "Internal Only Canvas" between its two pages.
  const graph = await parseFigFile(await Bun.file(`${FIXTURES}/slots.fig`).arrayBuffer())
  const editor = createEditor({ getViewportSize: () => VIEWPORT })
  editor.replaceGraph(graph)
  return editor
}

const names = (editor: ReturnType<typeof createEditor>) =>
  editor.graph.getPages().map((page) => page.name)

describe('page order in a Figma file with an internal canvas between pages', () => {
  test('moving the first page to the end moves it there', async () => {
    const editor = await editorFromFigma()
    expect(names(editor)).toEqual(['Page 1', 'Slots fixture'])
    const first = editor.graph.getPages()[0]

    editor.movePage(first.id, 1)

    expect(names(editor)).toEqual(['Slots fixture', 'Page 1'])
  })

  test('undoing a page delete puts the page back at its place', async () => {
    const editor = await editorFromFigma()
    editor.addPage('Third')
    expect(names(editor)).toEqual(['Page 1', 'Slots fixture', 'Third'])
    const third = editor.graph.getPages()[2]

    await editor.deletePage(third.id)
    editor.undo.undo()

    expect(names(editor)).toEqual(['Page 1', 'Slots fixture', 'Third'])
  })
})
