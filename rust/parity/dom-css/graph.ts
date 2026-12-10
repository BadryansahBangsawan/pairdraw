/**
 * Parity driver for the SceneGraph-taking exports of `packages/dom-css/src` as named `fn` ops on
 * the Rust SceneGraph (lane D). Every S1, S3, S4 and S6 operation runs as in
 * `rust/parity/pen/ops.ts` (chained `instanceOps`, then `variableOps`), so a script builds any
 * graph state, then calls an export on it. The Rust counterpart is `rust/dom-css-graph-rs`.
 *
 * Node arguments are node ids (`id`, `parent`); a style argument is a `style` object of strings
 * the op copies, passes in and returns as it was left. An export that takes a callback uses a named
 * one (`css`: "literal" | "field" | "var").
 */
import type { SceneGraph, SceneNode } from '../../../packages/scene-graph/src/graph.ts'
import { behaviourArgs } from '../../../packages/dom-css/src/behaviours/args.ts'
import { layerKind } from '../../../packages/dom-css/src/behaviours/states/layers.ts'
import { ownerVariants } from '../../../packages/dom-css/src/behaviours/states/model.ts'
import { applyParagraphs } from '../../../packages/dom-css/src/import/text.ts'
import { variantConditions } from '../../../packages/dom-css/src/behaviours/states/conditions.ts'
import { drawsAsMain } from '../../../packages/dom-css/src/export/components/drawn.ts'
import { shownText } from '../../../packages/dom-css/src/export/components/references.ts'
import { collectionVariables } from '../../../packages/dom-css/src/tokens/names.ts'
import {
  applyContainerLayout,
  applyFlowSizing,
  applyGridPlacement,
  applyWrappedAlignContent,
  type FlowKind,
  type ParentFlow
} from '../../../packages/dom-css/src/import/flow.ts'
import { borderWidths } from '../../../packages/dom-css/src/export/css.ts'
import { addGridContainer, addGridPlacement } from '../../../packages/dom-css/src/export/grid.ts'
import {
  addPositioning,
  constraintSizes,
  placement
} from '../../../packages/dom-css/src/export/position.ts'
import { ownLayerName } from '../../../packages/dom-css/src/export/projection.ts'
import { textCaseToCSS, uniformLetterSpacing } from '../../../packages/dom-css/src/export/text.ts'
import { decode, encode, isRecord } from '../scene-graph/core/codec.ts'
import {
  type ExtraOps,
  InvalidOpError,
  type Op,
  nodeFields,
  optionalBool,
  optionalText,
  runGraphScriptWith,
  text
} from '../scene-graph/core.ts'
import { instanceOps } from '../scene-graph/instances.ts'
import { variableOps } from '../scene-graph/variables.ts'

function requireNode(graph: SceneGraph, id: string): SceneNode {
  const node = graph.getNode(id)
  if (!node) throw new InvalidOpError(`unknown node "${id}"`)
  return node
}

/** The node `key` names, or `undefined` when the op has no such field or it is null. */
function optionalNode(graph: SceneGraph, op: Op, key: string): SceneNode | undefined {
  const value = op[key]
  if (value === undefined || value === null) return undefined
  if (typeof value !== 'string') throw new InvalidOpError(`"${key}" must be a string`)
  return requireNode(graph, value)
}

function styleOf(op: Op): Record<string, string> {
  const value = op.style
  if (value === undefined) return {}
  if (!isRecord(value)) throw new InvalidOpError('"style" must be an object')
  const style: Record<string, string> = {}
  for (const [key, item] of Object.entries(value)) {
    if (typeof item !== 'string') throw new InvalidOpError('"style" values must be text')
    style[key] = item
  }
  return style
}

type Axis = 'width' | 'height'

function axisOf(op: Op): Axis {
  const axis = op.axis
  if (axis !== 'width' && axis !== 'height') throw new InvalidOpError('"axis" must be width or height')
  return axis
}

type Css = (field: string, literal: string) => string

function namedCss(name: unknown): Css {
  if (name === undefined || name === 'literal') return (_field, literal) => literal
  if (name === 'field') return (field, literal) => `${field}:${literal}`
  if (name === 'var') return (field, literal) => `var(--${field}, ${literal})`
  throw new InvalidOpError(`unknown callback "${String(name)}"`)
}

function nodeList(graph: SceneGraph, op: Op, key: string): SceneNode[] {
  const value = op[key]
  if (!Array.isArray(value) || value.some((item) => typeof item !== 'string'))
    throw new InvalidOpError(`"${key}" must be a list of strings`)
  return value.map((id: string) => requireNode(graph, id))
}

function numbers(op: Op, key: string): number[] {
  const value = decode(op[key])
  if (!Array.isArray(value) || value.some((item) => typeof item !== 'number'))
    throw new InvalidOpError(`"${key}" must be a list of numbers`)
  return value
}

function flowOf(op: Op): FlowKind {
  const flow = op.flow
  if (flow !== 'block' && flow !== 'flex' && flow !== 'grid' && flow !== 'inline')
    throw new InvalidOpError('"flow" must be block, flex, grid or inline')
  return flow
}

