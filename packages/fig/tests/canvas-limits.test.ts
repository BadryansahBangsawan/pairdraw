import { describe, expect, test } from 'bun:test'
import { join } from 'node:path'

import { FIXTURES } from '#fig-tests/helpers/paths'
import { readFigArchiveParts } from '#fig/archive'

import {
  decompressFigKiwiData,
  loadFigDataCompressor,
  loadWasmFigDataDecompressor
} from '@pairdraw/kiwi/fig/container'

const MiB = 1024 * 1024

describe('fig-kiwi data limits on a real canvas', () => {
  // A canvas Pairdraw saved itself: the save compressor splits its 5 MiB of data into 62
  // compressed blocks, most well under 128 KiB. Counting every such block as 128 KiB made it
  // unpack to 1.55 times its size; at the 1 GiB limit, canvases from about 610 MiB were refused.
  for (const [decoder, load] of [
    ['native', async () => decompressFigKiwiData],
    ['WebAssembly', loadWasmFigDataDecompressor]
  ] as const) {
    test(`${decoder} zstd opens a saved multi-block canvas just under the limit`, async () => {
      const buffer = await Bun.file(join(FIXTURES, 'gold-preview.fig')).arrayBuffer()
      const { dataRaw } = readFigArchiveParts(buffer)
      const compressed = (await loadFigDataCompressor())(dataRaw)
      const decompress = await load()
      const limits = (maxBytes: number) => ({
        maxBytes,
        compressionRatioFromBytes: 64 * MiB,
        maxCompressionRatio: 200
      })

      expect(decompress(compressed, limits(dataRaw.length + 64 * 1024))).toEqual(dataRaw)
      expect(() => decompress(compressed, limits(dataRaw.length - 1))).toThrow(
        /unpacks to more than/
      )
    })
  }
})
