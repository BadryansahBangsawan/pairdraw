/**
 * Parity driver for slice S3 of the Rust SceneGraph (variables and bound paints): every S1
 * operation (`core.ts`) plus the variable members of `SceneGraph`, the `variables/` helpers that
 * take the graph, and `findInstanceAncestor`. The Rust counterpart is `rust/sg-variables-rs`.
 *
 * Values are checked by `variables/check.ts` (ADR-029); a value the checker refuses fails the op
 * with `InvalidVariable: <path>: ...` on both sides. `updateVariable` and
 * `updateVariableCollection` take a named mutator. A shader uniform binding
 * (`fills/<n>/uniforms/<name>`) is stored with the paint's shader entry in `pluginData`.
 *
 * `variablesState` returns the variable tables: variables and collections in map order, the
 * active modes, and per layer the bound paint fields whose color the graph applied or recorded.
 */
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import { findInstanceAncestor } from '../../../packages/scene-graph/src/instances/index.ts'
import type {
  Variable,
  VariableCollection
} from '../../../packages/scene-graph/src/types.ts'
import {
  applyBoundPaintColor,
  applyBoundPaintColorsIn,
  copiesComponentPaints,
  hasBoundPaints,
  paintColorApplied,
  refreshBoundPaints,
  refreshBoundPaintsIn,
  shownPaintBindings
} from '../../../packages/scene-graph/src/variables/paints.ts'
import { variableBindingOwner } from '../../../packages/scene-graph/src/variables/bindings.ts'
import {
  deletedVariablesOf,
  liveVariables,
  modesDefaultFirst,
  modesInListedOrder
} from '../../../packages/scene-graph/src/variables/index.ts'
import {
  collectionsResolving,
  createBatchVariableResolver,
  getNodeExplicitVariableModeId,
  resolvedVariableModes,
  variableValueInMode,
  type VariableModeFallback
} from '../../../packages/scene-graph/src/variables/resolution.ts'
import { paintBindingTarget } from '../../../packages/scene-graph/src/variables/fields.ts'
import { subtreeNodes } from '../../../packages/scene-graph/src/variables/subtree.ts'
import { canonicalNodeFields, encodeValue } from './types/check.ts'
import { decode, encode } from './core/codec.ts'
import {
  type ExtraOps,
  InvalidOpError,
  type Op,
  optionalNum,
  optionalText,
  runGraphScriptWith,
  text,
  textList
} from './core.ts'
import * as v from 'valibot'
import {
  readTokenSources,
  rekeyTokenSources,
  tokenSourcesPluginData
} from '../../../packages/scene-graph/src/token-sources/document.ts'
import {
  tokenSourcesSchema,
  type TokenSource
} from '../../../packages/scene-graph/src/token-sources/schema.ts'

import {
  evaluateVariableFormula,
  formatVariableFormula,
  formulaTokens,
  inferFormulaType,
  parseVariableFormula,
  variableFormulaReference
} from '../../../packages/scene-graph/src/variables/formula/index.ts'
import { variableFormulaSchema } from '../../../packages/scene-graph/src/variables/formula/schema.ts'
import {
  checkCollection,
  checkNode,
  checkValue,
  checkVariable,
  encodeCollection,
  encodeModes,
  encodeVariable,
  encodeVariableValue,
  isVariableType
} from './variables/check.ts'

function variableType(op: Op) {
  const type = op.type
  if (!isVariableType(type)) throw new InvalidOpError('"type" must be a VariableType')
  return type
}

function fallback(op: Op): VariableModeFallback | undefined {
  const value = op.fallback
  if (value === undefined) return undefined
  if (value !== 'active' && value !== 'default')
    throw new InvalidOpError('"fallback" must be "active" or "default"')
  return value
}

function paintList(op: Op): 'fills' | 'strokes' {
  const list = op.list
  if (list !== 'fills' && list !== 'strokes')
    throw new InvalidOpError('"list" must be "fills" or "strokes"')
  return list
}

