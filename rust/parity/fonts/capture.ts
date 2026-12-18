// Captures live provider responses (real Google Fonts stylesheets/fonts and Fontsource metadata)
// into `rust/parity/fonts/responses/web/` and adds them to the one responses manifest, so the
// recorders answer the real provider requests the product makes (ADR-043). Run once when a
// fixture needs a family not yet recorded:
//   env -u CI bun rust/parity/fonts/capture.ts
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'

const HERE = import.meta.dirname
const RESPONSES = join(HERE, 'responses')
const MANIFEST = join(RESPONSES, 'manifest.json')
const WEB = join(RESPONSES, 'web')

/** Provider catalogs captured live from their public endpoints, overwritten on every run. */
const CATALOGS: ReadonlyArray<{ url: string; file: string; browserUA?: boolean }> = [
  {
    url: 'https://fonts.google.com/metadata/fonts',
    file: 'catalog/google.json',
    browserUA: true
  },
  { url: 'https://api.fontsource.org/v1/fonts', file: 'catalog/fontsource.json' },
  {
    url: 'https://fonts.google.com/metadata/icons?key=material_symbols&incomplete=true',
    file: 'catalog/google-icons.txt',
    browserUA: true
  }
]

/** Responses that were hand-written before live capture: recaptured to the same file. */
const RECAPTURE: Readonly<Record<string, string>> = {
  'https://fonts.googleapis.com/css2?family=Noto Color Emoji:ital,wght@0,400':
    'css/google-noto-emoji.css',
  'https://fonts.bunny.net/list': 'bunny-meta.json',
  'https://fonts.googleapis.com/css2?family=Material Symbols Rounded:opsz,wght,FILL,GRAD@20..48,100..700,0..1,-50..200':
    'css/google-material-symbols.css'
}

/** Synthetic families and hand-written stub entries removed from the manifest. */
const PRUNED_URL_PREFIXES: readonly string[] = [
  'https://fonts.googleapis.com/css2?family=Stub',
  'https://fonts.gstatic.com/s/stub',
  'https://api.fontsource.org/v1/fonts/stub-source',
  'https://api.fontsource.org/v1/variable/stub-source',
  'https://cdn.jsdelivr.net/fontsource/fonts/stub-source',
  'https://fonts.bunny.net/css?family=stub-bunny',
  'https://fonts.bunny.net/stub-bunny',
  'https://api.fontshare.com/v2/css?f[]=stub-share',
  'https://cdn.fontshare.com/wf/stub-share'
]
const PRUNED_URLS: readonly string[] = [
  'https://fonts.googleapis.com/css2?family=Noto Color Emoji:ital,wght@0,400&text=%F0%9F%98%80'
]
const PRUNED_FILES: readonly string[] = [
  'google-meta.json',
  'fontsource-meta.json',
  'google-icons-meta.txt',
  'catalog/manifest.json'
]

const BROWSER_UA =
  'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/121.0.0.0 Safari/537.36'

