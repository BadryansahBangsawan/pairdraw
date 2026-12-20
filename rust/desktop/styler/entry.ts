import tailwindCss from '../../../node_modules/tailwindcss/index.css' with { type: 'text' }
import {
  browserHTMLToDesignDocument,
  browserTailwindHTMLToDesignDocument,
  browserTailwindJSXToDesignDocument,
  type BrowserTailwindToDesignDocumentOptions
} from '../../../packages/dom-css/src/browser'
import {
  CodeTooLargeError,
  MAX_CODE_ELEMENTS,
  jsxSourceToTree,
  mentionsURL,
  tailwindCandidates,
  tailwindUtilities
} from '../../../packages/dom-css/src/index'
import { sanitizeWebHTML } from '../../../packages/web-capture/src/index'

const IMAGE_SOURCE_ATTRIBUTES = ['src', 'poster', 'background'] as const

function classNames(html: string): string[] {
  const parsed = new DOMParser().parseFromString(html, 'text/html')
  return [...parsed.querySelectorAll('[class]')].flatMap((element) => [...element.classList])
}

function elementCount(html: string): number {
  return new DOMParser().parseFromString(html, 'text/html').body.querySelectorAll('*').length
}

function stripURLProperties(style: CSSStyleDeclaration): void {
  for (let i = style.length - 1; i >= 0; i--) {
    const property = style.item(i)
    if (mentionsURL(style.getPropertyValue(property))) style.removeProperty(property)
  }
}

function withoutImageSources(html: string): string {
  const document = new DOMParser().parseFromString(html, 'text/html')
  for (const element of document.querySelectorAll('*')) {
    for (const name of IMAGE_SOURCE_ATTRIBUTES) {
      const value = element.getAttribute(name)
      if (!value || value.startsWith('data:')) continue
      if (element.tagName === 'IMG') {
        const bytes = new TextEncoder().encode(value)
        let binary = ''
        for (const byte of bytes) binary += String.fromCharCode(byte)
        element.setAttribute('data-image-source-b64', btoa(binary))
      }
      element.removeAttribute(name)
    }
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
  for (const style of document.querySelectorAll('style')) {
    const text = style.textContent ?? ''
    if (!mentionsURL(text)) continue
    const next = text.replace(/([^{}]+)\{([^{}]*)\}/g, (_, selector: string, body: string) => {
      const kept = body
        .split(';')
        .map((part) => part.trim())
        .filter((part) => part && !mentionsURL(part))
      return kept.length > 0 ? `${selector.trim()} { ${kept.join('; ')} }` : ''
    })
    if (next.trim()) style.textContent = next
    else style.remove()
  }
  return document.head.innerHTML + document.body.innerHTML
}

function codeStylesheet(parts: string[]): { css: string; importsDropped: number } {
  let importsDropped = 0
  const kept: string[] = []
  for (const raw of parts) {
    const trimmed = raw.trim()
    if (!trimmed) continue
    const cleaned = trimmed.replace(/@import\s+[^;]+;/g, () => {
      importsDropped += 1
      return ''
    })
    if (cleaned.trim()) kept.push(cleaned.trim())
  }
  return { css: kept.join('\n'), importsDropped }
}

function loadStylesheet(): Promise<string> {
  return Promise.resolve(tailwindCss)
}

interface StyleRequest {
  id: number
  mode: 'html' | 'jsx' | 'code-html'
  html?: string
  code?: string
  cssText?: string
  tokensCss?: string
  tailwind?: boolean
}

function post(payload: Record<string, unknown>): void {
  const ipc = (window as unknown as { ipc?: { postMessage: (msg: string) => void } }).ipc
  if (ipc && typeof ipc.postMessage === 'function') {
    ipc.postMessage(JSON.stringify(payload))
  }
}

async function runStyle(req: StyleRequest): Promise<void> {
  try {
    if (req.mode === 'html') {
      const html = req.html ?? ''
      const cssText = req.cssText ?? undefined
      const document = req.tailwind
        ? await browserTailwindHTMLToDesignDocument(html, classNames(html), {
            css: cssText,
            loadStylesheet
          })
        : await browserHTMLToDesignDocument(html, { cssText })
      post({ id: req.id, ok: true, document })
      return
    }

    const code = req.code ?? ''
    const stylesheet = codeStylesheet([req.tokensCss ?? '', req.cssText ?? ''])
    const options: BrowserTailwindToDesignDocumentOptions = {
      css: stylesheet.css || undefined,
      loadStylesheet
    }

    if (req.mode === 'jsx') {
      const { children, report } = jsxSourceToTree(code)
      const { candidates, variantsStripped } =
        req.tailwind === false ? { candidates: [], variantsStripped: 0 } : tailwindCandidates(children)
      const document = await browserTailwindJSXToDesignDocument(children, candidates, options)
      post({
        id: req.id,
        ok: true,
        document,
        report: {
          ...report,
          layers: 0,
          variantsStripped,
          tokensBound: 0,
          tokensAmbiguous: 0,
          approximations: report.approximations + stylesheet.importsDropped
        }
      })
      return
    }

    if (req.mode === 'code-html') {
      const sanitized = sanitizeWebHTML(code)
      if (elementCount(sanitized) > MAX_CODE_ELEMENTS) {
        throw new CodeTooLargeError(
          `The paste draws more than ${MAX_CODE_ELEMENTS} layers; paste a smaller part of it.`
        )
      }
      const html = withoutImageSources(sanitized)
      const { candidates, variantsStripped } =
        req.tailwind === false ? { candidates: [], variantsStripped: 0 } : tailwindUtilities(classNames(html))
      const document = await browserTailwindHTMLToDesignDocument(html, candidates, options)
      post({
        id: req.id,
        ok: true,
        document,
        report: {
          placeholders: 0,
          componentsAsFrames: 0,
          droppedProps: 0,
          approximations: stylesheet.importsDropped,
          imagesAsPlaceholders: 0,
          layers: 0,
          variantsStripped,
          tokensBound: 0,
          tokensAmbiguous: 0
        }
      })
      return
    }

    post({ id: req.id, ok: false, error: `Unknown styler mode: ${String(req.mode)}` })
  } catch (error) {
    const tooLarge = error instanceof CodeTooLargeError
    const message = error instanceof Error ? error.message : String(error)
    post({ id: req.id, ok: false, tooLarge, error: message })
  }
}

;(window as unknown as { __pairdrawStyler?: { run: (req: StyleRequest) => void } }).__pairdrawStyler = {
  run: (req: StyleRequest) => {
    void runStyle(req)
  }
}

post({ id: 0, ok: true, ready: true })
