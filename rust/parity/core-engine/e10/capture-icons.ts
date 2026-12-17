/**
 * Captures the Iconify and Material Symbols bodies the E10 icon provider resolves, into
 * `rust/parity/fonts/responses/catalog/` and the manifests both recorders read (ADR-043).
 * Run once when adding an icon input: `env -u CI bun rust/parity/core-engine/e10/capture-icons.ts`.
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const HERE = import.meta.dirname
const RESPONSES = join(HERE, '../../fonts/responses')
const CATALOG = join(RESPONSES, 'catalog')
const MANIFEST = join(RESPONSES, 'manifest.json')

interface Entry {
  status: number
  contentType: string
  file: string
}
interface Manifest {
  exact: Record<string, Entry>
}

const manifest: Manifest = JSON.parse(readFileSync(MANIFEST, 'utf8'))

const UA =
  'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/121.0.0.0 Safari/537.36'
const MATERIAL_AXES = 'opsz,wght,FILL,GRAD@20..48,100..700,0..1,-50..200'
const MATERIAL_SETS: Record<string, string> = {
  'material-symbols-outlined': 'Material Symbols Outlined',
  'material-symbols-rounded': 'Material Symbols Rounded',
  'material-symbols-sharp': 'Material Symbols Sharp',
}

function form(value: string): string {
  return new URLSearchParams({ value }).toString().slice('value='.length)
}

function save(url: string, file: string, contentType: string, bytes: Uint8Array): void {
  writeFileSync(join(CATALOG, file), bytes)
  manifest.exact[url] = { status: 200, contentType, file: `catalog/${file}` }
}

async function iconify(prefix: string, name: string, file: string): Promise<void> {
  const url = `https://api.iconify.design/${prefix}.json?icons=${name}`
  const response = await fetch(url)
  if (!response.ok) throw new Error(`${url}: ${response.status}`)
  save(url, file, 'application/json', new Uint8Array(await response.arrayBuffer()))
}

async function material(prefix: string, name: string, fileBase: string): Promise<void> {
  const family = `${MATERIAL_SETS[prefix]}:${MATERIAL_AXES}`
  const url = `https://fonts.googleapis.com/css2?family=${form(family)}&icon_names=${form(name)}`
  const css = await fetch(url, { headers: { 'user-agent': UA } })
  if (!css.ok) throw new Error(`${url}: ${css.status}`)
  const text = await css.text()
  const fontUrl = /src:\s*url\((https:[^)]+)\)/.exec(text)?.[1]
  if (!fontUrl) throw new Error(`no font URL for ${prefix}:${name}`)
  save(url, `${fileBase}.css`, 'text/css', new TextEncoder().encode(text))
  const file = await fetch(fontUrl)
  if (!file.ok) throw new Error(`${fontUrl}: ${file.status}`)
  save(fontUrl, `${fileBase}.woff2`, 'font/woff2', new Uint8Array(await file.arrayBuffer()))
}

await iconify('lucide', 'star', 'lucide-star.json')
await iconify('lucide', 'edit', 'lucide-edit.json')
await material('material-symbols-outlined', 'home', 'material-symbols-outlined-home')

writeFileSync(MANIFEST, `${JSON.stringify(manifest, null, 2)}\n`)
