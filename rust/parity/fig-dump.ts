/**
 * Canonical dump of a written `.fig` for the CLI recording (`rust/parity/cli-canon.sh`): the
 * decoded canvas message (`nodeChanges`, `blobs`), the images and fonts, `meta.json` without its
 * wall-clock `exported_at`, and the thumbnail's presence and size. ZIP entry times and the
 * compressor's bytes are not part of it, and every fresh session id (the random number a run
 * gives its new nodes, also inside `pluginData` strings) becomes `S<n>` by order of first use.
 * Thumbnail bytes are left out on purpose: pixels are checked by render parity (ADR-020).
 * Usage: `bun rust/parity/fig-dump.ts <file.fig>`; prints JSON.
 */
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'

import { parseFigBuffer } from '../../packages/fig/src/archive.ts'

const sha = (bytes: Uint8Array) => createHash('sha256').update(bytes).digest('hex')

function pngSize(bytes: Uint8Array | null) {
  if (!bytes) return null
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  return { width: view.getUint32(16), height: view.getUint32(20) }
}

const file = readFileSync(process.argv[2] ?? '')
const parsed = parseFigBuffer(file.buffer.slice(file.byteOffset, file.byteOffset + file.byteLength))
const meta = parsed.metaJSON === null ? null : JSON.parse(parsed.metaJSON)
if (meta && typeof meta === 'object') delete meta.exported_at

const text = JSON.stringify(
  {
    figKiwiVersion: parsed.figKiwiVersion,
    kind: parsed.kind,
    meta,
    nodeChanges: parsed.nodeChanges,
    blobs: parsed.blobs.map((blob) => ({ bytes: blob.length, sha256: sha(blob) })),
    images: parsed.images.map(([name, data]) => ({ name, bytes: data.length, sha256: sha(data) })),
    fonts: parsed.fonts.map(([name, data]) => ({ name, bytes: data.length, sha256: sha(data) })),
    fontsJSON: parsed.fontsJSON,
    thumbnail: pngSize(parsed.thumbnailPNG)
  },
  (_key, value) => (typeof value === 'bigint' ? `${value}n` : value),
  1
)

const sessions = new Map<number, string>()
for (const match of text.matchAll(/"sessionID": (\d+)/g)) {
  const id = Number(match[1])
  if (id !== 0 && !sessions.has(id)) sessions.set(id, `S${sessions.size + 1}`)
}
let out = text
for (const [id, name] of sessions) out = out.replaceAll(String(id), name)
process.stdout.write(`${out}\n`)
