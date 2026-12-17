/**
 * Regenerates the E10 font catalog (`rust/shared/core-editor/src/e10/font_catalog.txt`) from the
 * provider responses the recorder serves (`rust/parity/fonts/responses/catalog/`): the Google
 * Fonts metadata, the Material Symbols icon metadata and the Fontsource family list (ADR-043).
 * The TS oracle lists these families from the same recorded bodies, so a re-recording offline is
 * reproducible. Icons are read from the recorded responses by the providers, not compiled in.
 *
 * Usage: env -u CI bun rust/parity/core-engine/e10/generate-catalog.ts
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const HERE = import.meta.dirname
const RESPONSES = join(HERE, '../../fonts/responses')
const RUST_E10 = join(HERE, '../../../shared/core-editor/src/e10')

interface ManifestEntry {
  status: number
  contentType: string
  file: string
}

interface Manifest {
  exact: Record<string, ManifestEntry>
}

const manifest: Manifest = JSON.parse(readFileSync(join(RESPONSES, 'manifest.json'), 'utf8'))
const bodyOf = (url: string): string => {
  const entry = manifest.exact[url]
  if (!entry) throw new Error(`no recorded response for ${url}`)
  return readFileSync(join(RESPONSES, entry.file), 'utf8')
}

const GOOGLE = 'https://fonts.google.com/metadata/fonts'
const GOOGLE_ICONS = 'https://fonts.google.com/metadata/icons?key=material_symbols&incomplete=true'
const FONTSOURCE = 'https://api.fontsource.org/v1/fonts'

const google: { familyMetadataList: { family: string }[] } = JSON.parse(bodyOf(GOOGLE))
const googleFamilies = google.familyMetadataList.map((entry) => entry.family)
const iconsText = bodyOf(GOOGLE_ICONS)
const googleIconFamilies: string[] = JSON.parse(iconsText.slice(iconsText.indexOf('\n') + 1)).families
const fontsource: { family: string }[] = JSON.parse(bodyOf(FONTSOURCE))
const fontsourceFamilies = fontsource.map((entry) => entry.family)

// `fontManager.listFamilyOptions()`: Inter bundled, then the enabled providers (Google, then
// Fontsource) in order, deduplicated and sorted with `localeCompare`, as `listAvailableFonts` does.
const families = [
  ...new Set(['Inter', ...googleFamilies, ...googleIconFamilies, ...fontsourceFamilies])
].sort((a, b) => a.localeCompare(b))
writeFileSync(join(RUST_E10, 'font_catalog.txt'), `${families.join('\n')}\n`)