/** A variable mutator for `updateVariable`, by name, with its arguments read first. */
function variableMutator(op: Op): (variable: Variable) => void {
  const name = text(op, 'mutator')
  switch (name) {
    case 'rename': {
      const value = text(op, 'name')
      return (variable) => {
        variable.name = value
      }
    }
    case 'setValue': {
      const mode = text(op, 'modeId')
      const value = checkValue(decode(op.value), '(value)')
      return (variable) => {
        variable.valuesByMode[mode] = value
      }
    }
    case 'markDeleted':
      return (variable) => {
        variable.deleted = true
      }
    case 'throws':
      return () => {
        throw new Error('update threw')
      }
    default:
      throw new InvalidOpError(`unknown mutator "${name}"`)
  }
}

function collectionMutator(op: Op): (collection: VariableCollection) => void {
  const name = text(op, 'mutator')
  switch (name) {
    case 'rename': {
      const value = text(op, 'name')
      return (collection) => {
        collection.name = value
      }
    }
    case 'setDefaultModeId': {
      const value = text(op, 'modeId')
      return (collection) => {
        collection.defaultModeId = value
      }
    }
    case 'throws':
      return () => {
        throw new Error('update threw')
      }
    default:
      throw new InvalidOpError(`unknown mutator "${name}"`)
  }
}

function collectionOf(graph: SceneGraph, op: Op): VariableCollection {
  const collection = graph.variableCollections.get(text(op, 'collectionId'))
  if (!collection) throw new InvalidOpError('no such collection')
  return collection
}

function nodeOf(graph: SceneGraph, op: Op) {
  const node = graph.getNode(text(op, 'id'))
  if (!node) throw new InvalidOpError('no such node')
  return node
}

const ids = (items: Iterable<{ id: string }>) => encode([...items].map((item) => item.id))

/** The variable tables as `variablesState` returns them. */
function variablesState(graph: SceneGraph): string {
  const variables = [...graph.variables.values()].map(encodeVariable)
  const collections = [...graph.variableCollections.values()].map(encodeCollection)
  const applied: Array<[string, string[]]> = []
  for (const node of graph.nodes.values()) {
    const fields = Object.keys(node.boundVariables ?? {}).filter(
      (field) => paintBindingTarget(field) !== null && paintColorApplied(node, field)
    )
    if (fields.length > 0) applied.push([node.id, fields])
  }
  return `{"variables":[${variables.join(',')}],"collections":[${collections.join(',')}],"activeMode":${encode([...graph.activeMode])},"applied":${encode(applied)}}`
}

