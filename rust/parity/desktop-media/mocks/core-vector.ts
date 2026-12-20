// Scripted preprocessForVectorize for the parity driver. The real
// `vectorizableImageFill` is re-exported so image-ai/apply keeps its real logic.
export { vectorizableImageFill } from '../../../../packages/core/src/vector/vectorize/image.ts'

type State = {
  preprocessNull: boolean
  preprocessBytes: Uint8Array | null
}

export function preprocessForVectorize(
  _bytes: Uint8Array,
  getCk: () => unknown
) {
  const state = (globalThis as unknown as { __desktopMediaVector?: State }).__desktopMediaVector
  if (!getCk()) return null
  if (!state || state.preprocessNull) return null
  const pngBytes = state.preprocessBytes ?? new Uint8Array()
  return { pngBytes, originalWidth: 10, originalHeight: 10, width: 10, height: 10 }
}
