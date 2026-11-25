import {
  CodeTooLargeError,
  MAX_CODE_ELEMENTS,
  createHeadlessCSSRuntime,
  jsxSourceToTree,
  tailwindCandidates,
  tailwindHTMLToSceneGraph,
  tailwindJSXToSceneGraph,
  tailwindUtilities,
  type CodeReport,
  type CSSRuntime
} from '@pairdraw/dom-css'
import type { SceneGraph } from '@pairdraw/scene-graph'

import { htmlClassNames, htmlElementCount } from '#core/io/formats/html/layers'

import { CODE_TOO_LARGE, MAX_CODE_LENGTH, detectCode, type PasteCodeKind } from './detect'
import { codeStylesheet } from './stylesheet'

/** What a paste could not keep, counted for the toast, plus what only the paste knows. */
export interface ReadCodeReport extends CodeReport {
  /** Top-level layers the paste drew. */
  layers: number
  /** Variant-prefixed utilities left out, such as `md:flex-row`'s `md:`. */
  variantsStripped: number
  /** Colour and number properties bound to the target document's variables. */
  tokensBound: number
  /** Values two variables share, which a paste binds nothing to. */
  tokensAmbiguous: number
}

export interface ReadCodeOptions {
  /** The paste's own CSS: a `globals.css` or a `<style>` block it came with. */
  css?: string
  /** The target document's tokens as a stylesheet, so `bg-primary` resolves before binding. */
  tokensCSS?: string
  /** The CSS runtime a host supplies; the headless one by default. */
  runtime?: CSSRuntime
  pageName?: string
  /** The language the caller names, instead of what detection reads. */
  kind?: PasteCodeKind
  /** Whether Tailwind utilities compile; false reads only inline styles and the paste's CSS. */
  tailwind?: boolean
}

export interface ReadCodeResult {
  graph: SceneGraph
  report: ReadCodeReport
  kind: PasteCodeKind
}

/**
 * The layers a pasted JSX, TSX, or HTML source draws, styled as a browser would style it with its
 * own CSS and the Tailwind classes it names. Nothing in the source runs. Token binding needs the
 * target document and happens in `bindCodeTokens`. Source past the size a paste reads is refused
 * before it is parsed.
 */
export async function readCodeDocument(
  code: string,
  options: ReadCodeOptions = {}
): Promise<ReadCodeResult> {
  const detection = detectCode(code)
  if (detection === CODE_TOO_LARGE) {
    throw new CodeTooLargeError(
      `The paste is longer than ${MAX_CODE_LENGTH} characters; paste a smaller part of it.`
    )
  }
  const kind = options.kind ?? detection
  if (!kind) throw new Error('This text does not draw a layout: paste JSX, TSX, or HTML markup.')
  if (kind === 'html' && htmlElementCount(code) > MAX_CODE_ELEMENTS) {
    throw new CodeTooLargeError(
      `The paste draws more than ${MAX_CODE_ELEMENTS} layers; paste a smaller part of it.`
    )
  }
  const stylesheet = codeStylesheet([options.tokensCSS, options.css])
  const runtime = options.runtime ?? createHeadlessCSSRuntime()
  const build = kind === 'jsx' ? jsxLayers : htmlLayers
  const { graph, report } = await build(code, {
    ...options,
    runtime,
    css: stylesheet.css,
    tailwind: options.tailwind !== false
  })
  report.layers = codeLayerCount(graph)
  report.approximations += stylesheet.importsDropped
  return { graph, report, kind }
}

interface StyleSource {
  runtime: CSSRuntime
  css: string
  pageName?: string
  tailwind: boolean
}

async function jsxLayers(
  code: string,
  source: StyleSource
): Promise<{ graph: SceneGraph; report: ReadCodeReport }> {
  const { children, report } = jsxSourceToTree(code)
  const { candidates, variantsStripped } = source.tailwind
    ? tailwindCandidates(children)
    : { candidates: [], variantsStripped: 0 }
  const graph = await tailwindJSXToSceneGraph(children, candidates, {
    runtime: source.runtime,
    css: source.css,
    pageName: source.pageName
  })
  return { graph, report: withCounts(report, variantsStripped) }
}

async function htmlLayers(
  code: string,
  source: StyleSource
): Promise<{ graph: SceneGraph; report: ReadCodeReport }> {
  const { candidates, variantsStripped } = source.tailwind
    ? tailwindUtilities(htmlClassNames(code))
    : { candidates: [], variantsStripped: 0 }
  const graph = await tailwindHTMLToSceneGraph(code, candidates, {
    runtime: source.runtime,
    css: source.css,
    pageName: source.pageName
  })
  const report: CodeReport = {
    placeholders: 0,
    componentsAsFrames: 0,
    droppedProps: 0,
    approximations: 0,
    imagesAsPlaceholders: 0
  }
  return { graph, report: withCounts(report, variantsStripped) }
}

/** Every layer the paste drew, without the document node or its pages. */
export function codeLayerCount(graph: SceneGraph): number {
  const pages = new Set(graph.getPages().map((page) => page.id))
  return [...graph.getAllNodes()].filter((node) => node.id !== graph.rootId && !pages.has(node.id))
    .length
}

function withCounts(report: CodeReport, variantsStripped: number): ReadCodeReport {
  return { ...report, layers: 0, variantsStripped, tokensBound: 0, tokensAmbiguous: 0 }
}
