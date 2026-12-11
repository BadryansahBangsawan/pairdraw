/**
 * Parity driver for `designDocumentToTailwindJSX` (`packages/dom-css/src/export/tailwind-jsx.ts`):
 * a `DesignDocument` printed as Tailwind JSX by `@pairdraw/emit`'s esrap printer. The Rust
 * counterpart is `rust/dom-css-tailwind-jsx-rs` on `rust/shared/dom-css-tailwind-jsx`.
 *
 * One op per script: `{ document: DesignDocument }` → `designDocumentToTailwindJSX(document)`.
 * A document element's `sourceSceneNode` needs `type` and `name` only. A member of another type
 * fails the op with `InvalidOp`.
 */
import { designDocumentToTailwindJSX } from '../../../packages/dom-css/src/export/tailwind-jsx.ts'
import type { DesignDocument } from '../../../packages/dom-css/src/types.ts'
import { encode, isRecord } from '../scene-graph/core/codec.ts'

function member(value: unknown, what: string): Record<string, unknown> {
  if (!isRecord(value)) throw new Error(`${what} must be an object`)
  return value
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

function componentOf(value: unknown): Record<string, unknown> {
  const component = member(value, 'a component')
  const type = component.type
  if (typeof type !== 'string') throw new Error('"type" must be a string')
  const props = component.props
  if (props !== undefined && props !== null) member(props, '"props"')
  const children = component.children
  if (children !== undefined && !Array.isArray(children)) throw new Error('"children" must be a list')
  return {
    type,
    props: (props ?? {}) as Record<string, unknown>,
    children: ((children ?? []) as unknown[]).map(componentOf)
  }
}

function shaderOf(value: unknown): Record<string, unknown> {
  const shader = member(value, '"shader"')
  const preset = member(shader.preset, '"preset"')
  if (!Array.isArray(preset.components)) throw new Error('"components" must be a list')
  return { preset: { components: preset.components.map(componentOf) } }
}

function nodeOf(value: unknown): Record<string, unknown> {
  const node = member(value, 'a node')
  if (node.type === 'text') {
    if (typeof node.text !== 'string') throw new Error('"text" must be a string')
    return { type: 'text', text: node.text }
  }
  if (node.type !== 'element') throw new Error('"type" must be element or text')
  if (typeof node.tagName !== 'string') throw new Error('"tagName" must be a string')
  if (!Array.isArray(node.children)) throw new Error('"children" must be a list')
  let source: { type: string; name?: string } | undefined
  if (node.sourceSceneNode !== undefined && node.sourceSceneNode !== null) {
    const raw = member(node.sourceSceneNode, '"sourceSceneNode"')
    if (typeof raw.type !== 'string') throw new Error('"type" must be a string')
    if (raw.name !== undefined && raw.name !== null && typeof raw.name !== 'string')
      throw new Error('"name" must be a string')
    source = { type: raw.type, ...(typeof raw.name === 'string' ? { name: raw.name } : {}) }
  }
  return {
    type: 'element',
    tagName: node.tagName,
    attrs: styleOf(node.attrs, '"attrs"') ?? {},
    inlineStyle: styleOf(node.inlineStyle, '"inlineStyle"'),
    children: node.children.map(nodeOf),
    ...(source === undefined ? {} : { sourceSceneNode: source }),
    ...(node.shader === undefined ? {} : { shader: shaderOf(node.shader) })
  }
}

/** Runs `script`, one `designDocumentToTailwindJSX` call. */
export function runTailwindJsxScript(script: string): string {
  let parsed: unknown
  try {
    parsed = JSON.parse(script)
  } catch {
    throw new Error('InvalidOp: the script must be an object')
  }
  try {
    const op = member(parsed, 'the script')
    const raw = member(op.document, '"document"')
    if (raw.type !== 'document') throw new Error('"document" must be a document')
    if (!Array.isArray(raw.children)) throw new Error('"children" must be a list')
    const tokens = raw.tokens
    const document = {
      type: 'document',
      children: raw.children.map(nodeOf),
      ...(tokens === undefined || tokens === null
        ? {}
        : {
            tokens: {
              themeVariables: () => {
                const list = member(tokens, '"tokens"').themeVariables
                if (!Array.isArray(list) || list.some((item) => typeof item !== 'string'))
                  throw new Error('"themeVariables" must be a list of strings')
                return list
              }
            }
          })
    } as unknown as DesignDocument
    return encode(designDocumentToTailwindJSX(document))
  } catch (error) {
    throw new Error(`InvalidOp: ${error instanceof Error ? error.message : String(error)}`)
  }
}
