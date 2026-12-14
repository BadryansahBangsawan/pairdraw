// Hermetic font state for every recording: no web font provider on any fontManager the process
// can reach, and no external network. A recording made under this preload cannot change with what
// Google, Fontsource or Bunny serve, so two runs give the same bytes.
//
// The one face a recording loads from the network is Noto Color Emoji, which `text/prepare.ts`
// loads for the emoji no document face draws: the provider is answered from the committed bodies
// in `rust/parity/fonts` (ADR-043 amendment), so the coloured emoji images TS draws are recorded
// and replayed from that same OFL file run to run.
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

/** No web font provider and no web-font fetch proxy, on every reachable manager. */
export function installHermeticFonts(): void {
  for (const manager of managers) {
    manager.setOnlineFontProviders({})
    manager.setWebFontFetch?.(null)
  }
}

installHermeticFonts()

interface ManifestEntry {
  status: number
  contentType: string
  file: string
}

const RESPONSES = new URL('./fonts/responses/', import.meta.url)
const MANIFEST: { exact: Record<string, ManifestEntry> } = JSON.parse(
  readFileSync(new URL('manifest.json', RESPONSES), 'utf8')
)

/** Google's stylesheet for a family, whatever glyph subset its `text` parameter asks for. */
const NOTO_EMOJI_CSS = 'https://fonts.googleapis.com/css2?family=Noto Color Emoji'

/** The recorded provider bodies, answered without a network. */
function recordedWebFontFetch(): (url: string) => Promise<Response> {
  return async (url: string) => {
    const entry =
      MANIFEST.exact[url] ??
      (url.startsWith(NOTO_EMOJI_CSS) ? MANIFEST.exact[NOTO_EMOJI_CSS] : undefined)
    if (!entry) {
      if (process.env.PAIRDRAW_RECORD_LOG_BLOCKED === '1') console.error(`[stub 404] ${url}`)
      return new Response(null, { status: 404, statusText: 'Not Found' })
    }
    const bytes = readFileSync(new URL(entry.file, RESPONSES))
    return new Response(bytes, {
      status: entry.status,
      headers: { 'content-type': entry.contentType }
    })
  }
}

/**
 * The online providers the recorders replay from committed bodies (`rust/parity/fonts`). Google is
 * on because it serves Noto Color Emoji; every other request it would make is answered by the
 * recording (or a 404), never by the network, exactly as `setWebFontFetch` stubs it in tests.
 */
export function installRecordedWebFonts(): void {
  const fetcher = recordedWebFontFetch()
  for (const manager of managers) {
    manager.setOnlineFontProviders({ google: true })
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

/** External requests fail at once, as on a Mac with no network; loopback stays open for RPC. */
globalThis.fetch = ((input: RequestInfo | URL, init?: RequestInit) => {
  const url =
    typeof input === 'string' ? input : input instanceof URL ? input.toString() : input.url
  if (isLocalURL(url)) return networkFetch(input, init)
  if (process.env.PAIRDRAW_RECORD_LOG_BLOCKED === '1') console.error(`[blocked] ${url}`)
  return Promise.reject(new TypeError(`offline recording: blocked ${url}`))
}) as typeof fetch
