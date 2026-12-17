// Hermetic font state for every recording: no external network, and the online providers
// (`DEFAULT_WEB_FONT_PROVIDER_SETTINGS`: Google and Fontsource) are answered from the committed
// bodies in `rust/parity/fonts` (ADR-043), so a recording made under this preload cannot change
// with what Google, Fontsource or Bunny serve: two runs give the same bytes. The catalogs are the
// real provider bodies (decision B), so Noto Color Emoji is unresolvable by default; only the
// opt-in `PAIRDRAW_COLOUR_EMOJI=1` serves the committed full Noto Color Emoji TTF for the colour
// capture set (`gap1c`), as the Rust `RecordedFontFetch` does.
// `installHermeticFonts()` switches every reachable manager offline for a recorder that needs it.
//
// Why every manager: `@pairdraw/core/*` resolves to `packages/core/dist` from a file under
// `packages/cli/` (its tsconfig paths) and to `packages/core/src` from a file under `tests/` or
// `rust/` (the root tsconfig paths). A recorder that uses a CLI module and a core module directly
// holds one manager of each, and switching off only the one the preload itself imported leaves the
// other fetching: `offline.ts` switches off `src`, and the CLI's `dist` manager keeps the default
// providers on (`DEFAULT_WEB_FONT_PROVIDER_SETTINGS`: google and fontsource).
import { readFileSync } from 'node:fs'

const REPO_ROOT = new URL('../../', import.meta.url)

interface RecordingFontManager {
  setOnlineFontProviders(settings: Record<string, boolean>): void
  setWebFontFetch?(fetcher: ((url: string) => Promise<Response>) | null): void
  loadFont(family: string, style: string): Promise<unknown>
}

const managers: RecordingFontManager[] = []

const add = (module: unknown): void => {
  const manager = (module as { fontManager?: RecordingFontManager }).fontManager
  if (!manager || managers.includes(manager)) return
  managers.push(manager)
}

for (const path of ['packages/core/src/text/index.ts', 'packages/core/dist/text/index.js']) {
  try {
    add(await import(new URL(path, REPO_ROOT).href))
  } catch (error) {
    // A tree whose packages are not built yet has only the source copy.
    if (path.includes('/src/')) throw error
  }
}

/** The font managers this process can reach, the source copy first. */
export function hermeticFontManagers(): readonly RecordingFontManager[] {
  return managers
}

/** Whether `installHermeticFonts` turned the recorders' network fetches off. */
let hermeticallyOffline = false

/** No web font provider and no web-font fetch proxy, on every reachable manager. */
export function installHermeticFonts(): void {
  hermeticallyOffline = true
  for (const manager of managers) {
    manager.setOnlineFontProviders({})
    manager.setWebFontFetch?.(null)
  }
}

// The recorded provider switch is installed at the bottom of this module, once the manifest and
// fetch are defined.

interface ManifestEntry {
  status: number
  contentType: string
  file: string
}

// One manifest for every recorded response: provider catalogs, web-font fixtures and icon bodies.
const RESPONSES = new URL('./fonts/responses/', import.meta.url)
const MANIFEST: { exact: Record<string, ManifestEntry> } = JSON.parse(
  readFileSync(new URL('manifest.json', RESPONSES), 'utf8')
)

/** Google's stylesheet URL for a family, whatever glyph subset its `text` parameter asks for. */
const NOTO_EMOJI_CSS_URL =
  /^https:\/\/fonts\.googleapis\.com\/css2\?family=Noto[ +]Color[ +]Emoji:ital,wght@0,400/

/// The committed full Noto Color Emoji TTF the opt-in colour set records with (ADR-043 amendment).
const COLOUR_EMOJI_CSS = `@font-face {
  font-family: 'Noto Color Emoji';
  font-style: normal;
  font-weight: 400;
  src: url(https://fonts.gstatic.com/s/notocoloremoji/v1/noto-emoji.ttf) format('truetype');
}
`

/// Whether a capture/replay asked for the recorded colour emoji face (`PAIRDRAW_COLOUR_EMOJI=1`
/// or `installRecordedWebFonts({ colourEmoji: true })`).
let colourEmojiOptIn = process.env.PAIRDRAW_COLOUR_EMOJI === '1'

