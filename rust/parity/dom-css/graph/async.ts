/**
 * Parity driver for the async DOM→SceneGraph exports: `designDocumentToSceneGraph`,
 * `htmlToSceneGraph` and `tailwindHTMLToSceneGraph`. A fresh graph is built per script; the
 * process-wide id minter is pinned to session 2 and reset, so the node dump's ids are stable.
 */
import { registerHooks } from 'node:module'

registerHooks({
  load(url, context, nextLoad) {
    const result = nextLoad(url, context)
    if (!url.endsWith('/packages/scene-graph/src/ids.ts')) return result
    if (result.source === null || result.source === undefined) return result
    const source =
      typeof result.source === 'string' ? result.source : new TextDecoder().decode(result.source)
    return {
      ...result,
      source:
        source +
        '\n;globalThis[Symbol.for(\'pairdraw.ids.reset\')] = (session) => {' +
        ' idSession = session; nextLocalID = 1 };\n'
    }
  }
})

const { designDocumentToSceneGraph } = await import(
  '../../../../packages/dom-css/src/import/scene-graph.ts'
)
const { htmlToSceneGraph, tailwindHTMLToSceneGraph } = await import(
  '../../../../packages/dom-css/src/import/html.ts'
)
const { encodeNode } = await import('../../scene-graph/core.ts')

function reset(): void {
  const restart: unknown = Reflect.get(globalThis, Symbol.for('pairdraw.ids.reset'))
  if (typeof restart === 'function') restart(2)
}

/** A DesignDocument node is text with a string, or an element with attrs and children. */
function validDocumentNode(value: unknown): boolean {
  if (!value || typeof value !== 'object') return false
  const record = value as Record<string, unknown>
  if (record.type === 'text') return typeof record.text === 'string'
  if (record.type !== 'element') return false
  if (typeof record.tagName !== 'string') return false
  if (!record.attrs || typeof record.attrs !== 'object' || Array.isArray(record.attrs)) return false
  if (!Object.values(record.attrs as Record<string, unknown>).every((value) => typeof value === 'string'))
    return false
  if (!Array.isArray(record.children)) return false
  for (const style of [record.inlineStyle, record.computedStyle]) {
    if (style === undefined) continue
    if (!style || typeof style !== 'object' || Array.isArray(style)) return false
    if (!Object.values(style as Record<string, unknown>).every((value) => typeof value === 'string'))
      return false
  }
  return record.children.every(validDocumentNode)
}

function validDocument(value: unknown): boolean {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false
  const record = value as Record<string, unknown>
  return Array.isArray(record.children) && record.children.every(validDocumentNode)
}

/** A declaration without `:` is not CSS; Tailwind would throw an engine error we cannot compare. */
function validCSS(css: string): boolean {
  const withoutComments = css.replace(/\/\*[\s\S]*?\*\//g, '')
  for (const line of withoutComments.split('\n')) {
    let text = line.trim()
    if (!text || text.startsWith('@')) continue
    const open = text.indexOf('{')
    const close = text.lastIndexOf('}')
    if (open !== -1) text = text.slice(open + 1, close === -1 ? text.length : close)
    for (const declaration of text.split(';')) {
      const part = declaration.trim()
      if (!part || part.startsWith('@')) continue
      if (!part.includes(':') && /\s/.test(part)) return false
    }
  }
  return true
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

/** Runs one import op on a fresh graph and returns its node dump. */
export async function runDomCssGraphAsyncScript(script: string): Promise<string> {
  let parsed: Record<string, unknown>
  try {
    parsed = JSON.parse(script) as Record<string, unknown>
  } catch {
    return JSON.stringify({ error: 'invalid script' })
  }
  reset()
  try {
    const options = (parsed.options ?? {}) as Record<string, unknown>
    const op = parsed.op
    let graph
    if (op === 'designDocument') {
      if (!validDocument(parsed.document)) return JSON.stringify({ error: 'invalid script' })
      graph = designDocumentToSceneGraph(parsed.document as never, options as never)
    } else if (op === 'html') {
      if (typeof parsed.html !== 'string') return JSON.stringify({ error: 'invalid script' })
      graph = await htmlToSceneGraph(parsed.html, {
        cssText: typeof parsed.css === 'string' ? parsed.css : undefined,
        ...options
      } as never)
    } else if (op === 'tailwind') {
      if (typeof parsed.html !== 'string') return JSON.stringify({ error: 'invalid script' })
      if (typeof parsed.candidates !== 'string' && !Array.isArray(parsed.candidates))
        return JSON.stringify({ error: 'invalid script' })
      if (typeof parsed.css === 'string' && !validCSS(parsed.css))
        return JSON.stringify({ error: 'invalid script' })
      if (
        Array.isArray(parsed.candidates) &&
        parsed.candidates.some((candidate) => typeof candidate !== 'string')
      )
        return JSON.stringify({ error: 'invalid script' })
      graph = await tailwindHTMLToSceneGraph(
        parsed.html,
        parsed.candidates as never,
        { css: typeof parsed.css === 'string' ? parsed.css : undefined, ...options } as never
      )
    } else {
      return JSON.stringify({ error: 'invalid script' })
    }
    const nodes = [...graph.nodes.values()].map((node) => encodeNode(node))
    return JSON.stringify({ ok: { nodes } })
  } catch (error) {
    return JSON.stringify({ error: errorMessage(error) })
  }
}
