/**
 * Parity driver for `sceneNodesToDesignDocument` (`packages/dom-css/src/export/projection.ts`),
 * the graph → `DesignDocument` projection the HTML and Tailwind JSX exports read. The Rust
 * counterpart is `rust/dom-css-project-rs` on `rust/shared/dom-css-project`.
 *
 * Every S1 operation of `../scene-graph/core.ts` builds the graph, plus:
 * - `sceneNodesToDesignDocument`: `{ nodeIds: string[], options?: { includeSourceIds?: boolean,
 *   includeLayerNames?: boolean, tokens: false, vectorElement?: boolean } }`. `tokens` must be
 *   false: the Rust port does not carry the token collector, and a document with token references
 *   declines. `vectorElement: true` draws vector-shaped layers as the HTML export's inline SVG
 *   (core's `vectorElement`, without a boolean path); otherwise they project as boxes.
 *
 * The result is the document reduced to the fields both sides carry: `type`, `children`,
 * `tagName`, `attrs`, `inlineStyle`, `sourceSceneNodeId`, and text. The graph, the token
 * collector and the full source nodes stay out of the compared value.
 */
import { vectorElement } from '../../../packages/core/src/io/formats/html/vectors.ts'
import {
  designNodeDraws,
  paintsSomething,
  sceneGraphToDesignDocument,
  sceneNodesToDesignDocument,
  type SceneGraphToDesignOptions
} from '../../../packages/dom-css/src/export/projection.ts'
import {
  sceneNodesToTailwindJSX,
  sceneNodesToTailwindJSXWithLayers
} from '../../../packages/dom-css/src/export/tailwind-jsx.ts'
import { layerKind, projectVariant } from '../../../packages/dom-css/src/behaviours/states/layers.ts'
import { diamondFillToCSS, gradientFillToCSS } from '../../../packages/dom-css/src/export/css.ts'
import type { StateElement, VariantLayer } from '../../../packages/dom-css/src/behaviours/states/types.ts'
import type { DesignDocument, DesignElement, DesignNode } from '../../../packages/dom-css/src/types.ts'
import { encode } from '../scene-graph/core/codec.ts'
import { variableOps } from '../scene-graph/variables.ts'
import {
  InvalidOpError,
  optionalBool,
  runGraphScriptWith,
  text,
  textList,
  type ExtraOps,
  type Op
} from '../scene-graph/core.ts'

function tokensOption(op: Op): boolean {
  const value = op.tokens
  if (value === undefined) return true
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


/** A projected variant layer reduced to the fields both sides carry. */
function reducedLayer(layer: VariantLayer): unknown {
  return {
    key: layer.key,
    kind: layer.kind ?? null,
    name: layer.name,
    tagName: layer.element.tagName,
    attrs: layer.element.attrs,
    ...(layer.element.inlineStyle === undefined ? {} : { inlineStyle: layer.element.inlineStyle }),
    children: layer.children.map((child) =>
      child.type === 'text' ? { text: child.text } : reducedLayer(child)
    )
  }
}

function reducedStateElement(element: StateElement): unknown {
  return {
    key: element.key,
    kind: element.kind ?? null,
    name: element.name,
    tagName: element.tagName,
    attrs: element.attrs,
    base: element.base,
    children: element.children.map((child) =>
      child.type === 'text' ? { text: child.text } : reducedStateElement(child)
    )
  }
}

const projectOps: ExtraOps = (name, op, run) => {
  if (name === 'setImage') {
    const hash = text(op, 'hash')
    const bytes = (op.bytes as number[]).map(Number)
    run.graph.images.set(hash, Uint8Array.from(bytes))
    return encode({ ok: true })
  }
  if (name === 'layerKind') {
    return encode(layerKind(run.graph, run.graph.getNode(text(op, 'id'))) ?? null)
  }
  if (name === 'projectVariant') {
    const layer = projectVariant(run.graph, run.graph.getNode(text(op, 'id')))
    return encode(layer && reducedLayer(layer))
  }
  if (name === 'diamondFillToCSS') {
    return encode(diamondFillToCSS(op.fill as never) ?? null)
  }
  if (name === 'gradientFillToCSS') {
    const width = op.width
    const height = op.height
    if (typeof width !== 'number' || !Number.isFinite(width))
      throw new InvalidOpError('"width" must be a number')
    if (typeof height !== 'number' || !Number.isFinite(height))
      throw new InvalidOpError('"height" must be a number')
    return encode(gradientFillToCSS(op.fill as never, width, height) ?? null)
  }
  if (name === 'paintsSomething') {
    return encode(paintsSomething(op.style as Record<string, string>))
  }
  if (name === 'sceneNodesToTailwindJSX' || name === 'sceneNodesToTailwindJSXWithLayers') {
    const services = {
      ...(optionalBool(op, 'vectorElement') ? { vectorElement: (graph, node) => vectorElement(graph, node) } : {})
    }
    if (name === 'sceneNodesToTailwindJSX')
      return encode(sceneNodesToTailwindJSX(run.graph, nodeIds(op), services))
    return encode(sceneNodesToTailwindJSXWithLayers(run.graph, nodeIds(op), services))
  }
  if (name === 'designNodeDraws') {
    return encode(designNodeDraws(op.node as never))
  }
  if (name === 'sceneGraphToDesignDocument') {
    const options: SceneGraphToDesignOptions = {
      includeSourceIds: optionalBool(op, 'includeSourceIds') ?? true,
      includeLayerNames: optionalBool(op, 'includeLayerNames') ?? false,
      tokens: tokensOption(op)
    }
    if (typeof op.rootId === 'string') options.rootId = op.rootId
    if (optionalBool(op, 'vectorElement'))
      options.vectorElement = (graph, node) => vectorElement(graph, node)
    return encode(reducedDocument(sceneGraphToDesignDocument(run.graph, options)))
  }
  if (name !== 'sceneNodesToDesignDocument') return variableOps(name, op, run)
  const tokens = tokensOption(op)
  const options: Omit<SceneGraphToDesignOptions, 'rootId'> = {
    includeSourceIds: optionalBool(op, 'includeSourceIds') ?? true,
    includeLayerNames: optionalBool(op, 'includeLayerNames') ?? false
  }
  const document = sceneNodesToDesignDocument(run.graph, nodeIds(op), {
    ...options,
    tokens,
    ...(optionalBool(op, 'vectorElement') ? { vectorElement: (graph, node) => vectorElement(graph, node) } : {})
  })
  return encode(reducedDocument(document))
}

/** Runs `script` with the projection op plus the S1 ops on a fresh graph. */
export function runProjectScript(script: string): string {
  return runGraphScriptWith(script, projectOps)
}
