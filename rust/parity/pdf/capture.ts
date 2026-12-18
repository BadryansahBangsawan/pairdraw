/**
 * PDF export parity capture (row 3.3, ADR-045). For every fixture it builds the page the way the
 * other render captures do (design JSX into a real `SceneGraph`, text measured with CanvasKit),
 * plans the PDF pages, and writes:
 *
 * - `<name>.json`: everything the Rust replay needs — the scene-graph `loadSnapshot` script, the
 *   page id, the images, the PDF request, the resolved `PDFExportOptions` (fonts, text layout and
 *   fallback files as data), and the expected page list and font report;
 * - `<name>.pdf`: the exact bytes `exportPDFDocument` returned at `003ed1ce49`.
 *
 * The clock and `Math.random` are pinned here, never in the TS sources: jsPDF writes the creation
 * date and a document id from them, so two runs of this recorder with the same pin are identical,
 * and the Rust sandbox installs the same pin (`2026-01-02T03:04:05Z`, a mulberry32 sequence seeded
 * from `PINNED_RANDOM`; a constant breaks jsPDF's PubSub subscriber keys).
 * `capture.sh` runs it with `TZ=UTC` and the hermetic font preload of ADR-043.
 */
import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdir, readFile, rm, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

import { fromUint8Array } from 'js-base64'

import { renderJSX } from '../../../packages/core/dist/design-jsx/index.js'
import {
  renderNodesToSVG,
  renderRegionSVG
} from '../../../packages/core/dist/io/formats/svg/index.js'
import { fontManager } from '../../../packages/core/dist/text/index.js'
import type { ImageFilters, SceneGraph as SceneGraphType } from '@pairdraw/scene-graph'
import { SceneGraph, setIdSession } from '@pairdraw/scene-graph'

// The product CLI's built Core and headless measurer module graph, not a second source copy.
import {
  exportPDFDocument,
  planPDFPages,
  renderPagesToPDFDetailed,
  type PDFFontFace,
  type PDFMode,
  type PDFPageSpec
} from '../../../packages/core/dist/io/formats/pdf/index.js'
import {
  preparePDFFonts,
  withPDFTextLayout
} from '../../../packages/core/dist/io/formats/pdf/prepare.js'
import {
  measureDocumentText,
  measureTextHeadlessly
} from '../../../packages/cli/src/headless.ts'

import { encodeNode } from '../scene-graph/core.ts'

export const REPO = resolve(fileURLToPath(new URL('../../..', import.meta.url)))

// --- Pinned clock and random source -------------------------------------------------------------

/** 2026-01-02T03:04:05.000Z, the instant the Rust sandbox pins too. */
export const FIXED_NOW = Date.UTC(2026, 0, 2, 3, 4, 5)

/**
 * The random source the recorder pins: a mulberry32 sequence seeded from this value, so two runs
 * agree and jsPDF's `Math.random().toString(35)` PubSub subscriber keys stay distinct (a constant
 * would drop the `addFont` subscriber and silently omit embedded fonts). The sandbox installs the
 * same sequence (`record.ts` / core-pdf-export harness).
 */
export const PINNED_RANDOM = 0.5

let randomState = 0
/** Restarts the pinned sequence where jsPDF starts reading, as the Rust entry point does. */
function seedPinnedRandom(): void {
  randomState = Math.floor(PINNED_RANDOM * 4294967296) | 0
}
seedPinnedRandom()
Math.random = () => {
  randomState = (randomState + 0x6d2b79f5) | 0
  let t = Math.imul(randomState ^ (randomState >>> 15), 1 | randomState)
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296
}

const RealDate = Date

/** `new Date()` reads the pinned instant; every other form and the statics stay the real ones. */
const PinnedDate = new Proxy(RealDate, {
  construct(target, args) {
    return args.length === 0 ? new target(FIXED_NOW) : Reflect.construct(target, args)
  },
  get(target, property) {
    return property === 'now' ? () => FIXED_NOW : Reflect.get(target, property, target)
  }
})

