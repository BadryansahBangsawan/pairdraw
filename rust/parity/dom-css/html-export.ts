/**
 * Parity driver for `serializeHTML` (`packages/dom-css/src/export/html.ts`), both CSS modes: the
 * fragment a `DesignDocument` writes with inline styles, or with Tailwind classes from
 * `twirlwind`. The Rust counterpart is `rust/dom-css-html-rs` on `rust/shared/dom-css-html`.
 *
 * One op per script: `{ document: DesignDocument, options?: { style?, themeVariables?, indent? } }`
 * → `serializeHTML(document, options)`. `document.tokens` is given as
 * `{ themeVariables: string[] }`, the list `themeVariables()` returns. A member of another type
 * fails the op with `InvalidOp`.
 */
import { serializeHTML, type SerializeHTMLOptions } from '../../../packages/dom-css/src/export/html.ts'
import type { DesignDocument } from '../../../packages/dom-css/src/types.ts'
import { encode, isRecord } from '../scene-graph/core/codec.ts'

function member(value: unknown, what: string): Record<string, unknown> {
  if (!isRecord(value)) throw new Error(`${what} must be an object`)
  return value
}


function stringsMember(value: Record<string, unknown>, key: string): string[] {
  const item = value[key]
  if (!Array.isArray(item) || item.some((entry) => typeof entry !== 'string'))
    throw new Error(`"${key}" must be a list of strings`)
  return item
}

function optionsOf(op: Record<string, unknown>): SerializeHTMLOptions {
  const raw = op.options
  if (raw === undefined) return {}
  const value = member(raw, '"options"')
  const options: SerializeHTMLOptions = {}
  if (value.style !== undefined) {
    if (value.style !== 'inline' && value.style !== 'tailwind')
      throw new Error('"style" must be inline or tailwind')
    options.style = value.style
  }
  if (value.themeVariables !== undefined)
    options.themeVariables = stringsMember(value, 'themeVariables')
  if (value.indent !== undefined) {
    if (typeof value.indent !== 'boolean') throw new Error('"indent" must be a boolean')
    options.indent = value.indent
  }
  return options
}

function styleOf(value: unknown, what: string): Record<string, string> | undefined {
  if (value === undefined || value === null) return undefined
  const map = member(value, what)
  const style: Record<string, string> = {}
  for (const [key, item] of Object.entries(map)) {
    if (typeof item !== 'string') throw new Error(`${what} values must be text`)
    style[key] = item
  }
  return style
}

function nodeOf(value: unknown): Record<string, unknown> {
  const node = member(value, 'a node')
  if (node.type === 'text') return { type: 'text', text: textOf(node) }
  if (node.type !== 'element') throw new Error('"type" must be element or text')
  const tagName = node.tagName
  if (typeof tagName !== 'string') throw new Error('"tagName" must be a string')
  if (!Array.isArray(node.children)) throw new Error('"children" must be a list')
  let shader: { frame?: string } | undefined
  if (node.shader !== undefined && node.shader !== null) {
    const raw = member(node.shader, '"shader"')
    if (raw.frame !== undefined) {
      if (typeof raw.frame !== 'string') throw new Error('"frame" must be a string')
      shader = { frame: raw.frame }
    }
  }
  return {
    type: 'element',
    tagName,
    attrs: styleOf(node.attrs, '"attrs"') ?? {},
    inlineStyle: styleOf(node.inlineStyle, '"inlineStyle"'),
    children: node.children.map(nodeOf),
    ...(shader === undefined ? {} : { shader })
  }
}

function textOf(node: Record<string, unknown>): string {
  if (typeof node.text !== 'string') throw new Error('"text" must be a string')
  return node.text
}

function documentOf(op: Record<string, unknown>): DesignDocument {
  const raw = member(op.document, '"document"')
  if (raw.type !== 'document') throw new Error('"document" must be a document')
  if (!Array.isArray(raw.children)) throw new Error('"children" must be a list')
  const tokens = raw.tokens
  return {
    type: 'document',
    children: raw.children.map(nodeOf),
    ...(tokens === undefined || tokens === null
      ? {}
      : { tokens: { themeVariables: () => stringsMember(member(tokens, '"tokens"'), 'themeVariables') } })
  } as unknown as DesignDocument
}

/** Runs `script`, one `serializeHTML` call. */
export function runHtmlExportScript(script: string): string {
  let parsed: unknown
  try {
    parsed = JSON.parse(script)
  } catch {
    throw new Error('InvalidOp: the script must be an object')
  }
  try {
    const op = member(parsed, 'the script')
    return encode(serializeHTML(documentOf(op), optionsOf(op)))
  } catch (error) {
    throw new Error(`InvalidOp: ${error instanceof Error ? error.message : String(error)}`)
  }
}
