import { readFileSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

import { SceneGraph } from '@pairdraw/scene-graph'
import { faceLoadKey } from '@pairdraw/scene-graph/font-style'

import { SkiaRenderer } from '@pairdraw/core/canvas'
import { initCanvasKit } from '@pairdraw/core/io/formats/raster'
import {
  fontManager,
  readFontReadiness,
  resolveFontReadiness,
  type WebFontProviderId
} from '@pairdraw/core/text'
import { NOTO_COLOR_EMOJI_FAMILY } from '@pairdraw/core/text/emoji'

interface ManifestEntry {
  status: number
  contentType: string
  file: string
}

interface Manifest {
  exact: Record<string, ManifestEntry>
}

interface FontRequest {
  kind: 'loadFont' | 'loadRemoteFont' | 'resolveFontReadiness'
  family?: string
  style?: string
  characters?: string
}

interface CacheSeed {
  family: string
  style: string
  file: string
}

interface HostCatalogEntry {
  family: string
  faces: Array<{ weight: number; italic: boolean; style: string }>
}

interface CaseSpec {
  name: string
  providers: Partial<Record<WebFontProviderId, boolean>>
  cacheSeed?: CacheSeed[]
  registeredFonts?: CacheSeed[]
  hostCatalog?: HostCatalogEntry[]
  listFamilies?: boolean
  requests: FontRequest[]
  sample: {
    family: string
    style?: string
    weight: number
    italic: boolean
    fontSize: number
    text: string
  }
}

interface RequestOutcome {
  kind: string
  family: string | null
  style: string | null
  loaded: boolean
  source: string | null
  renderFamily: string | null
  renderShardFamilies: string[]
}

interface CaseRecord {
  name: string
  urls: string[]
  outcomes: RequestOutcome[]
  notoEmojiLoaded: boolean
  notoEmojiSource: string | null
  readiness: {
    faithful: boolean
    faces: Array<{
      family: string
      style: string
      name: string
      status: string
      source: string | null
      substituteFamily: string | null
    }>
  }
  measured: { width: number; height: number } | null
  familyOptions?: Array<{ family: string; source: string }>
  families?: string[]
}

const HERE = dirname(fileURLToPath(import.meta.url))
const RESPONSES_DIR = join(HERE, 'responses')
const MANIFEST: Manifest = JSON.parse(readFileSync(join(RESPONSES_DIR, 'manifest.json'), 'utf8'))

function installBlockedGlobalFetch(): void {
  const blocked = (input: RequestInfo | URL): Promise<Response> => {
    const url = typeof input === 'string' || input instanceof URL ? input.toString() : input.url
    return Promise.reject(new TypeError(`Unexpected live network fetch blocked: ${url}`))
  }
  globalThis.fetch = Object.assign(blocked, {
    preconnect: () => {}
  }) as typeof fetch
}

function makeStubFetch(recordedUrls: string[]) {
  return async (url: string): Promise<Response> => {
    recordedUrls.push(url)
    const entry = MANIFEST.exact[url]
    if (!entry) {
      return new Response(null, { status: 404, statusText: 'Not Found' })
    }
    const bytes = readFileSync(join(RESPONSES_DIR, entry.file))
    return new Response(bytes, {
      status: entry.status,
      headers: { 'content-type': entry.contentType }
    })
  }
}

async function runSingleCase(spec: CaseSpec): Promise<CaseRecord> {
  installBlockedGlobalFetch()

  const ck = await initCanvasKit()
  const surface = ck.MakeSurface(1, 1)
  if (!surface) throw new Error('Failed to create CanvasKit surface')
  const renderer = new SkiaRenderer(ck, surface)
  await renderer.loadFonts()

  const urls: string[] = []
  fontManager.setWebFontFetch(makeStubFetch(urls))
  fontManager.setOnlineFontProviders(spec.providers)

  if (spec.cacheSeed && spec.cacheSeed.length > 0) {
    const cacheMap = new Map<string, ArrayBuffer>()
    for (const seed of spec.cacheSeed) {
      const buf = readFileSync(join(RESPONSES_DIR, seed.file))
      cacheMap.set(`${seed.family}|${seed.style}`, buf.buffer.slice(buf.byteOffset, buf.byteOffset + buf.byteLength))
    }
    fontManager.setDownloadedFontCache({
      async read(family, style) {
        return cacheMap.get(`${family}|${style}`) ?? null
      },
      async write(family, style, data) {
        cacheMap.set(`${family}|${style}`, data.slice(0))
      }
    })
  }

  if (spec.hostCatalog && spec.hostCatalog.length > 0) {
    fontManager.setHostFontCatalog(spec.hostCatalog)
  }

  if (spec.registeredFonts && spec.registeredFonts.length > 0) {
    for (const reg of spec.registeredFonts) {
      const buf = readFileSync(join(RESPONSES_DIR, reg.file))
      const data = buf.buffer.slice(buf.byteOffset, buf.byteOffset + buf.byteLength)
      await fontManager.markLoaded(reg.family, reg.style, data)
    }
  }

  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const node = graph.createNode('TEXT', pageId, {
    name: 'Sample',
    text: spec.sample.text,
    fontFamily: spec.sample.family,
    fontWeight: spec.sample.weight,
    italic: spec.sample.italic,
    ...(spec.sample.style ? { fontStyle: spec.sample.style } : {}),
    fontSize: spec.sample.fontSize,
    textAutoResize: 'WIDTH_AND_HEIGHT'
  })

  const outcomes: RequestOutcome[] = []
  for (const req of spec.requests) {
    if (req.kind === 'resolveFontReadiness') {
      await resolveFontReadiness(graph, [pageId])
      const style = spec.sample.style ?? faceLoadKey(spec.sample.weight, spec.sample.italic)
      outcomes.push({
        kind: req.kind,
        family: spec.sample.family,
        style,
        loaded: fontManager.isStyleLoaded(spec.sample.family, style),
        source: fontManager.loadedFontSource(spec.sample.family, style),
        renderFamily: fontManager.renderFamily(spec.sample.family, style),
        renderShardFamilies: fontManager.renderShardFamilies(spec.sample.family, style)
      })
      continue
    }
    const family = req.family ?? spec.sample.family
    const style = req.style ?? 'Regular'
    const chars = req.characters ?? ''
    const data =
      req.kind === 'loadRemoteFont'
        ? await fontManager.loadRemoteFont(family, style, chars)
        : await fontManager.loadFont(family, style, chars)
    outcomes.push({
      kind: req.kind,
      family,
      style,
      loaded: data !== null,
      source: fontManager.loadedFontSource(family, style),
      renderFamily: fontManager.renderFamily(family, style),
      renderShardFamilies: fontManager.renderShardFamilies(family, style)
    })
  }

  const familyOptions = spec.listFamilies ? await fontManager.listFamilyOptions() : undefined
  const families = spec.listFamilies ? await fontManager.listFamilies() : undefined
  const readiness = readFontReadiness(graph, [pageId])
  const measured = renderer.measureTextNode(node)
  renderer.destroy()

  return {
    name: spec.name,
    urls,
    outcomes,
    notoEmojiLoaded: fontManager.isStyleLoaded(NOTO_COLOR_EMOJI_FAMILY, 'Regular'),
    notoEmojiSource: fontManager.loadedFontSource(NOTO_COLOR_EMOJI_FAMILY, 'Regular'),
    readiness: {
      faithful: readiness.faithful,
      faces: readiness.faces.map((f) => ({
        family: f.family,
        style: f.style,
        name: f.name,
        status: f.status,
        source: f.source,
        substituteFamily: f.substituteFamily
      }))
    },
    measured: measured ? { width: measured.width, height: measured.height } : null,
    ...(familyOptions ? { familyOptions } : {}),
    ...(families ? { families } : {})
  }
}

async function main(): Promise<void> {
  const args = process.argv.slice(2)
  const caseIdx = args.indexOf('--case')
  const cases: CaseSpec[] = JSON.parse(readFileSync(join(HERE, 'cases.json'), 'utf8'))

  if (caseIdx !== -1) {
    const name = args[caseIdx + 1]
    const spec = cases.find((c) => c.name === name)
    if (!spec) throw new Error(`Unknown case: ${name}`)
    const result = await runSingleCase(spec)
    process.stdout.write(JSON.stringify(result))
    return
  }

  const outIdx = args.indexOf('--out')
  const outPath = outIdx !== -1 ? resolve(args[outIdx + 1]) : join(HERE, 'recorded.json')
  const scriptPath = fileURLToPath(import.meta.url)

  const records: CaseRecord[] = []
  for (const spec of cases) {
    const proc = Bun.spawnSync(['bun', scriptPath, '--case', spec.name], {
      stdout: 'pipe',
      stderr: 'pipe',
      env: { ...process.env, CI: undefined }
    })
    if (proc.exitCode !== 0) {
      const stderr = new TextDecoder().decode(proc.stderr)
      throw new Error(`Case ${spec.name} failed (exit ${proc.exitCode}):\n${stderr}`)
    }
    const stdout = new TextDecoder().decode(proc.stdout)
    records.push(JSON.parse(stdout) as CaseRecord)
  }

  writeFileSync(outPath, `${JSON.stringify(records, null, 2)}\n`)
  console.log(`Recorded ${records.length} cases to ${outPath}`)
}

await main()
