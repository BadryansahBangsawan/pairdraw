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
  // A canvas Pairdraw saved itself: the save compressor splits its data into many compressed
  // blocks well under 128 KiB each. Counting every such block as 128 KiB made it unpack to 1.68
  // times its size, so a canvas from about 610 MiB was refused under the 1 GiB limit.
  for (const [decoder, load] of [
    ['native', async () => decompressFigKiwiData],
    ['WebAssembly', loadWasmFigDataDecompressor]
  ] as const) {
    test(`${decoder} zstd opens a saved multi-block canvas just under the limit`, async () => {
      const buffer = await Bun.file(join(FIXTURES, 'material3.fig')).arrayBuffer()
      const { dataRaw } = readFigArchiveParts(buffer)
      const compressed = (await loadFigDataCompressor())(dataRaw)
      const decompress = await load()
      const limits = (maxBytes: number) => ({
        maxBytes,
        compressionRatioFromBytes: 64 * MiB,
        maxCompressionRatio: 200
      })

      expect(decompress(compressed, limits(dataRaw.length + MiB))).toEqual(dataRaw)
      expect(() => decompress(compressed, limits(dataRaw.length - 1))).toThrow(
        /unpacks to more than/
      )
    })
  }
})
