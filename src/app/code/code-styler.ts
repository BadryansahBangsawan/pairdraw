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
import { encode } from 'js-base64'

/** Attributes that make the styling document load a picture; the address is kept out of band. */
const IMAGE_SOURCE_ATTRIBUTES = ['src', 'poster', 'background'] as const

/** A `url(` anywhere in a declaration, including inside a quoted address with parentheses. */
const CSS_URL = /url\s*\(/i

/**
 * The markup with every picture address taken out, so the styling iframe never fetches one: an
 * `<img>`'s address moves to `data-image-source-b64` (the importer still writes it as the node's
 * `image-source-url`), and a CSS `url()` becomes `none`. Data URLs stay, since they load nothing.
 */
function withoutImageSources(html: string): string {
  const parser = typeof DOMParser === 'undefined' ? undefined : new DOMParser()
  if (!parser) return html
  const document = parser.parseFromString(html, 'text/html')
  for (const element of document.querySelectorAll('*')) {
    for (const name of IMAGE_SOURCE_ATTRIBUTES) {
      const value = element.getAttribute(name)
      if (!value || value.startsWith('data:')) continue
      if (element.tagName === 'IMG') element.setAttribute('data-image-source-b64', encode(value))
      element.removeAttribute(name)
    }
    // The declaration is the authority, not a regex: a quoted address may hold parentheses.
    // A style attribute that mentions url() is dropped whole: a rewriting regex cannot tell a
    // parenthesised address from the function's closing parenthesis, and the CSSOM may refuse to
    // split it. Failing closed keeps the styling iframe from loading anything.
    const rawStyle = element.getAttribute('style')
    if (rawStyle && CSS_URL.test(rawStyle)) element.removeAttribute('style')
  }
  // A stylesheet that still mentions a url() after the browser parsed it is dropped whole: a
  // rewriting regex cannot tell a parenthesised address from the function's closing parenthesis.
  for (const style of document.querySelectorAll('style')) {
    if (CSS_URL.test(style.textContent ?? '')) style.remove()
  }
  // `<style>` lands in `<head>` after parsing; both halves are the pasted markup.
  return document.head.innerHTML + document.body.innerHTML
}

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
  return withoutImageSources(sanitized)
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