/** Real provider requests the recordings make for fixture documents (families in `.pen`/`.fig`). */
const URLS: readonly string[] = [
  'https://api.fontsource.org/v1/fonts/galada',
  'https://api.fontsource.org/v1/fonts/geist',
  'https://api.fontsource.org/v1/fonts/inter',
  'https://api.fontsource.org/v1/fonts/jetbrains-mono',
  'https://api.fontsource.org/v1/fonts/noto-color-emoji',
  'https://api.fontsource.org/v1/fonts/noto-naskh-arabic',
  'https://api.fontsource.org/v1/fonts/noto-sans-arabic',
  'https://api.fontsource.org/v1/variable/geist',
  'https://api.fontsource.org/v1/variable/jetbrains-mono',
  'https://api.fontsource.org/v1/variable/noto-naskh-arabic',
  'https://api.fontsource.org/v1/variable/noto-sans-arabic',
  'https://fonts.googleapis.com/css2?family=Galada:ital,wght@0,400',
  'https://fonts.googleapis.com/css2?family=Geist:ital,wght@0,100..900',
  'https://fonts.googleapis.com/css2?family=Geist:ital,wght@0,100;0,200;0,300;0,400;0,500;0,600;0,700;0,800;0,900;1,100;1,200;1,300;1,400;1,500;1,600;1,700;1,800;1,900',
  'https://fonts.googleapis.com/css2?family=Inter:ital,wght@0,100;0,200;0,300;0,400;0,500;0,600;0,700;0,800;0,900;1,100;1,200;1,300;1,400;1,500;1,600;1,700;1,800;1,900',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800',
  'https://fonts.googleapis.com/css2?family=Noto Naskh Arabic:ital,wght@0,400..700',
  'https://fonts.googleapis.com/css2?family=Noto Sans Arabic:ital,wdth,wght@0,62.5..100,100..900',
  'https://cdn.jsdelivr.net/fontsource/fonts/galada@5.3.1/latin-400-normal.woff2',
  'https://cdn.jsdelivr.net/fontsource/fonts/geist:vf@latest/cyrillic-ext-wght-normal.woff2',
  'https://cdn.jsdelivr.net/fontsource/fonts/geist:vf@latest/cyrillic-wght-normal.woff2',
  'https://cdn.jsdelivr.net/fontsource/fonts/geist:vf@latest/latin-ext-wght-normal.woff2',
  'https://cdn.jsdelivr.net/fontsource/fonts/geist:vf@latest/latin-wght-normal.woff2',
  'https://cdn.jsdelivr.net/fontsource/fonts/geist:vf@latest/vietnamese-wght-normal.woff2',
  'https://cdn.jsdelivr.net/fontsource/fonts/jetbrains-mono:vf@latest/latin-wght-normal.woff2',
  'https://cdn.jsdelivr.net/fontsource/fonts/noto-naskh-arabic:vf@latest/arabic-wght-normal.woff2',
  'https://cdn.jsdelivr.net/fontsource/fonts/noto-sans-arabic:vf@latest/arabic-standard-normal.woff2',
  'https://fonts.googleapis.com/css2?family=Galada:ital,wght@0,400&text=.ACaenort',
  'https://fonts.googleapis.com/css2?family=Galada:ital,wght@0,400&text=Aa',
  'https://fonts.googleapis.com/css2?family=Galada:ital,wght@0,400&text=AEINORTUVa',
  'https://fonts.googleapis.com/css2?family=Geist:ital,wght@0,100..900&text=%20-.1234579ACDLMNPRSXabcdefghilmnoprstuvwxy%E2%80%94',
  'https://fonts.googleapis.com/css2?family=Geist:ital,wght@0,100..900&text=%20-.1234579ACDHLMNPRSWXabcdefghilmnoprstuvwxy%E2%80%94',
  'https://fonts.googleapis.com/css2?family=Geist:ital,wght@0,100..900&text=%20-.345ALNSacdefghilnoprstuvw',
  'https://fonts.googleapis.com/css2?family=Geist:ital,wght@0,100..900&text=%20-.Lacdefghilnoprstvw',
  'https://fonts.googleapis.com/css2?family=Geist:ital,wght@0,100..900&text=%20345Slo',
  'https://fonts.googleapis.com/css2?family=Galada:ital,wght@0,400&text=%20.345ACSaelnort',
  'https://fonts.googleapis.com/css2?family=Geist:ital,wght@0,100..900&text=%20.345ACSaelnort',
  'https://fonts.googleapis.com/css2?family=Geist:ital,wght@0,100..900&text=%20ASacortu',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=%20-.1234579ACDLMNPRSXabcdefghilmnoprstuvwxy%E2%80%94',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=%20-.1234579ACDHLMNPRSWXabcdefghilmnoprstuvwxy%E2%80%94',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=%20-.12CDSacdefgilmnoprstuy',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=%20-.159ACNPSacdefghilmnoprstv',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=%20-.257ACRSXabcdefilmnoprstuvxy',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=%20-.345ALNSacdefghilnoprstuvw',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=%20-.Cacdefghilmnoprst',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=%20-.Rabcdefilmnoprstux',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=%20159Slo',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=%20257Slo',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=%20DNRSacdeimnoprstu',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=%20NPadefhinort',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=%20Radenrtu',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=%E2%80%94',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=-9Siprt',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=Aceitv',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=Dceinoprst',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=Maceint',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=Naem',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=New',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=Sastu',
  'https://fonts.googleapis.com/css2?family=Noto Naskh Arabic:ital,wght@0,400..700&text=%D8%A7%D8%A8%D8%AD%D8%B1%D8%B9%D9%84%D9%85',
  'https://fonts.googleapis.com/css2?family=Noto Sans Arabic:ital,wdth,wght@0,62.5..100,100..900&text=%D8%A7%D8%A8%D8%AD%D8%B1%D8%B9%D9%84%D9%85',
  'https://cdn.jsdelivr.net/fontsource/fonts/noto-naskh-arabic:vf@latest/latin-wght-normal.woff2',
  'https://fonts.googleapis.com/css2?family=Geist:ital,wght@0,100..900&text=Bdlo',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100;0,200;0,300;0,400;0,500;0,600;0,700;0,800;1,100;1,200;1,300;1,400;1,500;1,600;1,700;1,800',
  'https://fonts.googleapis.com/css2?family=Noto Naskh Arabic:ital,wght@0,400..700&text=%20%D8%A7%D8%A8%D8%AD%D8%B1%D8%B9%D9%84%D9%85',
  'https://fonts.googleapis.com/css2?family=Geist:ital,wght@0,100..900&text=%201%E2%80%8D%E2%83%A3%F0%9F%87%AF%F0%9F%87%B5%F0%9F%8F%BD%F0%9F%91%8D%F0%9F%91%A6%F0%9F%91%A7%F0%9F%91%A8%F0%9F%91%A9%F0%9F%AB%A8%EF%B8%8F',
  'https://fonts.googleapis.com/css2?family=JetBrains Mono:ital,wght@0,100..800&text=Bnotu',
  'https://cdn.jsdelivr.net/fontsource/fonts/noto-sans-arabic:vf@latest/latin-standard-normal.woff2',
  'https://fonts.googleapis.com/css2?family=Noto Naskh Arabic:ital,wght@0,400..700&text=%20%3AAIMabcehinort%D8%A7%D8%A8%D8%A9%D8%AD%D8%B1%D8%B9%D9%84%D9%85%D9%8A%D9%A1%D9%A2%D9%A3',
  'https://fonts.googleapis.com/css2?family=Noto Naskh Arabic:ital,wght@0,400..700&text=%20%3AAIMabcehinort%D8%A7%D8%A8%D8%A9%D8%AD%D8%B1%D8%B9%D9%84%D9%85%D9%8A%D9%A1%D9%A2%D9%A3%EF%BA%8D%EF%BA%8E%EF%BA%91%EF%BA%92%EF%BA%94%EF%BA%A3%EF%BA%AE%EF%BB%8C%EF%BB%9F%EF%BB%A2%EF%BB%A3%EF%BB%B4',
  'https://fonts.googleapis.com/css2?family=Noto Naskh Arabic:ital,wght@0,400..700&text=%D8%A7%D8%A8%D8%A9%D8%B1%D8%B9%D9%84%D9%8A%D9%A1%D9%A2%D9%A3',
  'https://fonts.googleapis.com/css2?family=Noto Sans Arabic:ital,wdth,wght@0,62.5..100,100..900&text=%20%3AAIMabcehinort%D8%A7%D8%A8%D8%A9%D8%AD%D8%B1%D8%B9%D9%84%D9%85%D9%8A%D9%A1%D9%A2%D9%A3',
  'https://fonts.googleapis.com/css2?family=Noto Sans Arabic:ital,wdth,wght@0,62.5..100,100..900&text=%20%3AAIMabcehinort%D8%A7%D8%A8%D8%A9%D8%AD%D8%B1%D8%B9%D9%84%D9%85%D9%8A%D9%A1%D9%A2%D9%A3%EF%BA%8D%EF%BA%8E%EF%BA%91%EF%BA%92%EF%BA%94%EF%BA%A3%EF%BA%AE%EF%BB%8C%EF%BB%9F%EF%BB%A2%EF%BB%A3%EF%BB%B4',
  'https://fonts.googleapis.com/css2?family=Noto Sans Arabic:ital,wdth,wght@0,62.5..100,100..900&text=%D8%A7%D8%A8%D8%A9%D8%B1%D8%B9%D9%84%D9%8A%D9%A1%D9%A2%D9%A3',
  // Real families that replaced the synthetic fixtures (decision WEB4-B): a static Google
  // family (PT Sans), the variable Geist family's glyph subsets, a Fontsource-only family
  // (Aileron), a Bunny family (Alef) and a Fontshare variable family (General Sans).
  'https://fonts.googleapis.com/css2?family=PT Sans:ital,wght@0,400',
  'https://fonts.googleapis.com/css2?family=PT Sans:ital,wght@0,700',
  'https://fonts.googleapis.com/css2?family=Geist:ital,wght@0,100..900&text=Helo',
  'https://fonts.googleapis.com/css2?family=Geist:ital,wght@0,100..900&text=HWdelor',
  'https://api.fontsource.org/v1/fonts/aileron',
  'https://cdn.jsdelivr.net/fontsource/fonts/aileron@5.3.1/latin-700-italic.woff2',
  'https://cdn.jsdelivr.net/fontsource/fonts/noto-sans-arabic:vf@latest/latin-ext-standard-normal.woff2',
  'https://fonts.bunny.net/css?family=alef:700',
  'https://api.fontshare.com/v2/css?f[]=general-sans@1',
  'https://fonts.googleapis.com/css2?family=Material Symbols Rounded:opsz,wght,FILL,GRAD@20..48,100..700,0..1,-50..200'
]