const GOOGLE_METADATA = 'https://fonts.google.com/metadata/fonts'

/** The live Google catalog with Noto Color Emoji's subsets letting the opt-in `text=` fetch it. */
function colourEmojiMetadata(): Response | null {
  const entry = MANIFEST.exact[GOOGLE_METADATA]
  if (!entry) return null
  const metadata = JSON.parse(readFileSync(new URL(entry.file, RESPONSES), 'utf8')) as {
    familyMetadataList?: Array<{ family?: string; subsets?: string[] }>
  }
  const family = metadata.familyMetadataList?.find((item) => item.family === 'Noto Color Emoji')
  if (!family?.subsets?.includes('latin')) family?.subsets?.push('latin')
  return new Response(JSON.stringify(metadata), {
    status: 200,
    headers: { 'content-type': 'application/json' }
  })
}

/** The recorded response for `url`, or null when it is not recorded. */
function recordedResponse(url: string): Response | null {
  if (colourEmojiOptIn && NOTO_EMOJI_CSS_URL.test(url)) {
    return new Response(COLOUR_EMOJI_CSS, {
      status: 200,
      headers: { 'content-type': 'text/css' }
    })
  }
  if (colourEmojiOptIn && url === GOOGLE_METADATA) {
    const metadata = colourEmojiMetadata()
    if (metadata) return metadata
  }
  const entry = MANIFEST.exact[url]
  if (!entry) return null
  const bytes = readFileSync(new URL(entry.file, RESPONSES))
  return new Response(bytes, {
    status: entry.status,
    headers: { 'content-type': entry.contentType }
  })
}

/** The recorded provider bodies, answered without a network. */
function recordedWebFontFetch(): (url: string) => Promise<Response> {
  return async (url: string) => {
    const recorded = recordedResponse(url)
    if (recorded) return recorded
    if (process.env.PAIRDRAW_RECORD_LOG_BLOCKED === '1') console.error(`[stub 404] ${url}`)
    return new Response(null, { status: 404, statusText: 'Not Found' })
  }
}

/**
 * The TS default online providers (Google and Fontsource on; Bunny and Fontshare off), answered
 * from the committed bodies in `rust/parity/fonts` (or a 404), never the network, exactly as
 * `setWebFontFetch` stubs it in tests. Calling `installHermeticFonts()` afterwards turns them off
 * again. The colour emoji face is served only when a capture asks for it.
 */
export function installRecordedWebFonts(options: { colourEmoji?: boolean } = {}): void {
  hermeticallyOffline = false
  colourEmojiOptIn = options.colourEmoji ?? process.env.PAIRDRAW_COLOUR_EMOJI === '1'
  const fetcher = recordedWebFontFetch()
  for (const manager of managers) {
    manager.setOnlineFontProviders({
      google: true,
      fontsource: true,
      bunny: false,
      fontshare: false
    })
    manager.setWebFontFetch?.(fetcher)
  }
}

installRecordedWebFonts()

const LOOPBACK = /^(localhost|127\.0\.0\.1|\[::1\]|::1)$/

const isLocalURL = (url: string): boolean => {
  if (url.startsWith('file:') || url.startsWith('data:') || url.startsWith('blob:')) return true
  try {
    return LOOPBACK.test(new URL(url).hostname)
  } catch {
    return true
  }
}

const networkFetch = globalThis.fetch

/**
 * External requests answer from the recording, and an unrecorded URL answers 404 as the
 * recorders' Rust `RecordedFontFetch` does, never a thrown error; loopback stays open for RPC.
 */
globalThis.fetch = ((input: RequestInfo | URL, init?: RequestInit) => {
  const url =
    typeof input === 'string' ? input : input instanceof URL ? input.toString() : input.url
  if (isLocalURL(url)) return networkFetch(input, init)
  if (!hermeticallyOffline) {
    const recorded = recordedResponse(url)
    if (recorded) return Promise.resolve(recorded)
  }
  if (process.env.PAIRDRAW_RECORD_LOG_BLOCKED === '1') console.error(`[stub 404] ${url}`)
  return Promise.resolve(new Response(null, { status: 404, statusText: 'Not Found' }))
}) as typeof fetch
