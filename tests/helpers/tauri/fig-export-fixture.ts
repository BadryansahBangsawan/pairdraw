import { installTauriMockWindow, mockTauriIPC } from './mocks'

installTauriMockWindow()

/** Reads the frame `packages/core/src/io/formats/fig/export/payload.ts` writes. */
function readPayload(bytes: Uint8Array) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  let offset = 0
  const u32 = () => {
    const value = view.getUint32(offset, true)
    offset += 4
    return value
  }
  const part = () => {
    const length = u32()
    const value = bytes.subarray(offset, offset + length)
    offset += length
    return value
  }
  const decoder = new TextDecoder()
  const version = u32()
  const metaJSON = decoder.decode(part())
  decoder.decode(part())
  const schemaDeflated = part()
  const kiwiData = part()
  const thumbnailPNG = part()
  const images = Array.from({ length: u32() }, () => ({
    name: decoder.decode(part()),
    data: part()
  }))
  const fonts = Array.from({ length: u32() }, () => ({
    name: decoder.decode(part()),
    data: part()
  }))
  return {
    version,
    metaJSON,
    schemaDeflated,
    kiwiData,
    thumbnailPNG,
    images,
    fonts,
    rest: bytes.byteLength - offset
  }
}

await mockTauriIPC((cmd, args, options) => {
  if (cmd !== 'build_fig_file') throw new Error(`Unexpected command: ${cmd}`)
  if (!(args instanceof Uint8Array)) throw new TypeError('the archive was not sent as bytes')
  const payload = readPayload(args)
  const headers = (options as { headers?: Record<string, string> } | undefined)?.headers ?? {}
  if (payload.version !== 1) throw new Error(`payload version ${payload.version}`)
  if (headers.board !== '0') throw new Error('a new design is no board')
  if (headers.figKiwiVersion === undefined) throw new Error('figKiwiVersion header is missing')
  if (!Number.isFinite(Number(headers.compressionLevel))) {
    throw new TypeError(`compressionLevel header is ${headers.compressionLevel}`)
  }
  if (payload.schemaDeflated.length === 0) throw new Error('schemaDeflated is empty')
  if (payload.kiwiData.length === 0) throw new Error('kiwiData is empty')
  if (payload.thumbnailPNG.length === 0) throw new Error('thumbnailPNG is empty')
  if (payload.images.length !== 0) throw new Error('images should be empty')
  if (payload.fonts.length !== 0) throw new Error('fonts should be empty')
  if (payload.rest !== 0) throw new Error(`${payload.rest} trailing bytes`)
  JSON.parse(payload.metaJSON)
  return new Uint8Array([7, 8, 9]).buffer
})

const [{ exportFigFile }, { SceneGraph }] = await Promise.all([
  import('@pairdraw/core/io/formats/fig/export'),
  import('@pairdraw/scene-graph')
])
const bytes = await exportFigFile(new SceneGraph())
if (bytes.length !== 3 || bytes[0] !== 7 || bytes[1] !== 8 || bytes[2] !== 9) {
  throw new Error(`Unexpected export bytes: ${Array.from(bytes).join(',')}`)
}
