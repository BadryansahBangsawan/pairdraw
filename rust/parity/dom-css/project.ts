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
  sceneNodesToDesignDocument,
  type SceneGraphToDesignOptions
} from '../../../packages/dom-css/src/export/projection.ts'
import type { DesignDocument, DesignElement, DesignNode } from '../../../packages/dom-css/src/types.ts'
import { encode } from '../scene-graph/core/codec.ts'
import { variableOps } from '../scene-graph/variables.ts'
import {
  InvalidOpError,
  optionalBool,
  runGraphScriptWith,
  textList,
  type ExtraOps,
  type Op
} from '../scene-graph/core.ts'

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

const projectOps: ExtraOps = (name, op, run) => {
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
