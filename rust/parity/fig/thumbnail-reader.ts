// Driver for `extractFigThumbnailFromReader`: the reader is a byte slice, so the recorded case
// carries the whole archive and the port reads ranges over it.
import { extractFigThumbnailFromReader as extractThumbnail } from '../../../packages/fig/src/thumbnail'

export async function extractFigThumbnailFromReader(
  bytes: unknown,
  limits: unknown = {}
): Promise<unknown> {
  const data = bytes as Uint8Array
  const reader = {
    size: data.byteLength,
    read: async (start: number, end: number) => data.subarray(start, end)
  }
  return extractThumbnail(reader as never, limits as never)
}
