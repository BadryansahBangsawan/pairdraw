// Driver for `embedClipboardImages`: its effect is argument mutation, so the driver returns the
// records and blobs it changed as a value the recorder can compare.
import { embedClipboardImages as embed } from '../../../packages/fig/src/clipboard/images'

export function embedClipboardImages(
  changes: unknown,
  blobs: unknown,
  images: unknown
): unknown {
  const records = changes as never[]
  const list = blobs as Uint8Array[]
  embed(records, list, images as ReadonlyMap<string, Uint8Array>)
  return { changes: records, blobs: list }
}
