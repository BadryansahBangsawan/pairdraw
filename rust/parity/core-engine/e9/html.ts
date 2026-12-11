/**
 * The HTML reader of the E9 driver (`../e9.ts`): parse5's tree (`htmlParse`, what
 * `createHeadlessCSSRuntime().parseHTML` and `extractEmbeddedCSSText` read), the styled document
 * (`htmlStyled`) and `readHTMLDocument` on a new graph (`htmlRead`). The Rust side is
 * `rust/shared/core-editor/src/e9/html.rs` on `rust/shared/html-dom`.
 */
import { parse, parseFragment } from '../../../../packages/dom-css/node_modules/parse5/dist/index.js'

import { createHeadlessCSSRuntime } from '../../../../packages/dom-css/src/runtime/headless/runtime.ts'
import { htmlToDesignDocument } from '../../../../packages/dom-css/src/import/html.ts'
import type { DesignNode } from '../../../../packages/dom-css/src/types.ts'
import { encode } from '../../scene-graph/core/codec.ts'
import { InvalidOpError, optionalText, text, type Op } from '../../scene-graph/core.ts'

type Parse5Node = {
  nodeName: string
  tagName?: string
  namespaceURI?: string
  value?: string
  data?: string
  name?: string
  publicId?: string
  systemId?: string
  attrs?: { name: string; value: string; namespace?: string; prefix?: string }[]
  childNodes?: Parse5Node[]
  content?: { childNodes: Parse5Node[] }
}

/** A parse5 node as data: the fields the importers read, in a fixed key order. */
function dump(node: Parse5Node): unknown {
  switch (node.nodeName) {
    case '#text':
      return { t: 'text', v: node.value }
    case '#comment':
      return { t: 'comment', v: node.data }
    case '#documentType':
      return { t: 'doctype', name: node.name, publicId: node.publicId, systemId: node.systemId }
    default: {
      const element: Record<string, unknown> = {
        t: 'el',
        tag: node.tagName,
        ns: node.namespaceURI,
        attrs: (node.attrs ?? []).map((a) => [a.name, a.value, a.namespace ?? null, a.prefix ?? null]),
        children: (node.childNodes ?? []).map(dump)
      }
      if (node.content) element.content = node.content.childNodes.map(dump)
      return element
    }
  }
}

/** The styled document as data: attributes and styles as entries, in the JS objects' key order. */
export function dumpDesign(node: DesignNode): unknown {
  if (node.type === 'text') return { type: 'text', text: node.text }
  return {
    type: 'element',
    tagName: node.tagName,
    attrs: Object.entries(node.attrs),
    inline: node.inlineStyle ? Object.entries(node.inlineStyle) : null,
    computed: node.computedStyle ? Object.entries(node.computedStyle) : null,
    children: node.children.map(dumpDesign)
  }
}

export const pendingHtml: Array<Promise<string>> = []

const marker = (index: number) => `"@@html-${index}@@"`

/**
 * Runs the async reader now and answers with a placeholder the script's end replaces. The reader
 * builds its graph after its first await, so a script holds one such op, last, to draw the id
 * counter in the same order as the Rust side.
 */
export function deferHtml(task: () => Promise<string>): string {
  const index = pendingHtml.length
  pendingHtml.push(
    task().catch((error: unknown) => `{"error":${encode(String(error))}}`)
  )
  return marker(index)
}

/** `out` with every HTML read's placeholder replaced by its result. */
export async function settleHtml(out: string): Promise<string> {
  const results = await Promise.all(pendingHtml)
  let result = out
  results.forEach((value, index) => {
    result = result.replace(marker(index), () => value)
  })
  return result
}

export function htmlOps(name: string, op: Op): string | undefined {
  switch (name) {
    case 'htmlStyled': {
      const html = text(op, 'html')
      const cssText = optionalText(op, 'cssText')
      return deferHtml(async () => {
        const styled = await htmlToDesignDocument(html, {
          cssText,
          runtime: createHeadlessCSSRuntime()
        })
        return encode(styled.children.map(dumpDesign))
      })
    }
    case 'htmlParse': {
      const html = text(op, 'html')
      if (op.document !== undefined && typeof op.document !== 'boolean')
        throw new InvalidOpError('"document" must be a boolean')
      const root = (op.document === true ? parse(html) : parseFragment(html)) as Parse5Node
      return encode((root.childNodes ?? []).map(dump))
    }
    default:
      return undefined
  }
}
