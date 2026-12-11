/**
 * Parity driver for `exportHTMLBundle` (`packages/dom-css/src/export/bundle.ts`), the page a
 * projection becomes: a fragment or a standalone page, its stylesheet inline or beside it.
 *
 * A script is S1 ops building a graph, then a `sceneNodesToDesignDocument` op whose document the
 * bundle consumes, then a final `exportHTMLBundle` op:
 * `{ html?: 'fragment' | 'standalone', style?: 'inline' | 'tailwind',
 *    assets?: 'inline' | 'external', assetBasePath?: string }`. Any other `html`/`style`/`assets`
 * value reads as the default, as the original's `??` does. `fonts` must be absent or `none`, and
 * `loadTailwindStylesheet` is refused: the browser and Node loaders are not ported.
 *
 * Refused, as the Rust port declines them: `fonts` other than `none`, a stylesheet loader, and a
 * standalone page with Tailwind classes (the class compile is the Tailwind JS compiler).
 *
 * The result is `{"head": <the projection ops' output>, "bundle": <the bundle> | null}`; the
 * bundle is `{entrypoint, files: [{path, content}]}` with text contents only (no case produces a
 * binary asset: image paints decline before the projection emits one).
 */
import {
  exportHTMLBundle,
  type ExportHTMLBundle,
  type ExportHTMLBundleOptions
} from '../../../packages/dom-css/src/export/bundle.ts'
import {
  sceneNodesToDesignDocument,
  type SceneGraphToDesignOptions
} from '../../../packages/dom-css/src/export/projection.ts'
import type { DesignDocument, DesignElement, DesignNode } from '../../../packages/dom-css/src/types.ts'
import { vectorElement } from '../../../packages/core/src/io/formats/html/vectors.ts'
import { encode, isRecord } from '../scene-graph/core/codec.ts'
import { InvalidOpError, optionalBool, optionalText, runGraphScriptWith, textList, type ExtraOps, type Op } from '../scene-graph/core.ts'

function tokensOption(op: Op): boolean {
  const value = op.tokens
  if (value === undefined) {
    throw new InvalidOpError('Unported: tokens')
  }
  if (typeof value !== 'boolean') throw new InvalidOpError('"tokens" must be a boolean')
  return value
}

function nodeIds(op: Op): string[] {
  return op.nodeIds === undefined ? [] : textList(op, 'nodeIds')
}

function reducedNode(node: DesignNode): unknown {
  if (node.type === 'text') return { type: 'text', text: node.text }
  return reducedElement(node)
}

function reducedElement(node: DesignElement): unknown {
  return {
    type: 'element',
    tagName: node.tagName,
    attrs: node.attrs,
    ...(node.inlineStyle === undefined ? {} : { inlineStyle: node.inlineStyle }),
    children: node.children.map(reducedNode),
    ...(node.sourceSceneNodeId === undefined ? {} : { sourceSceneNodeId: node.sourceSceneNodeId })
  }
}

function reducedDocument(document: DesignDocument): unknown {
  return { type: 'document', children: document.children.map(reducedNode) }
}

/** The projection op: stores its document for the bundle op and returns the reduced document. */
function projectOp(op: Op, run: Parameters<ExtraOps>[2], store: (document: DesignDocument) => void): string {
  const tokens = tokensOption(op)
  const options: Omit<SceneGraphToDesignOptions, 'rootId'> = {
    includeSourceIds: optionalBool(op, 'includeSourceIds') ?? true,
    includeLayerNames: optionalBool(op, 'includeLayerNames') ?? false,
    tokens,
    ...(optionalBool(op, 'vectorElement') ? { vectorElement: (graph, node) => vectorElement(graph, node) } : {})
  }
  const document = sceneNodesToDesignDocument(run.graph, nodeIds(op), options)
  store(document)
  return encode(reducedDocument(document))
}

interface BundleOpOptions {
  html: 'fragment' | 'standalone'
  style: 'inline' | 'tailwind'
  assets: 'inline' | 'external'
  assetBasePath: string
}

function bundleOpOptions(op: Op): BundleOpOptions {
  const fonts = optionalText(op, 'fonts')
  if (fonts !== undefined && fonts !== 'none') throw new InvalidOpError('Unported: font assets')
  if (op.loadTailwindStylesheet !== undefined) {
    throw new InvalidOpError('Unported: Tailwind stylesheet loader')
  }
  const html = optionalText(op, 'html')
  const style = optionalText(op, 'style')
  const assets = optionalText(op, 'assets')
  if (html === 'standalone' && style === 'tailwind') {
    throw new InvalidOpError('Unported: standalone Tailwind stylesheet')
  }
  return {
    html: html === 'standalone' ? 'standalone' : 'fragment',
    style: style === 'tailwind' ? 'tailwind' : 'inline',
    assets: assets === 'external' ? 'external' : 'inline',
    assetBasePath: optionalText(op, 'assetBasePath') ?? 'assets'
  }
}

function bundleResult(bundle: ExportHTMLBundle): unknown {
  return {
    entrypoint: bundle.entrypoint,
    files: bundle.files.map((file) => {
      if (typeof file.content !== 'string') throw new InvalidOpError('Unported: binary bundle asset')
      return { path: file.path, content: file.content }
    })
  }
}

/** Runs `script`: builds the graph, projects it, and bundles the projection. */
export async function runBundleScript(script: string): Promise<string> {
  let parsed: unknown
  try {
    parsed = JSON.parse(script)
  } catch {
    parsed = undefined
  }
  if (!Array.isArray(parsed)) return runGraphScriptWith(script, () => undefined)

  const head = parsed.slice(0, -1)
  const last = parsed.at(-1)
  if (!isRecord(last) || last.op !== 'exportHTMLBundle') {
    throw new InvalidOpError('the last op must be exportHTMLBundle')
  }
  const options = bundleOpOptions(last)

  let document: DesignDocument | undefined
  const store = (projected: DesignDocument) => {
    document = projected
  }
  const projectOps: ExtraOps = (name, op, run) =>
    name === 'sceneNodesToDesignDocument' ? projectOp(op, run, store) : undefined
  const headText = runGraphScriptWith(JSON.stringify(head), projectOps)
  const headResult: unknown = JSON.parse(headText)
  if (!document) return JSON.stringify({ head: headResult, bundle: null })

  const bundle = await exportHTMLBundle(document, {
    ...options,
    fonts: 'none'
  } satisfies ExportHTMLBundleOptions)
  return JSON.stringify({ head: headResult, bundle: bundleResult(bundle) })
}
