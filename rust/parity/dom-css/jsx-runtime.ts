/**
 * Parity driver for `packages/dom-css/src/import/jsx/core.ts`: the JSX runtime (`jsx`, `jsxs`,
 * `Fragment`, `jsxToDesignDocumentCore`) and `jsxDEV` (`dev-runtime.ts`, which forwards to
 * `jsx`). A transport spec stands in for the JS values: a tag is a string or `{$fragment:true}`,
 * props are a plain object, and children are strings, numbers, booleans, null, node objects or
 * lists of those. A function tag cannot cross as JSON, so the driver refuses it as `Unported`.
 *
 * The CSS runtime wrappers (`jsxToDesignDocument`, `jsxToSceneGraph`, the Tailwind variants) are
 * not here: they compute styles through the browser/headless runtime.
 */
import { Fragment, jsx, jsxToDesignDocumentCore, jsxs } from '../../../packages/dom-css/src/import/jsx/core.ts'
import {
  jsxToDesignDocument,
  jsxToSceneGraph,
  tailwindJSXToDesignDocument,
  tailwindJSXToSceneGraph
} from '../../../packages/dom-css/src/import/jsx/runtime.ts'
import { createHeadlessCSSRuntime } from '../../../packages/dom-css/src/runtime/headless/runtime.ts'
import { jsxDEV } from '../../../packages/dom-css/src/import/jsx/dev-runtime.ts'
import { encode, isRecord } from '../scene-graph/core/codec.ts'
import { invalidSpec } from './jsx-spec.ts'

type Spec = unknown

function tagOf(value: unknown): unknown {
  if (typeof value === 'string') return value
  if (isRecord(value) && value.$fragment === true) return Fragment
  throw new Error('Unported: a JSX tag that is not a string or Fragment')
}

function propsOf(value: unknown): Record<string, unknown> {
  if (!isRecord(value)) throw new Error('Unported: JSX props that are not an object')
  return value
}

/** The document reduced to the fields both sides carry. */
function reducedNode(value: unknown): unknown {
  const item = value as Record<string, unknown>
  if (item.type === 'text') return { type: 'text', text: item.text }
  return {
    type: 'element',
    tagName: item.tagName,
    attrs: item.attrs,
    ...(item.inlineStyle === undefined ? {} : { inlineStyle: item.inlineStyle }),
    children: ((item.children ?? []) as unknown[]).map(reducedNode)
  }
}

function reduced(nodes: unknown[]): unknown {
  return { type: 'document', children: nodes.map(reducedNode) }
}

/** The graph's generated ids renamed in first-appearance order, so a run's clock or random
 * prefix does not reach the compared value. */
function canonicalIds(text: string): string {
  const names = new Map<string, string>()
  return text.replace(/(\\?)"([0-9]+:[0-9]+)\1"/g, (_match, slash: string, id: string) => {
    const name = names.get(id) ?? `id${names.size + 1}`
    names.set(id, name)
    return `${slash}"${name}${slash}"`
  })
}

/** A JSX input spec (`{tag, props}` nested) as the elements `jsxToDesignDocument` takes. */
function build(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(build)
  if (isRecord(value) && !('tag' in value)) invalidSpec()
  if (isRecord(value) && 'tag' in value) {
    const props = isRecord(value.props) ? value.props : {}
    const children = 'children' in props ? build(props.children) : undefined
    return jsx(tagOf(value.tag) as never, { ...props, children } as never) as unknown
  }
  return value
}

/** `runJsxRuntimeScript`: one op per script. */
export async function runJsxRuntimeScript(script: string): Promise<string> {
  let op: Record<string, unknown>
  try {
    op = JSON.parse(script) as Record<string, unknown>
  } catch {
    return JSON.stringify({ error: 'invalid script' })
  }
  try {
    if (op.op === 'jsx' || op.op === 'jsxs' || op.op === 'jsxDEV') {
      const tag = tagOf(op.tag)
      const props = propsOf(op.props)
      const nodes =
        op.op === 'jsxDEV'
          ? jsxDEV(tag as never, props as never)
          : op.op === 'jsxs'
            ? jsxs(tag as never, props as never)
            : jsx(tag as never, props as never)
      return encode(reduced(Array.isArray(nodes) ? nodes : [nodes]))
    }
    if (op.op === 'jsxToDesignDocument') {
      const input = build(op.input ?? null) as never
      const cssText = typeof op.cssText === 'string' ? op.cssText : undefined
      const document = await jsxToDesignDocument(input, {
        cssText,
        runtime: createHeadlessCSSRuntime()
      })
      return encode(document)
    }
    if (op.op === 'jsxToSceneGraph') {
      const input = build(op.input ?? null) as never
      const cssText = typeof op.cssText === 'string' ? op.cssText : undefined
      const graph = await jsxToSceneGraph(input, {
        ...(cssText === undefined ? {} : { cssText }),
        runtime: createHeadlessCSSRuntime(),
        ...(typeof op.pageName === 'string' ? { pageName: op.pageName } : {})
      })
      const { encodeNode } = await import('../scene-graph/core.ts')
      return canonicalIds(
        JSON.stringify({ nodes: [...graph.nodes.values()].map((node) => encodeNode(node)) })
      )
    }
    if (op.op === 'tailwindJSXToDesignDocument' || op.op === 'tailwindJSXToSceneGraph') {
      const input = build(op.input ?? null) as never
      const candidates = op.candidates as string | string[]
      const cssText = typeof op.cssText === 'string' ? op.cssText : undefined
      const options = {
        ...(cssText === undefined ? {} : { cssText }),
        runtime: createHeadlessCSSRuntime(),
        ...(typeof op.pageName === 'string' ? { pageName: op.pageName } : {})
      }
      if (op.op === 'tailwindJSXToDesignDocument') {
        return encode(await tailwindJSXToDesignDocument(input, candidates, options))
      }
      const graph = await tailwindJSXToSceneGraph(input, candidates, options)
      const { encodeNode } = await import('../scene-graph/core.ts')
      return canonicalIds(
        JSON.stringify({ nodes: [...graph.nodes.values()].map((node) => encodeNode(node)) })
      )
    }
    if (op.op === 'jsxToDesignDocumentCore') {
      return encode(reduced(jsxToDesignDocumentCore((op.input ?? null) as never).children))
    }
    return JSON.stringify({ error: 'invalid script' })
  } catch (error) {
    const message =
      typeof error === 'object' && error !== null && 'message' in error
        ? String((error as { message: unknown }).message)
        : String(error)
    return JSON.stringify({ error: message })
  }
}
