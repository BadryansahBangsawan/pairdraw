import {
  codeLayerCount,
  codeStylesheet,
  type PasteCodeKind,
  type ReadCodeReport
} from '@pairdraw/core/io/formats/code'
import {
  htmlClassNames,
  htmlElementCount,
  sceneGraphFromStyledHTML
} from '@pairdraw/core/io/formats/html/layers'
import {
  CodeTooLargeError,
  MAX_CODE_ELEMENTS,
  jsxSourceToTree,
  tailwindCandidates,
  tailwindUtilities
} from '@pairdraw/dom-css'
import type { DesignDocument } from '@pairdraw/dom-css'
import {
  browserTailwindHTMLToDesignDocument,
  browserTailwindJSXToDesignDocument,
  type BrowserTailwindToDesignDocumentOptions
} from '@pairdraw/dom-css/browser'
import { tokenStylesheet } from '@pairdraw/dom-css/export'
import type { SceneGraph } from '@pairdraw/scene-graph'
import { sanitizeWebHTML } from '@pairdraw/web-capture'

/**
 * Pasted markup as the browser styling runtime may see it: the sanitizer web paste uses, so no
 * scripts, event handlers, frames, script URLs, or stylesheets loaded from elsewhere reach the
 * styling document, and a paste past the element ceiling refused before Tailwind or the browser
 * reads it.
 */
export function safeMarkupForStyling(html: string): string {
  const sanitized = sanitizeWebHTML(html)
  if (htmlElementCount(sanitized) > MAX_CODE_ELEMENTS) {
    throw new CodeTooLargeError(
      `The paste draws more than ${MAX_CODE_ELEMENTS} layers; paste a smaller part of it.`
    )
  }
  return sanitized
}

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
 * document's tokens as the theme so `bg-primary` resolves to the document's own colour. Pasted
 * markup is sanitized before the browser styles it.
 */
export async function buildCodeLayers(
  code: string,
  tokensSource: SceneGraph,
  kind: PasteCodeKind
): Promise<CodeLayers> {
  const tokens = await tokenStylesheet(tokensSource, { format: 'tailwind' })
  const stylesheet = codeStylesheet([tokens.css])
  const options: BrowserTailwindToDesignDocumentOptions = {
    css: stylesheet.css,
    loadStylesheet: loadTailwindStylesheet
  }
  const styled =
    kind === 'jsx' ? await jsxDocument(code, options) : await htmlDocument(code, options)
  const graph = sceneGraphFromStyledHTML(styled.document)
  const { report } = styled
  report.layers = codeLayerCount(graph)
  report.approximations += stylesheet.importsDropped
  return { graph, report, kind }
}

interface StyledCode {
  document: DesignDocument
  report: ReadCodeReport
}

async function jsxDocument(
  code: string,
  options: BrowserTailwindToDesignDocumentOptions
): Promise<StyledCode> {
  const { children, report } = jsxSourceToTree(code)
  const { candidates, variantsStripped } = tailwindCandidates(children)
  const document = await browserTailwindJSXToDesignDocument(children, candidates, options)
  return { document, report: withCounts(report, variantsStripped) }
}

async function htmlDocument(
  code: string,
  options: BrowserTailwindToDesignDocumentOptions
): Promise<StyledCode> {
  const html = safeMarkupForStyling(code)
  const { candidates, variantsStripped } = tailwindUtilities(htmlClassNames(html))
  const document = await browserTailwindHTMLToDesignDocument(html, candidates, options)
  return {
    document,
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
