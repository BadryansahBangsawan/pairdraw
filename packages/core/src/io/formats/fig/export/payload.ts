/**
 * The bytes a save hands the desktop shell, in one frame. Sending them as a JSON argument made
 * every byte a JavaScript number and then JSON text and a parsed `serde_json::Value`, several
 * times the document's size before the archive was even written. One framed buffer costs one copy.
 */

interface FigFileEntry {
  name: string
  data: Uint8Array
}

interface FigFilePayloadParts {
  schemaDeflated: Uint8Array
  kiwiData: Uint8Array
  thumbnailPNG: Uint8Array
  metaJSON: string
  images: readonly FigFileEntry[]
  fonts: readonly FigFileEntry[]
  fontsJSON: string
}

/** The framing's first number, so a body from another build fails instead of being misread. */
export const FIG_FILE_PAYLOAD_VERSION = 1

const text = new TextEncoder()

function lengthOf(
  meta: Uint8Array,
  fontsJSON: Uint8Array | null,
  parts: FigFilePayloadParts,
  names: { images: Uint8Array[]; fonts: Uint8Array[] }
): number {
  let total = 4 + 4 + meta.byteLength + 4 + (fontsJSON?.byteLength ?? 0)
  total += 4 + parts.schemaDeflated.byteLength
  total += 4 + parts.kiwiData.byteLength
  total += 4 + parts.thumbnailPNG.byteLength
  total += 4
  for (const [index, entry] of parts.images.entries())
    total += 4 + names.images[index].byteLength + 4 + entry.data.byteLength
  total += 4
  for (const [index, entry] of parts.fonts.entries())
    total += 4 + names.fonts[index].byteLength + 4 + entry.data.byteLength
  return total
}

/**
 * Frames the schema, document, thumbnail, metadata, images and fonts the shell compresses into
 * the archive: a version, then length-prefixed parts in little-endian order.
 */
export function encodeFigFilePayload(parts: FigFilePayloadParts): Uint8Array {
  const meta = text.encode(parts.metaJSON)
  const fontsJSON = parts.fontsJSON ? text.encode(parts.fontsJSON) : null
  const names = {
    images: parts.images.map((entry) => text.encode(entry.name)),
    fonts: parts.fonts.map((entry) => text.encode(entry.name))
  }
  const bytes = new Uint8Array(lengthOf(meta, fontsJSON, parts, names))
  const view = new DataView(bytes.buffer)
  let offset = 0
  const u32 = (value: number) => {
    view.setUint32(offset, value, true)
    offset += 4
  }
  const raw = (value: Uint8Array) => {
    u32(value.byteLength)
    bytes.set(value, offset)
    offset += value.byteLength
  }
  u32(FIG_FILE_PAYLOAD_VERSION)
  raw(meta)
  raw(fontsJSON ?? new Uint8Array())
  raw(parts.schemaDeflated)
  raw(parts.kiwiData)
  raw(parts.thumbnailPNG)
  u32(parts.images.length)
  for (const [index, entry] of parts.images.entries()) {
    raw(names.images[index])
    raw(entry.data)
  }
  u32(parts.fonts.length)
  for (const [index, entry] of parts.fonts.entries()) {
    raw(names.fonts[index])
    raw(entry.data)
  }
  return bytes
}
