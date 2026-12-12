/**
 * Parity driver for `stateStylesToCSS` (`packages/dom-css/src/behaviours/states/css.ts`), the
 * state stylesheet the generated component writes. Input: a graph script whose last op is
 * `{ op: 'stateStylesToCSS', id }`; the earlier ops build the set. Async because the CSS object
 * model loads on first use outside a browser.
 */
import { stateStylesToCSS } from '../../../packages/dom-css/src/behaviours/states/css.ts'
import { stateStyles } from '../../../packages/dom-css/src/behaviours/states/model.ts'
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'

import { encode } from '../scene-graph/core/codec.ts'
import { runGraphScriptWith } from '../scene-graph/core.ts'
import { domCssOps } from './graph.ts'

function reducedNode(node: unknown): unknown {
  const item = node as Record<string, unknown>
  if (item.type === 'text') return { type: 'text', text: item.text }
  return {
    type: 'element',
    tagName: item.tagName,
    attrs: item.attrs,
    children: ((item.children ?? []) as unknown[]).map(reducedNode)
  }
}

/** Runs one state-stylesheet script. */
export async function runStateStylesCssScript(script: string): Promise<string> {
  let graph: SceneGraph | undefined
  try {
    let list: unknown
    try {
      list = JSON.parse(script) as unknown
    } catch {
      return JSON.stringify({ error: 'script is not a JSON list' })
    }
    if (!Array.isArray(list)) return JSON.stringify({ error: 'script is not a JSON list' })
    const final = (list.at(-1) ?? {}) as Record<string, unknown>
    if (final.op !== 'stateStylesToCSS' || typeof final.id !== 'string')
      return JSON.stringify({ error: 'the last op must be stateStylesToCSS with an id' })
    runGraphScriptWith(script, (name, op, run) => {
      graph = run.graph
      return domCssOps(name, op, run)
    })
    if (!graph) return JSON.stringify({ error: 'no graph' })
    const set = graph.getNode(final.id)
    if (!set) return JSON.stringify({ error: `InvalidOp: unknown node "${final.id}"` })
    const styles = stateStyles(graph, set)
    if (!styles) return encode(null)
    const sheet = await stateStylesToCSS(styles)
    return encode({
      css: sheet.css,
      document: { type: 'document', children: sheet.document.children.map(reducedNode) }
    })
  } catch (error) {
    const message =
      typeof error === 'object' && error !== null && 'message' in error
        ? String((error as { message: unknown }).message)
        : String(error)
    return JSON.stringify({ error: message })
  }
}