function parentFlowOf(op: Op): ParentFlow {
  const flow = op.parentFlow
  if (flow === 'none') return flow
  if (flow !== 'block' && flow !== 'flex' && flow !== 'grid' && flow !== 'inline')
    throw new InvalidOpError('"parentFlow" must be none, block, flex, grid or inline')
  return flow
}

const domCssOps: ExtraOps = (name, op, run) => {
  const graph = run.graph
  switch (name) {
    case 'borderWidths':
      return encode(borderWidths(requireNode(graph, text(op, 'id'))))
    case 'textCaseToCSS':
      return encode(textCaseToCSS(op.value as SceneNode['textCase']))
    case 'ownLayerName':
      return encode(ownLayerName(requireNode(graph, text(op, 'id'))))
    case 'addGridContainer': {
      const style = styleOf(op)
      addGridContainer(style, requireNode(graph, text(op, 'id')), namedCss(op.css))
      return encode(style)
    }
    case 'addGridPlacement': {
      const style = styleOf(op)
      addGridPlacement(style, requireNode(graph, text(op, 'id')))
      return encode(style)
    }
    case 'constraintSizes':
      return encode(
        constraintSizes(
          requireNode(graph, text(op, 'id')),
          optionalNode(graph, op, 'parent'),
          axisOf(op)
        )
      )
    case 'placement': {
      const placed = placement(requireNode(graph, text(op, 'id')), optionalNode(graph, op, 'parent'))
      return encode(placed && { parent: placed.parent?.id })
    }
    case 'addPositioning': {
      const style = styleOf(op)
      addPositioning(style, requireNode(graph, text(op, 'id')), optionalNode(graph, op, 'parent'))
      return encode(style)
    }
    case 'applyGridPlacement': {
      const node = requireNode(graph, text(op, 'id'))
      applyGridPlacement(node, styleOf(op))
      return encode(undefined)
    }
    case 'applyContainerLayout': {
      const node = requireNode(graph, text(op, 'id'))
      const tagName = optionalText(op, 'tag') ?? 'div'
      const style = styleOf(op)
      applyContainerLayout(
        node,
        { type: 'element', tagName, attrs: {}, children: [] },
        style,
        flowOf(op)
      )
      return encode(undefined)
    }
    case 'applyWrappedAlignContent': {
      const node = requireNode(graph, text(op, 'id'))
      applyWrappedAlignContent(graph, node, styleOf(op))
      return encode(undefined)
    }
    case 'applyFlowSizing': {
      const node = requireNode(graph, text(op, 'id'))
      const style = styleOf(op)
      applyFlowSizing(graph, node, style, text(op, 'display'), parentFlowOf(op))
      return encode(undefined)
    }
    case 'applyParagraphs': {
      const node = requireNode(graph, text(op, 'id'))
      const textParagraphs = nodeFields(op, 'fields').textParagraphs ?? []
      const spaceAfter = numbers(op, 'spaceAfter')
      const indents = numbers(op, 'indents')
      if (spaceAfter.length !== textParagraphs.length || indents.length !== textParagraphs.length)
        throw new InvalidOpError('"spaceAfter" and "indents" must have one entry per paragraph')
      const hangingList = optionalBool(op, 'hangingList') ?? false
      applyParagraphs(node, {
        text: '',
        styleRuns: [],
        textParagraphs,
        spaceAfter,
        indents,
        hangingList
      })
      return encode(undefined)
    }
    case 'uniformLetterSpacing': {
      const length = uniformLetterSpacing(requireNode(graph, text(op, 'id')))
      return encode(length && { unit: length.unit, value: length.value })
    }
    case 'variantConditions': {
      const set = requireNode(graph, text(op, 'id'))
      const read = variantConditions(graph, set)
      return encode(nodeList(graph, op, 'variants').map((variant) => read(variant)))
    }
    case 'drawsAsMain': {
      const instance = requireNode(graph, text(op, 'instance'))
      const main = requireNode(graph, text(op, 'main'))
      return encode(drawsAsMain(graph, instance, main))
    }
    case 'shownText': {
      const instance = requireNode(graph, text(op, 'instance'))
      return encode(shownText(graph, instance, text(op, 'propertyId')))
    }
    case 'behaviourArgs':
      return encode(behaviourArgs(graph, requireNode(graph, text(op, 'id'))))
    case 'layerKind':
      return encode(layerKind(graph, optionalNode(graph, op, 'id')))
    case 'ownerVariants':
      return encode(ownerVariants(graph, requireNode(graph, text(op, 'id'))).map((node) => node.id))
    case 'collectionVariables':
      return encode(collectionVariables(graph).map((variable) => variable.id))
    default:
      return instanceOps(name, op, run) ?? variableOps(name, op, run)
  }
}

/** Runs `script` with the dom-css export ops plus the S1, S3, S4 and S6 ops on a fresh graph. */
export function runDomCssScript(script: string): string {
  return runGraphScriptWith(script, domCssOps)
}
