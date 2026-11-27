import { beforeAll, describe, expect, setDefaultTimeout, test } from 'bun:test'
import { readFileSync } from 'node:fs'

import { initCodec } from '@pairdraw/kiwi/fig/codec'

import { exportFigFile, parseFigFile } from '#core/io/formats/fig'
import {
  hasPendingReaderPages,
  populateFigInternalPages,
  readerSessionHeld
} from '#core/kiwi/fig/session/document-state'

setDefaultTimeout(60_000)

describe('the reader session after opening a .fig', () => {
  let file: Buffer

  beforeAll(async () => {
    await initCodec()
    file = readFileSync('tests/fixtures/variable-override-precedence.fig')
  })

  test('is released once every page is in the graph, and export still reproduces the file', async () => {
    const graph = await parseFigFile(file.slice().buffer)

    expect(readerSessionHeld(graph)).toBe(false)
    // A released session still loads internal pages for a full write instead of making the save
    // clone the whole graph, which is what an absent session used to report as pending pages.
    populateFigInternalPages(graph)
    expect(hasPendingReaderPages(graph)).toBe(false)

    // An unchanged document exports as the archive it was opened from, byte for byte.
    const exported = await exportFigFile(graph)
    expect(Buffer.compare(Buffer.from(exported), file)).toBe(0)
  })

  test('stays for a graph whose pages are still to be read', async () => {
    const graph = await parseFigFile(file.slice().buffer, { populate: 'none' })

    expect(readerSessionHeld(graph)).toBe(true)
  })
})
