/**
 * Verifies captured overlay fixtures (`rust/parity/render/overlay-capture.sh <dir>`):
 * 1. Every fixture in `OVERLAY_FIXTURES` is present in `manifest.tsv` with `.skp`, `.direct.rgba`,
 *    and `.overlay.json`.
 * 2. Every fixture's `.direct.rgba` draws visible pixels (not empty/transparent and not a single
 *    uniform colour), and its `.skp` deserializes and plays back non-empty pixels in CanvasKit.
 * 3. No two captured fixtures have byte-identical `.direct.rgba` or `.skp`.
 */
import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'

import { initCanvasKit } from '../../../packages/core/src/io/formats/raster/index.ts'
import { REPO } from './fixtures.ts'
import { OVERLAY_FIXTURES } from './overlay-capture.ts'

const DIR = resolve(process.argv[2] ?? join(REPO, 'rust/target/render-parity/overlay'))

interface ManifestRow {
  name: string
  klass: string
  width: number
  height: number
}

function parseManifest(text: string): ManifestRow[] {
  const rows: ManifestRow[] = []
  for (const line of text.split('\n')) {
    const trimmed = line.trim()
    if (!trimmed) continue
    const [name, klass, widthText, heightText] = trimmed.split('\t')
    if (!name || !klass) throw new Error(`malformed manifest row: ${line}`)
    rows.push({
      name,
      klass,
      width: Number(widthText),
      height: Number(heightText)
    })
  }
  return rows
}

function pixelSummary(pixels: Uint8Array): {
  nonTransparent: number
  hasMultipleColors: boolean
  firstHex: string
} {
  if (pixels.length < 4) return { nonTransparent: 0, hasMultipleColors: false, firstHex: 'empty' }
  const r0 = pixels[0] ?? 0
  const g0 = pixels[1] ?? 0
  const b0 = pixels[2] ?? 0
  const a0 = pixels[3] ?? 0
  const firstHex = [r0, g0, b0, a0].map((v) => v.toString(16).padStart(2, '0')).join('')
  let nonTransparent = a0 > 0 ? 1 : 0
  let hasMultipleColors = false
  for (let i = 4; i < pixels.length; i += 4) {
    if ((pixels[i + 3] ?? 0) > 0) nonTransparent++
    if (
      !hasMultipleColors &&
      (pixels[i] !== r0 || pixels[i + 1] !== g0 || pixels[i + 2] !== b0 || pixels[i + 3] !== a0)
    ) {
      hasMultipleColors = true
    }
  }
  return { nonTransparent, hasMultipleColors, firstHex }
}

async function main(): Promise<void> {
  const manifestText = await readFile(join(DIR, 'manifest.tsv'), 'utf8')
  const rows = parseManifest(manifestText)
  const manifestByName = new Map(rows.map((row) => [row.name, row]))

  const failures: string[] = []
  for (const fixture of OVERLAY_FIXTURES) {
    if (!manifestByName.has(fixture.name)) {
      failures.push(`missing fixture in manifest: ${fixture.name}`)
    }
  }

  const ck = await initCanvasKit()
  const rgbaHashes = new Map<string, string>()
  const skpHashes = new Map<string, string>()

  for (const row of rows) {
    const rgba = new Uint8Array(await readFile(join(DIR, `${row.name}.direct.rgba`)))
    const expectedBytes = row.width * row.height * 4
    if (rgba.length !== expectedBytes) {
      failures.push(`${row.name}: expected ${expectedBytes} rgba bytes, got ${rgba.length}`)
      continue
    }
    const directInfo = pixelSummary(rgba)
    if (directInfo.nonTransparent === 0) {
      failures.push(`${row.name}: .direct.rgba is completely transparent (drew nothing)`)
    } else if (!directInfo.hasMultipleColors) {
      failures.push(`${row.name}: .direct.rgba is a single colour (#${directInfo.firstHex})`)
    }

    const skpBytes = new Uint8Array(await readFile(join(DIR, `${row.name}.skp`)))
    const picture = ck.MakePicture(skpBytes)
    if (!picture) {
      failures.push(`${row.name}: .skp failed to deserialize`)
    } else {
      const surface = ck.MakeSurface(row.width, row.height)
      if (!surface) {
        picture.delete()
        failures.push(`${row.name}: failed to allocate playback surface`)
      } else {
        const canvas = surface.getCanvas()
        canvas.clear(ck.Color4f(0, 0, 0, 0))
        canvas.drawPicture(picture)
        const played = canvas.readPixels(0, 0, {
          width: row.width,
          height: row.height,
          colorType: ck.ColorType.RGBA_8888,
          alphaType: ck.AlphaType.Premul,
          colorSpace: ck.ColorSpace.SRGB
        })
        picture.delete()
        surface.dispose()
        if (!(played instanceof Uint8Array)) {
          failures.push(`${row.name}: .skp playback readPixels failed`)
        } else {
          const playedInfo = pixelSummary(played)
          if (playedInfo.nonTransparent === 0) {
            failures.push(`${row.name}: .skp playback drew nothing`)
          }
        }
      }
    }

    const overlayText = await readFile(join(DIR, `${row.name}.overlay.json`), 'utf8')
    if (!overlayText.includes('\\"loadSnapshot\\"')) {
      failures.push(`${row.name}: .overlay.json missing loadSnapshot script`)
    }

    const rgbaHash = createHash('sha256').update(rgba).digest('hex')
    const dupRgba = rgbaHashes.get(rgbaHash)
    if (dupRgba) {
      failures.push(`duplicate .direct.rgba: ${row.name} === ${dupRgba} (sha256=${rgbaHash})`)
    } else {
      rgbaHashes.set(rgbaHash, row.name)
    }

    const skpHash = createHash('sha256').update(skpBytes).digest('hex')
    const dupSkp = skpHashes.get(skpHash)
    if (dupSkp) {
      failures.push(`duplicate .skp: ${row.name} === ${dupSkp} (sha256=${skpHash})`)
    } else {
      skpHashes.set(skpHash, row.name)
    }

    console.log(
      `OK ${row.name} (${row.klass}, ${row.width}x${row.height}, nonTransparentPx=${directInfo.nonTransparent}, skp=${skpBytes.length}B)`
    )
  }

  console.log(
    `checked ${rows.length} overlay fixtures (non-empty .skp & .direct.rgba, all unique)`
  )
  if (failures.length > 0) {
    for (const failure of failures) console.error(`FAIL: ${failure}`)
    process.exit(1)
  }
  console.log('ALL OVERLAY CHECKS PASSED')
}

await main()