globalThis.Date = PinnedDate as DateConstructor
// The scene graph's node ids carry a session number; pin it so the scene JSON names the same ids
// on every run, and the Rust replay rebuilds the graph the plan was made on.
setIdSession(1)

// --- Fixtures -----------------------------------------------------------------------------------

const box = (body: string, width = 480, height = 320) =>
  `<Frame name="Scene" w={${width}} h={${height}} bg="#ffffff">${body}</Frame>`

interface Fixture {
  name: string
  jsx: string
  mode: PDFMode
  ids?: (graph: SceneGraphType) => string[]
  title?: string
  /** A second layer setup: an image fill on the layer named `Img`. */
  image?: string
  /** Adjustment filters on that image fill, so the export bakes the adjusted pixels. */
  filters?: ImageFilters
  embedFonts?: boolean
  /** Explicit font files (repo-relative path, or null for missing) passed to `renderPagesToPDFDetailed`. */
  explicitFonts?: Array<{ family: string; style: string; path: string | null; missing?: string }>
  /** Document font files loaded before measuring and exporting, on both the oracle and the replay. */
  documentFonts?: Array<{ family: string; style: string; path: string }>
  /** A graph edit after JSX render and before layout measurement. */
  after?: (graph: SceneGraphType) => void
}

const FIXTURES: Fixture[] = [
  {
    name: 'scale-shapes',
    mode: 'single',
    jsx: box(`
      <Frame x={20} y={20} w={120} h={80} bg="#3b82f6" />
      <Frame x={160} y={20} w={120} h={80} bg="#ef4444" rounded={16} />
      <Ellipse x={20} y={130} w={120} h={80} bg="#0ea5e9" />
      <Rectangle x={180} y={140} w={100.5} h={60.25} bg="#8b5cf6" />
      <Rectangle x={310} y={140} w={110} h={70} bg="#ffffff" stroke="#111827" strokeWidth={1} />`)
  },
  {
    name: 'portrait-page',
    mode: 'single',
    jsx: box(
      `
      <Frame x={20} y={20} w={260} h={560} bg="#0ea5e9" rounded={24} />
      <Ellipse x={60} y={80} w={180} h={180} bg="#f43f5e" />`,
      300,
      600
    )
  },
  {
    name: 'square-page',
    mode: 'single',
    jsx: box(`<Ellipse x={40} y={40} w={320} h={320} bg="#22c55e" />`, 400, 400)
  },
  {
    name: 'wide-page',
    mode: 'single',
    jsx: box(
      `
      <Frame x={20} y={20} w={860} h={160} bg="#111827" />
      <Star x={40} y={50} w={100} h={100} points={5} bg="#f59e0b" />`,
      900,
      200
    )
  },
  {
    name: 'gradients',
    mode: 'single',
    jsx: box(`
      <Frame x={20} y={20} w={200} h={120} fills={[linearGradient([['#3b82f6', 0], ['#8b5cf6', 1]])]} />
      <Frame x={240} y={20} w={200} h={120} fills={[radialGradient([['#f43f5e', 0], ['#fde68a', 1]])]} />
      <Frame x={20} y={170} w={200} h={120} fills={[angularGradient([['#22c55e', 0], ['#0ea5e9', 0.5], ['#22c55e', 1]])]} />
      <Frame x={240} y={170} w={200} h={120} fills={[diamondGradient([['#111827', 0], ['#e5e7eb', 1]])]} />`)
  },
  {
    name: 'effects',
    mode: 'single',
    jsx: box(`
      <Frame x={30} y={30} w={140} h={90} bg="#ffffff" shadow="0 4 8 #0002, inset 0 1 0 #ffffff" />
      <Frame x={200} y={30} w={140} h={90} bg="#fde68a" blur={6} />
      <Frame x={370} y={30} w={80} h={80} bg="#3b82f6" opacity={0.5} />
      <Rectangle x={30} y={160} w={140} h={90} bg="#ffffff" shadow="0 8 16 #00000033" />`)
  },
  {
    name: 'images',
    mode: 'single',
    image: 'tests/fixtures/pen-oracles/apjeC.png',
    jsx: box(`
      <Frame name="Img" x={20} y={20} w={200} h={150} />
      <Frame x={240} y={20} w={200} h={150} bg="#f3f4f6" />`)
  },
  {
    name: 'adjusted-images',
    mode: 'single',
    image: 'tests/fixtures/pen-oracles/apjeC.png',
    filters: {
      exposure: 0.5,
      contrast: 0.4,
      saturation: -0.5,
      temperature: 0.3,
      tint: 0.2,
      highlights: -0.3,
      shadows: 0.4
    },
    jsx: box(`
      <Frame name="Img" x={20} y={20} w={200} h={150} />
      <Frame x={240} y={20} w={200} h={150} bg="#f3f4f6" />`)
  },
  {
    name: 'frames-mixed',
    mode: 'frames',
    jsx: `
      <Frame name="Wide" x={20} y={20} w={220} h={100} bg="#3b82f6" />
      <Frame name="Tall" x={20} y={140} w={90} h={160} bg="#ef4444" />
      <Frame name="Hidden" x={520} y={20} w={80} h={80} bg="#111827" visible={false} />`
  },
  {
    name: 'titled',
    mode: 'single',
    title: 'Pairdraw PDF',
    jsx: box(`
      <Frame x={20} y={20} w={180} h={120} bg="#10b981" />
      <Ellipse x={220} y={20} w={120} h={120} bg="#6366f1" />`)
  },
  {
    name: 'node-scope',
    mode: 'single',
    jsx: box(`
      <Frame name="Pick" x={20} y={20} w={160} h={100} bg="#f59e0b" />
      <Frame name="Other" x={200} y={20} w={160} h={100} bg="#111827" />`),
    ids: (graph) => [nameId(graph, 'Pick')]
  },
  {
    name: 'strokes',
    mode: 'single',
    jsx: box(`
      <Rectangle x={16} y={16} w={88} h={56} bg="#e0f2fe" stroke="#1d4ed8" strokeWidth={8} strokeAlign="inside" />
      <Rectangle x={120} y={16} w={88} h={56} bg="#e0f2fe" stroke="#1d4ed8" strokeWidth={8} strokeAlign="center" rounded={14} />
      <Ellipse x={220} y={14} w={64} h={60} bg="#fef3c7" stroke="#b45309" strokeWidth={8} strokeAlign="outside" />
      <Vector x={20} y={110} w={74} h={74} bg="#fce7f3" stroke="#be185d" strokeWidth={6} strokeAlign="inside" d="M8 8 L66 8 L66 66 L8 66 Z" />`)
  },
  {
    name: 'text-plain',
    mode: 'single',
    jsx: box(`
      <Text x={20} y={20} size={24} color="#111827">The quick brown fox jumps over the lazy dog</Text>
      <Text x={20} y={70} size={18} weight={600} color="#2563eb">Semibold 18 with 0123456789</Text>`)
  },
  {
    name: 'text-mixed',
    mode: 'single',
    jsx: box(`
      <Text x={20} y={20} size={20} color="#111827">Plain <Span fontWeight={700} fills={[{ type: 'SOLID', color: { r: 0.86, g: 0.15, b: 0.15, a: 1 }, opacity: 1, visible: true }]}>bold red</Span> and <Span italic>italic</Span> tail</Text>
      <Text x={20} y={70} size={16} color="#374151" letterSpacing={1} textDecoration="underline">Tracked and underlined</Text>`)
  },
  {
    name: 'text-wrapped',
    mode: 'single',
    jsx: box(`
      <Text x={20} y={20} w={440} size={14} lineHeight={22} color="#374151">Pairdraw lays text out with the same shaper on every platform. This paragraph wraps across several lines, mixes punctuation (commas, dashes — and quotes “like these”), and ends with numbers 1,234.56 to exercise kerning and line breaking.</Text>
      <Text x={20} y={150} w={440} size={14} textAlign="center" italic color="#4b5563">Centered italic text that also wraps onto a second line to check alignment.</Text>`)
  },
  {
    name: 'text-substituted',
    mode: 'single',
    jsx: box(`
      <Text x={20} y={20} size={22} color="#111827">Inter then Arabic: مرحبا بالعالم</Text>
      <Text x={20} y={70} size={18} color="#1d4ed8">More: العربية ١٢٣</Text>`)
  },
  {
    name: 'text-emoji',
    mode: 'single',
    jsx: box(`
      <Text x={20} y={20} size={28} color="#0f172a">Hello 🎨 🚀 ✨</Text>
      <Text x={20} y={70} size={22} color="#1d4ed8">Keycap 1\uFE0F\u20E3 2\uFE0F\u20E3</Text>`)
  },
  {
    name: 'text-font-order',
    mode: 'single',
    embedFonts: true,
    // Both faces are static, so `localeCompare` order (arial before Inter) allocates the
    // EmbeddedFont aliases and writes the report in a different order than code-point order.
    documentFonts: [
      { family: 'arial', style: 'Regular', path: 'packages/core/assets/Inter-SemiBold.ttf' },
      { family: 'Inter', style: 'Regular', path: 'packages/core/assets/Inter-SemiBold.ttf' }
    ],
    jsx: box(`
      <Text x={20} y={20} size={22} fontFamily="arial" color="#111827">Lowercase family arial</Text>
      <Text x={20} y={70} size={22} fontFamily="Inter" color="#1d4ed8">Uppercase family Inter</Text>`)
  },
  {
    name: 'text-font-style-keys',
    mode: 'single',
    embedFonts: true,
    // One missing face used with two style names ("Regular" and "regular" load as `Regular`
    // but keep their own names): two `(family, style, name)` faces, so two fallback entries.
    jsx: box(`
      <Text name="StyleA" x={20} y={20} size={22} fontFamily="MissingFont" color="#111827">Style Regular</Text>
      <Text name="StyleB" x={20} y={70} size={22} fontFamily="MissingFont" color="#1d4ed8">Style regular</Text>`),
    after: (graph) => {
      graph.updateNode(nameId(graph, 'StyleA'), { fontStyle: 'Regular' })
      graph.updateNode(nameId(graph, 'StyleB'), { fontStyle: 'regular' })
    }
  },
  {
    name: 'text-arabic',
    mode: 'single',
    embedFonts: true,
    jsx: box(`
      <Text x={20} y={20} size={24} fontFamily="Noto Naskh Arabic" color="#111827">Noto Arabic: مرحبا بالعالم ١٢٣</Text>`)
  },
  {
    name: 'vector-mask',
    mode: 'single',
    jsx: box(`
      <Frame x={20} y={20} w={200} h={120} bg="#3b82f6" />
      <Vector x={20} y={170} w={200} h={120} bg="#ef4444" stroke="#111827" strokeWidth={4} d="M0 60 L200 0 L200 120 L0 120 Z" />`)
  },
  {
    name: 'font-static',
    mode: 'single',
    embedFonts: true,
    explicitFonts: [
      { family: 'Inter', style: 'SemiBold', path: 'packages/core/assets/Inter-SemiBold.ttf' }
    ],
    jsx: box(`
      <Text x={20} y={20} size={22} weight={600} color="#111827">Static embedded font 0123456789</Text>`)
  },
  {
    name: 'font-variable',
    mode: 'single',
    embedFonts: true,
    jsx: box(`
      <Text x={20} y={20} size={24} weight={600} color="#111827">Inter Semibold 600 embedded</Text>
      <Text x={20} y={70} size={18} weight={700} color="#2563eb">Inter Bold 700 instance</Text>`)
  },
  {
    name: 'font-refused',
    mode: 'single',
    embedFonts: true,
    explicitFonts: [
      { family: 'Inter', style: 'Regular', path: 'tests/fixtures/fonts/NotoSansCJK-Test.otf' }
    ],
    jsx: box(`
      <Text x={20} y={20} size={22} color="#111827">Fallback after refused CFF font</Text>`)
  }
]

