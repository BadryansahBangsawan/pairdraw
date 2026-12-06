import type { CanvasKit } from 'canvaskit-wasm'

import type { SkiaRenderer } from '#core/canvas'

import { headlessRenderer } from './raster/headless'

/**
 * A resolver factory that needs a Skia renderer, built once per renderer: a host passes the one
 * it draws with, or the offscreen renderer for a CanvasKit is made on first use. A failed
 * offscreen load is dropped from the cache, so a later export retries instead of failing forever.
 */
export function offscreenRendererResolver<R>(
  create: (renderer: SkiaRenderer) => R
): (canvasKit?: CanvasKit, renderer?: SkiaRenderer) => Promise<R> {
  const resolvers = new WeakMap<SkiaRenderer, R>()
  const pendingByCanvasKit = new WeakMap<CanvasKit, Promise<R>>()
  let pending: Promise<R> | null = null

  function resolverFor(renderer: SkiaRenderer): R {
    const cached = resolvers.get(renderer)
    if (cached) return cached
    const resolver = create(renderer)
    resolvers.set(renderer, resolver)
    return resolver
  }

  return (canvasKit, renderer) => {
    if (renderer) return Promise.resolve(resolverFor(renderer))
    let created: Promise<R>
    if (canvasKit) {
      const cached = pendingByCanvasKit.get(canvasKit)
      if (cached) return cached
      created = headlessRenderer(canvasKit).then((headless) => resolverFor(headless.renderer))
      pendingByCanvasKit.set(canvasKit, created)
      created.catch(() => {
        if (pendingByCanvasKit.get(canvasKit) === created) pendingByCanvasKit.delete(canvasKit)
      })
      return created
    }
    created = pending ?? headlessRenderer().then((headless) => resolverFor(headless.renderer))
    pending = created
    created.catch(() => {
      if (pending === created) pending = null
    })
    return created
  }
}
