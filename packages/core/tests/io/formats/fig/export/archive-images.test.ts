import { describe, expect, test } from 'bun:test'

import { readFixtureArrayBuffer } from '#core-tests/helpers/fig/fixtures'

import { parseFigFile } from '@pairdraw/core/io/formats/fig'

import { archiveImagesNamedForFigma } from '#core/io/formats/fig/export/patch'

describe('checking an archive’s image names', () => {
  test('hashes one image at a time with the platform digest, never a JavaScript loop', async () => {
    const graph = await parseFigFile(readFixtureArrayBuffer('gold-preview.fig'), {
      populate: 'none'
    })
    const subtle = crypto.subtle as unknown as {
      digest: (algorithm: string, data: BufferSource) => Promise<ArrayBuffer>
    }
    const platformDigest = subtle.digest.bind(subtle)
    const algorithms: string[] = []
    let inFlight = 0
    let mostInFlight = 0
    subtle.digest = async (algorithm, data) => {
      algorithms.push(algorithm)
      inFlight++
      mostInFlight = Math.max(mostInFlight, inFlight)
      await Promise.resolve()
      inFlight--
      return platformDigest(algorithm, data)
    }
    try {
      expect(await archiveImagesNamedForFigma(graph)).toBe(true)
    } finally {
      subtle.digest = platformDigest
    }

    expect(algorithms).toEqual(['SHA-1', 'SHA-1', 'SHA-1'])
    expect(mostInFlight).toBe(1)
  })
})