function nameId(graph: SceneGraphType, name: string): string {
  const found = [...graph.nodes.values()].find((node) => node.name === name)
  if (!found) throw new Error(`fixture node not found: ${name}`)
  return found.id
}

/** Builds the graph: the JSX scene into the first page, then the fixture's image fill. */
async function buildGraph(fixture: Fixture): Promise<SceneGraphType> {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  if (!page) throw new Error('no page')
  for (const face of fixture.documentFonts ?? []) {
    const raw = await readFile(join(REPO, face.path))
    const data = raw.buffer.slice(raw.byteOffset, raw.byteOffset + raw.byteLength)
    await fontManager.markLoaded(face.family, face.style, data)
  }
  // The product path has CanvasKit's measurer loaded before its JSX render lays text out.
  await measureTextHeadlessly()
  await renderJSX(graph, fixture.jsx, { parentId: page.id, x: 0, y: 0 })
  fixture.after?.(graph)
  if (fixture.image) {
    const bytes = new Uint8Array(await readFile(join(REPO, fixture.image)))
    const hash = createHash('sha1').update(bytes).digest('hex')
    graph.images.set(hash, bytes)
    graph.updateNode(nameId(graph, 'Img'), {
      fills: [
        {
          type: 'IMAGE',
          color: { r: 0, g: 0, b: 0, a: 1 },
          opacity: 1,
          visible: true,
          imageHash: hash,
          imageScaleMode: 'FILL',
          ...(fixture.filters ? { filters: fixture.filters } : {})
        }
      ]
    })
  }
  await measureDocumentText(graph)
  return graph
}

