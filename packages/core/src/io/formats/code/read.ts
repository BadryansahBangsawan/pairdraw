import {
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

import { htmlClassNames } from '#core/io/formats/html/layers'

import { detectCodeText, type PasteCodeKind } from './detect'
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
}

export interface ReadCodeResult {
  graph: SceneGraph
  report: ReadCodeReport
  kind: PasteCodeKind
}

/**
 * The layers a pasted JSX, TSX, or HTML source draws, styled as a browser would style it with its
 * own CSS and the Tailwind classes it names. Nothing in the source runs. Token binding needs the
 * target document and happens in `bindCodeTokens`.
 */
export async function readCodeDocument(
  code: string,
  options: ReadCodeOptions = {}
): Promise<ReadCodeResult> {
  const kind = detectCodeText(code)
  if (!kind) throw new Error('This text does not draw a layout: paste JSX, TSX, or HTML markup.')
  const stylesheet = codeStylesheet([options.tokensCSS, options.css])
  const runtime = options.runtime ?? createHeadlessCSSRuntime()
  const build = kind === 'jsx' ? jsxLayers : htmlLayers
  const { graph, report } = await build(code, { ...options, runtime, css: stylesheet.css })
  report.layers = codeLayerCount(graph)
  report.approximations += stylesheet.importsDropped
  return { graph, report, kind }
}

interface StyleSource {
  runtime: CSSRuntime
  css: string
  pageName?: string
}

async function jsxLayers(
  code: string,
  source: StyleSource
): Promise<{ graph: SceneGraph; report: ReadCodeReport }> {
  const { children, report } = jsxSourceToTree(code)
  const { candidates, variantsStripped } = tailwindCandidates(children)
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
  const { candidates, variantsStripped } = tailwindUtilities(htmlClassNames(code))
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