// eslint-disable-next-line complexity -- one case per operation
export const variableOps: ExtraOps = (name, op, run) => {
  const g = run.graph
  switch (name) {
    // Members of SceneGraph
    case 'addVariable':
      g.addVariable(checkVariable(decode(op.variable)))
      return encode(undefined)
    case 'removeVariable':
      g.removeVariable(text(op, 'id'))
      return encode(undefined)
    case 'updateVariable':
      return encode(g.updateVariable(text(op, 'id'), variableMutator(op)))
    case 'updateVariableCollection':
      return encode(g.updateVariableCollection(text(op, 'id'), collectionMutator(op)))
    case 'addCollection':
      g.addCollection(checkCollection(decode(op.collection)))
      return encode(undefined)
    case 'createVariable': {
      const value = op.value === undefined ? undefined : checkValue(decode(op.value), '(value)')
      const variable = g.createVariable(
        text(op, 'name'),
        variableType(op),
        text(op, 'collectionId'),
        value
      )
      return encode(variable.id)
    }
    case 'createCollection':
      return encode(g.createCollection(text(op, 'name')).id)
    case 'createMode':
      return encode(
        g.createMode(text(op, 'collectionId'), text(op, 'name'), optionalText(op, 'sourceModeId'))
      )
    case 'removeCollection':
      g.removeCollection(text(op, 'id'))
      return encode(undefined)
    case 'getActiveModeId':
      return encode(g.getActiveModeId(text(op, 'collectionId')))
    case 'getNodeVariableModeId':
      return encode(g.getNodeVariableModeId(text(op, 'nodeId'), text(op, 'collectionId')))
    case 'setActiveMode':
      g.setActiveMode(text(op, 'collectionId'), text(op, 'modeId'))
      return encode(undefined)
    case 'addMode':
      g.addMode(
        text(op, 'collectionId'),
        text(op, 'modeId'),
        text(op, 'name'),
        optionalText(op, 'sourceMode')
      )
      return encode(undefined)
    case 'removeMode':
      g.removeMode(text(op, 'collectionId'), text(op, 'modeId'))
      return encode(undefined)
    case 'renameMode':
      g.renameMode(text(op, 'collectionId'), text(op, 'modeId'), text(op, 'name'))
      return encode(undefined)
    case 'setDefaultMode':
      g.setDefaultMode(text(op, 'collectionId'), text(op, 'modeId'))
      return encode(undefined)
    case 'resolveVariable': {
      const visited = op.visited === undefined ? undefined : new Set(textList(op, 'visited'))
      return encodeVariableValue(
        g.resolveVariable(text(op, 'variableId'), optionalText(op, 'modeId'), visited)
      )
    }
    case 'resolveColorVariable':
      return encodeVariableValue(g.resolveColorVariable(text(op, 'variableId')))
    case 'resolveNumberVariable':
      return encodeVariableValue(g.resolveNumberVariable(text(op, 'variableId')))
    case 'resolveColorVariableForNode':
      return encodeVariableValue(
        g.resolveColorVariableForNode(text(op, 'nodeId'), text(op, 'variableId'), fallback(op))
      )
    case 'resolveNumberVariableForNode':
      return encodeVariableValue(
        g.resolveNumberVariableForNode(text(op, 'nodeId'), text(op, 'variableId'), fallback(op))
      )
    case 'resolveVariableForNode':
      return encodeVariableValue(
        g.resolveVariableForNode(text(op, 'nodeId'), text(op, 'variableId'), fallback(op))
      )
    case 'resolveStringVariableForNode':
      return encodeVariableValue(
        g.resolveStringVariableForNode(text(op, 'nodeId'), text(op, 'variableId'), fallback(op))
      )
    case 'getVariablesForCollection':
      return ids(g.getVariablesForCollection(text(op, 'collectionId')))
    case 'getVariablesByType':
      return ids(g.getVariablesByType(variableType(op)))
    case 'getLiveVariables':
      return ids(g.getLiveVariables())
    case 'getLiveCollections':
      return ids(g.getLiveCollections())
    case 'bindVariable': {
      const field = text(op, 'field')
      const nodeId = text(op, 'nodeId')
      const variableId = text(op, 'variableId')
      g.bindVariable(nodeId, field, variableId)
      return encode(undefined)
    }
    case 'unbindVariable':
      g.unbindVariable(text(op, 'nodeId'), text(op, 'field'))
      return encode(undefined)
    // Helpers that take the graph
    case 'findInstanceAncestor':
      return encode(findInstanceAncestor(g, text(op, 'id'))?.id)
    case 'variableBindingOwner':
      return encode(variableBindingOwner(g, nodeOf(g, op)).id)
    case 'resolvedVariableModes':
      return encode(resolvedVariableModes(g, text(op, 'id')))
    case 'getNodeExplicitVariableModeId':
      return encode(getNodeExplicitVariableModeId(g, text(op, 'nodeId'), text(op, 'collectionId')))
    case 'collectionsResolving':
      return encode([...collectionsResolving(g, textList(op, 'ids'))])
    case 'variableValueInMode': {
      const variable = g.variables.get(text(op, 'variableId'))
      if (!variable) throw new InvalidOpError('no such variable')
      return encodeVariableValue(variableValueInMode(g, variable, text(op, 'modeId')))
    }
    case 'modesInListedOrder':
      return encodeModes(modesInListedOrder(collectionOf(g, op)))
    case 'modesDefaultFirst':
      return encodeModes(modesDefaultFirst(collectionOf(g, op)))
    case 'liveVariables':
      return ids(liveVariables(g))
    case 'deletedVariablesOf':
      return ids(deletedVariablesOf(g, text(op, 'collectionId')))
    case 'hasBoundPaints':
      return encode(hasBoundPaints(nodeOf(g, op)))
    case 'paintColorApplied':
      return encode(paintColorApplied(nodeOf(g, op), text(op, 'field')))
    case 'copiesComponentPaints':
      return encode(copiesComponentPaints(g, nodeOf(g, op), paintList(op)))
    case 'refreshBoundPaints':
      refreshBoundPaints(g, nodeOf(g, op))
      return encode(undefined)
    case 'applyBoundPaintColor':
      applyBoundPaintColor(g, nodeOf(g, op), text(op, 'field'))
      return encode(undefined)
    case 'applyBoundPaintColorsIn':
      applyBoundPaintColorsIn(g, text(op, 'id'))
      return encode(undefined)
    case 'refreshBoundPaintsIn':
      refreshBoundPaintsIn(g, text(op, 'id'))
      return encode(undefined)
    case 'shownPaintBindings':
      return canonicalNodeFields(shownPaintBindings(g, nodeOf(g, op)))
    case 'batchResolve': {
      const reads = op.reads
      if (!Array.isArray(reads)) throw new InvalidOpError('"reads" must be an array')
      const resolve = createBatchVariableResolver(g)
      return encode(
        reads.map((read) => {
          if (!Array.isArray(read) || read.length !== 2)
            throw new InvalidOpError('a read must be [nodeId, variableId]')
          const [nodeId, variableId] = read
          if (typeof nodeId !== 'string' || typeof variableId !== 'string')
            throw new InvalidOpError('a read must name a node and a variable')
          return resolve(nodeId, variableId)
        })
      )
    }
    case 'subtreeNodes':
      return ids(subtreeNodes(g, textList(op, 'ids')))
    // Formulas
    case 'formulaTokens': {
      const tokens = formulaTokens(text(op, 'source')).map(
        (token) =>
          `{"from":${encode(token.from)},"kind":${encode(token.kind)},"text":${encodeValue(token.text)},"to":${encode(token.to)}}`
      )
      return `[${tokens.join(',')}]`
    }
    case 'parseVariableFormula': {
      const variableId = text(op, 'variableId')
      const modeId = text(op, 'modeId')
      const { value, resolved } = parseVariableFormula(g, variableId, modeId, text(op, 'source'))
      return `{"resolved":${encodeVariableValue(resolved)},"value":${encodeVariableValue(value)}}`
    }
    case 'formatVariableFormula': {
      const value = checkValue(decode(op.value), '(value)')
      const width = optionalNum(op, 'width')
      const display =
        op.display === true ? (id: string) => g.variables.get(id)?.name ?? id : undefined
      return encodeValue(formatVariableFormula(g, value, { width, display }))
    }
    case 'variableFormulaReference':
      return encodeValue(variableFormulaReference(g, text(op, 'id')))
    case 'inferFormulaType': {
      const node = checkNode(decode(op.node), '(node)')
      const typed = op.typed === true
      return encode(
        inferFormulaType(node, typed ? (id) => g.variables.get(id)?.type : undefined)
      )
    }
    case 'evaluateVariableFormula': {
      const node = checkNode(decode(op.node), '(node)')
      return encodeVariableValue(evaluateVariableFormula(node, (id) => g.resolveVariable(id)))
    }
    case 'isVariableFormula':
      return encode(v.is(variableFormulaSchema, decode(op.value)))
    case 'readTokenSources':
      return encode(readTokenSources(g))
    case 'rekeyTokenSources':
      return encode(rekeyTokenSources(g, tokenSourcesArg(op.sources)))
    case 'setTokenSources': {
      const paths = Array.isArray(op.paths) ? (decode(op.paths) as unknown[]) : []
      const sources = tokenSourcesArg(op.sources).map((source, index) => {
        const path = paths[index]
        return path === undefined || path === null ? source : { ...source, path: path as string }
      })
      g.updateNode(g.rootId, { pluginData: tokenSourcesPluginData(g, sources) })
      return encode(undefined)
    }
    case 'variablesState':
      return variablesState(g)
    default:
      return undefined
  }
}

/** Runs `script` with the S1 and S3 operations on a fresh graph; see the file comment. */
export function runVariablesScript(script: string): string {
  return runGraphScriptWith(script, variableOps)
}

/** A script's `sources`: the links `tokenSourcesSchema` reads from it. */
function tokenSourcesArg(value: unknown): TokenSource[] {
  const parsed = v.safeParse(tokenSourcesSchema, decode(value))
  if (!parsed.success) throw new InvalidOpError('"sources" must be an array')
  return parsed.output
}
