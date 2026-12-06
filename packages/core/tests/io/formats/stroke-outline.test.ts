import { expect, test } from 'bun:test'

import type { CanvasKit } from 'canvaskit-wasm'

import { initCanvasKit } from '@pairdraw/core/io/formats/raster'

import { strokeOutlineResolver } from '#core/io/formats/stroke-outline'

const ck = await initCanvasKit()

test('a transient offscreen renderer failure does not stay cached', async () => {
  const original = ck.MakeSurface
  let surfaces = 0
  ck.MakeSurface = (...args: Parameters<CanvasKit['MakeSurface']>) => {
    surfaces++
    return surfaces === 1 ? null : original(...args)
  }
  try {
    await expect(strokeOutlineResolver(ck)).rejects.toThrow('Failed to create CanvasKit surface')
    // The failed load is not a verdict on the CanvasKit: the next export tries again.
    const resolve = await strokeOutlineResolver(ck)
    expect(typeof resolve).toBe('function')
  } finally {
    ck.MakeSurface = original
  }
})