// --- Recording ----------------------------------------------------------------------------------

const OUT = resolve(process.argv[2] ?? join(REPO, 'rust/target/pdf-parity/capture'))
const ONLY = process.argv.slice(3)

/** The page SVG `prepare.ts` builds for these fixtures (no text layout, no stroke outlines). */
function pageSVG(graph: SceneGraphType, spec: PDFPageSpec): string | null {
  const options = { xmlDeclaration: false, documentColorSpace: graph.documentColorSpace }
  return spec.clip !== undefined
    ? renderRegionSVG(graph, spec.pageId, spec.clip, options)
    : renderNodesToSVG(graph, spec.pageId, spec.nodeIds, options)
}

function sceneJSON(graph: SceneGraphType): string {
  const nodes = [...graph.nodes.values()].map((node) => encodeNode(node))
  return `[{"op":"loadSnapshot","rootId":${JSON.stringify(graph.rootId)},"nodes":[${nodes.join(',')}]}]`
}

function imageJSON(graph: SceneGraphType): Record<string, string> {
  const images: Record<string, string> = {}
  for (const [hash, bytes] of graph.images) images[hash] = fromUint8Array(bytes)
  return images
}

interface PDFFontFaceJSON {
  family: string
  style: string
  file?: number
  missing?: string
  data?: string
}

