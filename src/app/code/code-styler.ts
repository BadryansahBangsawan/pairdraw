import {
  codeLayerCount,
  codeStylesheet,
  detectCodeText,
  type PasteCodeKind,
  type ReadCodeReport
} from '@pairdraw/core/io/formats/code'
import { htmlClassNames } from '@pairdraw/core/io/formats/html/layers'
import { jsxSourceToTree, tailwindCandidates, tailwindUtilities } from '@pairdraw/dom-css'
import {
  browserTailwindHTMLToSceneGraph,
  browserTailwindJSXToSceneGraph,
  type BrowserTailwindToSceneGraphOptions
} from '@pairdraw/dom-css/browser'
import { tokenStylesheet } from '@pairdraw/dom-css/export'
import type { SceneGraph } from '@pairdraw/scene-graph'

/** Tailwind's own stylesheet, loaded with the first Tailwind styling rather than with the app. */
async function loadTailwindStylesheet(): Promise<string> {
  const { default: css } = await import('tailwindcss/index.css?raw')
  return css
}

export interface CodeLayers {
  graph: SceneGraph
  report: ReadCodeReport
  kind: PasteCodeKind
}

/**
 * The layers a pasted JSX or HTML source draws, styled by the browser and Tailwind, with the
 * document's tokens as the theme so `bg-primary` resolves to the document's own colour.
 */
export async function buildCodeLayers(code: string, tokensSource: SceneGraph): Promise<CodeLayers> {
  const kind = detectCodeText(code)
  if (!kind) throw new Error('Not code')
  const tokens = await tokenStylesheet(tokensSource, { format: 'tailwind' })
  const stylesheet = codeStylesheet([tokens.css])
  const options: BrowserTailwindToSceneGraphOptions = {
    css: stylesheet.css,
    loadStylesheet: loadTailwindStylesheet
  }
  const { graph, report } =
    kind === 'jsx' ? await jsxLayers(code, options) : await htmlLayers(code, options)
  report.layers = codeLayerCount(graph)
  report.approximations += stylesheet.importsDropped
  return { graph, report, kind }
}

async function jsxLayers(
  code: string,
  options: BrowserTailwindToSceneGraphOptions
): Promise<{ graph: SceneGraph; report: ReadCodeReport }> {
  const { children, report } = jsxSourceToTree(code)
  const { candidates, variantsStripped } = tailwindCandidates(children)
  const graph = await browserTailwindJSXToSceneGraph(children, candidates, options)
  return { graph, report: withCounts(report, variantsStripped) }
}

async function htmlLayers(
  code: string,
  options: BrowserTailwindToSceneGraphOptions
): Promise<{ graph: SceneGraph; report: ReadCodeReport }> {
  const { candidates, variantsStripped } = tailwindUtilities(htmlClassNames(code))
  const graph = await browserTailwindHTMLToSceneGraph(code, candidates, options)
  return {
    graph,
    report: withCounts(
      {
        placeholders: 0,
        componentsAsFrames: 0,
        droppedProps: 0,
        approximations: 0,
        imagesAsPlaceholders: 0
      },
      variantsStripped
    )
  }
}

function withCounts(
  report: Omit<ReadCodeReport, 'layers' | 'variantsStripped' | 'tokensBound' | 'tokensAmbiguous'>,
  variantsStripped: number
): ReadCodeReport {
  return { ...report, layers: 0, variantsStripped, tokensBound: 0, tokensAmbiguous: 0 }
}
