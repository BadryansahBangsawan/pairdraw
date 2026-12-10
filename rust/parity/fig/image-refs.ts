/**
 * Parity driver for `forEachImageReference` (`packages/fig/src/node-change/images.ts:56`):
 * collects every image reference visited by the callback into an array and returns it.
 */
import type { NodeChange } from '../../../packages/kiwi/src/fig/codec.ts'
import { forEachImageReference } from '../../../packages/fig/src/node-change/images.ts'

/** All image references `forEachImageReference(changes, visit)` visits, in visit order. */
export function collectImageReferences(changes: unknown): unknown[] {
  const refs: unknown[] = []
  forEachImageReference(changes as readonly NodeChange[], (image) => {
    refs.push(image)
  })
  return refs
}