export async function recordFixture(fixture: Fixture): Promise<{ name: string; bytes: number }> {
  const graph = await buildGraph(fixture)
  const pageId = graph.getPages()[0]?.id ?? graph.rootId
  const ids = fixture.ids?.(graph)
  const specs: PDFPageSpec[] = planPDFPages(graph, {
    mode: fixture.mode,
    ids,
    currentPageId: pageId
  })
  // The resolved options, as `exportPDFDocument` would build them from the font readiness: the
  // recorder keeps the font files and per-node line breaks so the Rust replay gets the same input
  // the TS exporter got, the way the TS exporter's own caller builds it.
  const embedFonts = fixture.embedFonts ?? false
  const resolvedExplicitFonts: PDFFontFace[] | undefined = fixture.explicitFonts
    ? await Promise.all(
        fixture.explicitFonts.map(async (face) => {
          if (!face.path) {
            return { family: face.family, style: face.style, data: null, missing: face.missing }
          }
          const raw = await readFile(join(REPO, face.path))
          const data = raw.buffer.slice(raw.byteOffset, raw.byteOffset + raw.byteLength)
          return { family: face.family, style: face.style, data }
        })
      )
    : undefined
  seedPinnedRandom()
  const result = resolvedExplicitFonts
    ? (await preparePDFFonts(graph, specs),
      await withPDFTextLayout((textLayout) =>
        renderPagesToPDFDetailed(graph, specs, {
          fonts: resolvedExplicitFonts,
          textLayout,
          title: fixture.title
        })
      ))
    : await exportPDFDocument(graph, specs, {
        embedFonts,
        title: fixture.title
      })
  if (!result) throw new Error(`${fixture.name}: the export returned null`)
  const explicitFontsJSON: PDFFontFaceJSON[] | undefined = resolvedExplicitFonts?.map((face) => ({
    family: face.family,
    style: face.style,
    ...(face.file ? { file: face.file } : {}),
    ...(face.missing ? { missing: face.missing } : {}),
    ...(face.data ? { data: fromUint8Array(new Uint8Array(face.data)) } : {})
  }))
  const documentFontsJSON = fixture.documentFonts
    ? await Promise.all(
        fixture.documentFonts.map(async (face) => {
          const raw = await readFile(join(REPO, face.path))
          const data = raw.buffer.slice(raw.byteOffset, raw.byteOffset + raw.byteLength)
          return { family: face.family, style: face.style, data: fromUint8Array(new Uint8Array(data)) }
        })
      )
    : undefined
  const payload = {
    name: fixture.name,
    request: {
      mode: fixture.mode,
      ids: ids ?? null,
      title: fixture.title ?? null,
      embedFonts
    },
    ...(explicitFontsJSON ? { explicitFonts: explicitFontsJSON } : {}),
    ...(documentFontsJSON ? { documentFonts: documentFontsJSON } : {}),
    scene: sceneJSON(graph),
    pageId,
    images: imageJSON(graph),
    documentColorSpace: null,
    specs,
    svgs: specs.map((spec) => pageSVG(graph, spec)),
    pages: result.pages,
    fonts: (result.fonts as never) ?? null
  }
  await mkdir(OUT, { recursive: true })
  await writeFile(join(OUT, `${fixture.name}.json`), `${JSON.stringify(payload, null, 1)}\n`)
  await writeFile(join(OUT, `${fixture.name}.pdf`), result.data)
  return { name: fixture.name, bytes: result.data.length }
}

