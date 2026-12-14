/**
 * Verifies captured renderer fixtures (`rust/parity/render/capture.sh <dir>`):
 * 1. Every new renderer fixture (`r2-`..`r10-`) is present and its `.export.png` is not a single
 *    solid colour (at least two distinct RGBA pixels).
 * 2. No two captured fixtures in the directory have byte-identical `.direct.rgba`.
 */
import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'

import { initCanvasKit } from '../../../packages/core/src/io/formats/raster/index.ts'
import { RENDERER_FIXTURES, REPO } from './fixtures.ts'

const DIR = resolve(process.argv[2] ?? join(REPO, 'rust/target/render-parity/fx'))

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

function hasMultipleColors(pixels: Uint8Array): { ok: boolean; firstHex: string; diffAt: number } {
  if (pixels.length < 4) return { ok: false, firstHex: 'empty', diffAt: -1 }
  const r0 = pixels[0] ?? 0
  const g0 = pixels[1] ?? 0
  const b0 = pixels[2] ?? 0
  const a0 = pixels[3] ?? 0
  const firstHex = [r0, g0, b0, a0].map((v) => v.toString(16).padStart(2, '0')).join('')
  for (let i = 4; i < pixels.length; i += 4) {
    if (
      pixels[i] !== r0 ||
      pixels[i + 1] !== g0 ||
      pixels[i + 2] !== b0 ||
      pixels[i + 3] !== a0
    ) {
      return { ok: true, firstHex, diffAt: i / 4 }
    }
  }
  return { ok: false, firstHex, diffAt: -1 }
}

async function main(): Promise<void> {
  const manifestText = await readFile(join(DIR, 'manifest.tsv'), 'utf8')
  const rows = parseManifest(manifestText)
  const manifestNames = new Set(rows.map((row) => row.name))

  const failures: string[] = []
  const newFixtures = RENDERER_FIXTURES.filter((fixture) => !fixture.name.startsWith('r1-'))
  for (const fixture of newFixtures) {
    if (!manifestNames.has(fixture.name)) {
      failures.push(`missing fixture in manifest: ${fixture.name}`)
    }
  }

  const ck = await initCanvasKit()
  for (const fixture of newFixtures) {
    if (!manifestNames.has(fixture.name)) continue
    const pngBytes = new Uint8Array(await readFile(join(DIR, `${fixture.name}.export.png`)))
    const img = ck.MakeImageFromEncoded(pngBytes)
    if (!img) {
      failures.push(`${fixture.name}: failed to decode .export.png`)
      continue
    }
    const width = img.width()
    const height = img.height()
    const pixels = img.readPixels(0, 0, {
      width,
      height,
      colorType: ck.ColorType.RGBA_8888,
      alphaType: ck.AlphaType.Premul,
      colorSpace: ck.ColorSpace.SRGB
    })
    img.delete()
    if (!(pixels instanceof Uint8Array)) {
      failures.push(`${fixture.name}: readPixels returned null`)
      continue
    }
    const check = hasMultipleColors(pixels)
    if (!check.ok) {
      failures.push(`${fixture.name}: .export.png is a single colour (#${check.firstHex})`)
    } else {
      console.log(
        `OK png  ${fixture.name} (${width}x${height}, first=#${check.firstHex}, diffAtPx=${check.diffAt})`
      )
    }
  }

  const hashes = new Map<string, string>()
  for (const row of rows) {
    const rgba = new Uint8Array(await readFile(join(DIR, `${row.name}.direct.rgba`)))
    const hash = createHash('sha256').update(rgba).digest('hex')
    const existing = hashes.get(hash)
    if (existing) {
      failures.push(`duplicate .direct.rgba: ${row.name} === ${existing} (sha256=${hash})`)
    } else {
      hashes.set(hash, row.name)
    }
  }

  console.log(
    `checked ${newFixtures.length} new fixtures (.export.png non-uniform) and ${rows.length} total fixtures (unique .direct.rgba)`
  )
  if (failures.length > 0) {
    for (const failure of failures) console.error(`FAIL: ${failure}`)
    process.exit(1)
  }
  console.log('ALL CHECKS PASSED')
}

await main()
