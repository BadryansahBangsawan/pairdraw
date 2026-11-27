import { encode } from 'js-base64'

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

/** Attributes that make the styling document load a picture; the address is kept out of band. */
const IMAGE_SOURCE_ATTRIBUTES = ['src', 'poster', 'background'] as const

/** CSS escapes (`\72` is `r`) and comments, which a text match would miss. */
const CSS_ESCAPE = /\\([0-9a-f]{1,6})\s?/gi
const CSS_COMMENT = /\/\*[\s\S]*?\*\//g

function decodedCSS(text: string): string {
  return text.replace(CSS_COMMENT, '').replace(CSS_ESCAPE, (_, hex: string) => {
    const code = Number.parseInt(hex, 16)
    return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : ''
  })
}

/** Whether a declaration or rule loads a picture, in any spelling CSS allows. */
function mentionsURL(text: string): boolean {
  return /url\s*\(/i.test(decodedCSS(text))
}

/** Drops every property of a declaration that mentions `url()`, keeping the others. */
function stripURLProperties(style: CSSStyleDeclaration): void {
  for (let i = style.length - 1; i >= 0; i--) {
    const property = style.item(i)
    if (mentionsURL(style.getPropertyValue(property))) style.removeProperty(property)
  }
}

/**
 * The same cleaning without a CSSOM, for a runtime that has none: declarations are split on `;` and
 * only the url()-bearing ones are dropped, so a rule keeps its typography. Nested at-rules are not
 * expected in a paste; a block that cannot be split is dropped whole.
 */
function cleanedStylesheetText(text: string): string {
  return text.replace(/([^{}]+)\{([^{}]*)\}/g, (_, selector: string, body: string) => {
    const kept = body
      .split(';')
      .map((part) => part.trim())
      .filter((part) => part && !mentionsURL(part))
    return kept.length > 0 ? `${selector.trim()} { ${kept.join('; ')} }` : ''
  })
}

/**
 * A stylesheet with its url()-bearing declarations removed through CSSOM, so an escaped or
 * commented spelling cannot slip past a text match; a rule the CSSOM cannot split is dropped whole.
 * Null when the runtime has no constructable stylesheet.
 */
function stripRuleURLProperties(rule: CSSRule): void {
  const style = (rule as Partial<CSSStyleRule>).style
  if (style) stripURLProperties(style)
  const children = (rule as Partial<CSSGroupingRule>).cssRules
  if (children) for (const child of Array.from(children)) stripRuleURLProperties(child)
}

function neutralizedStylesheet(text: string): string | null {
  if (typeof CSSStyleSheet === 'undefined') return null
  const sheet = new CSSStyleSheet()
  try {
    sheet.replaceSync(text)
  } catch {
    return null
  }
  for (const rule of sheet.cssRules) stripRuleURLProperties(rule)
  const kept: string[] = []
  for (const rule of sheet.cssRules) {
    const text = rule.cssText
    if (!mentionsURL(text)) {
      kept.push(text)
      continue
    }
    // A nested declaration survived serialization inside a group rule (@media/@supports/@layer):
    // fail closed on the wrapper rather than rewriting a rule list as declarations.
    if ('cssRules' in rule) continue
    // The CSSOM could not split the declaration (an escaped or commented url); drop only the
    // declarations that load a picture so the rule's typography and layout still reach the styling.
    const brace = text.indexOf('{')
    const end = text.lastIndexOf('}')
    if (brace === -1 || end <= brace) continue
    const declarations = text
      .slice(brace + 1, end)
      .split(';')
      .map((part) => part.trim())
      .filter((part) => part && !mentionsURL(part))
    if (declarations.length > 0)
      kept.push(`${text.slice(0, brace).trim()} { ${declarations.join('; ')} }`)
  }
  return kept.join('\n')
}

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
    // The declaration decides, not a regex: a quoted address may hold parentheses, and an escaped
    // `u\72l(` or a comment between the name and the parenthesis is still a url() to the parser. A
    // value the CSSOM cannot split drops the attribute; the rest of its styles are already gone,
    // so nothing loads.
    const style = (element as HTMLElement).style
    stripURLProperties(style)
    const rawStyle = element.getAttribute('style')
    if (rawStyle && mentionsURL(rawStyle)) {
      const kept = rawStyle
        .split(';')
        .map((part) => part.trim())
        .filter((part) => part && !mentionsURL(part))
      if (kept.length > 0) element.setAttribute('style', kept.join('; '))
      else element.removeAttribute('style')
    }
  }
  // A stylesheet that still mentions a url() after the browser parsed it is dropped whole: a
  // rewriting regex cannot tell a parenthesised address from the function's closing parenthesis.
  for (const style of document.querySelectorAll('style')) {
    const text = style.textContent
    if (!mentionsURL(text)) continue
    const next = neutralizedStylesheet(text) ?? cleanedStylesheetText(text)
    if (next.trim()) style.textContent = next
    else style.remove()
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