/**
 * Every fixture stands for one PDF export in a fresh TS process: the CLI and MCP product paths
 * run one document per process, and the headless measurer (`measureTextHeadlessly`) loads the
 * fonts each process starts with. Running each fixture in its own Bun process gives the oracle
 * that product state instead of resetting one process's font manager mid-flight (which left the
 * module-level text measurer resolved over a wiped manager and corrupted its text sizes).
 */
async function main(): Promise<void> {
  if (process.env.PAIRDRAW_PDF_CAPTURE_SINGLE !== '1') {
    if (ONLY.length === 0) await rm(OUT, { recursive: true, force: true })
    await mkdir(OUT, { recursive: true })
    const script = fileURLToPath(import.meta.url)
    const preload = fileURLToPath(new URL('../fonts-hermetic.ts', import.meta.url))
    for (const fixture of FIXTURES) {
      if (ONLY.length > 0 && !ONLY.some((prefix) => fixture.name.startsWith(prefix))) continue
      const child = spawnSync(process.execPath, ['--preload', preload, script, OUT, fixture.name], {
        stdio: 'inherit',
        env: { ...process.env, PAIRDRAW_PDF_CAPTURE_SINGLE: '1' }
      })
      if (child.error) throw child.error
      if (child.status !== 0) process.exit(child.status ?? 1)
    }
    return
  }
  await mkdir(OUT, { recursive: true })
  const only = ONLY[0]
  for (const fixture of FIXTURES) {
    if (fixture.name !== only) continue
    const recorded = await recordFixture(fixture)
    console.log(`recorded ${recorded.name}: ${recorded.bytes} bytes`)
  }
}

await main()

export type { PDFFontFaceJSON }