interface ManifestEntry {
  status: number
  contentType: string
  file: string
}
interface Manifest {
  exact: Record<string, ManifestEntry>
}

function extension(contentType: string): string {
  if (contentType.includes('css')) return 'css'
  if (contentType.includes('json')) return 'json'
  if (contentType.includes('woff2')) return 'woff2'
  if (contentType.includes('font/ttf') || contentType.includes('truetype')) return 'ttf'
  if (contentType.includes('woff') || contentType.includes('font')) return 'bin'
  return 'txt'
}

const captured = new Set<string>()

async function fetchBytes(url: string): Promise<{ response: Response; bytes: Uint8Array }> {
  const headers: Record<string, string> = {}
  if (
    url.startsWith('https://fonts.googleapis.com/') ||
    url.startsWith('https://fonts.google.com/')
  ) {
    headers['user-agent'] = BROWSER_UA
  }
  const response = await fetch(url, { headers })
  if (!response.ok) throw new Error(`${url}: ${response.status}`)
  return { response, bytes: new Uint8Array(await response.arrayBuffer()) }
}

async function capture(url: string, manifest: Manifest): Promise<void> {
  if (captured.has(url)) return
  captured.add(url)
  let entry = manifest.exact[url]
  let bytes: Uint8Array | null = null
  const recaptureFile = RECAPTURE[url]
  if (!entry || recaptureFile) {
    const { response, bytes: fetched } = await fetchBytes(url)
    const contentType = response.headers.get('content-type') ?? 'application/octet-stream'
    bytes = fetched
    const hash = createHash('sha256').update(url).digest('hex').slice(0, 16)
    const file = recaptureFile ?? `web/${hash}.${extension(contentType)}`
    mkdirSync(dirname(join(RESPONSES, file)), { recursive: true })
    writeFileSync(join(RESPONSES, file), bytes)
    entry = { status: response.status, contentType, file }
    manifest.exact[url] = entry
    console.log(`${response.status} ${bytes.length} ${url} -> ${file}`)
  }
  if (entry.contentType.includes('css') || entry.file.endsWith('.css')) {
    const css = new TextDecoder().decode(bytes ?? readFileSync(join(RESPONSES, entry.file)))
    for (const match of css.matchAll(/url\((['"]?)([^)'"]+)\1\)/g)) {
      const raw = match[2]!.trim()
      if (raw.startsWith('data:')) continue
      if (!raw.startsWith('http') && !raw.startsWith('//')) continue
      const url = raw.startsWith('//') ? `https:${raw}` : raw
      await capture(url, manifest)
    }
  }
}

/** Fontshare pages the family list: capture every page until `has_more` is false. */
async function captureFontsharePages(manifest: Manifest): Promise<void> {
  let offset = 0
  for (;;) {
    const url = `https://api.fontshare.com/v2/fonts?offset=${offset}&limit=100`
    const { response, bytes } = await fetchBytes(url)
    const contentType = response.headers.get('content-type') ?? 'application/octet-stream'
    const file = offset === 0 ? 'fontshare-meta.json' : `fontshare-meta-${offset}.json`
    writeFileSync(join(RESPONSES, file), bytes)
    manifest.exact[url] = { status: response.status, contentType, file }
    captured.add(url)
    console.log(`${response.status} ${bytes.length} ${url} -> ${file}`)
    const json = JSON.parse(new TextDecoder().decode(bytes)) as { has_more?: boolean }
    if (!json.has_more) break
    offset += 100
  }
}

async function captureCatalog(url: string, file: string, manifest: Manifest): Promise<void> {
  const { response, bytes } = await fetchBytes(url)
  const contentType = response.headers.get('content-type') ?? 'application/octet-stream'
  writeFileSync(join(RESPONSES, file), bytes)
  manifest.exact[url] = { status: response.status, contentType, file }
  console.log(`${response.status} ${bytes.length} ${url} -> ${file}`)
}

const manifest: Manifest = JSON.parse(readFileSync(MANIFEST, 'utf8'))
for (const catalog of CATALOGS) await captureCatalog(catalog.url, catalog.file, manifest)
await captureFontsharePages(manifest)
for (const url of [...URLS, ...Object.keys(RECAPTURE)]) await capture(url, manifest)
for (const url of Object.keys(manifest.exact)) {
  const entry = manifest.exact[url]
  if (!entry) continue
  if (
    PRUNED_URL_PREFIXES.some((prefix) => url.startsWith(prefix)) ||
    PRUNED_URLS.includes(url) ||
    PRUNED_FILES.includes(entry.file) ||
    entry.file.startsWith('css/google-stub-') ||
    entry.file.startsWith('css/bunny-stub-') ||
    entry.file.startsWith('css/fontshare-stub-')
  ) {
    delete manifest.exact[url]
  }
}
manifest.exact = Object.fromEntries(
  Object.entries(manifest.exact).sort(([a], [b]) => a.localeCompare(b))
)
writeFileSync(MANIFEST, `${JSON.stringify(manifest, null, 2)}\n`)
