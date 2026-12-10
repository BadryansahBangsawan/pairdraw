/**
 * Slice S6 operations of the S4 driver (`instances.ts`): sets of variations (`variations/`) and
 * the scaling members that read instances (`scaling/tree.ts`, whose `componentScale` follows an
 * instance ancestor). A view of a set is `[sectionId, set as JSON text, originalId or null,
 * versionIds]`.
 */
import type { SceneGraph } from '../../../../packages/scene-graph/src/graph.ts'
import {
  rescaleNodeTree,
  rescaleNodeTreeChanges,
  rescaleSubtree
} from '../../../../packages/scene-graph/src/scaling/tree.ts'
import type { SceneNode } from '../../../../packages/scene-graph/src/types.ts'
import {
  applyVariation,
  copyVersion,
  discardVariations,
  matchLayers,
  originalChangedSince,
  readVariationSet,
  standsIn,
  type VariationSetView,
  variationFingerprint,
  variationPickProblem,
  variationSetForOriginal,
  variationSetOf,
  variationSetsOnPage,
  variationToPick,
  versionOf,
  withStandIn,
  withVariationSet
} from '../../../../packages/scene-graph/src/variations/index.ts'
import { encode } from '../core/codec.ts'
import {
  type ExtraOps,
  InvalidOpError,
  nodeFields,
  num,
  type Op,
  optionalText,
  refuseCloneIntoOwnSubtree,
  text
} from '../core.ts'
import { canonicalNodeFields } from '../types/check.ts'

function nodeOf(graph: SceneGraph, op: Op, key = 'id'): SceneNode {
  const node = graph.getNode(text(op, key))
  if (!node) throw new InvalidOpError('no such node')
  return node
}

function viewList(view: VariationSetView | null): string {
  if (!view) return 'null'
  return `[${encode(view.section.id)},${encode(JSON.stringify(view.set))},${encode(view.original?.id ?? null)},${encode(view.versions.map((node) => node.id))}]`
}

/** The set holding `setOf`, which the op must name. */
function setOf(graph: SceneGraph, op: Op): VariationSetView {
  const view = variationSetOf(graph, text(op, 'setOf'))
  if (!view) throw new InvalidOpError('no such set')
  return view
}

/** The S6 operations; `undefined` for any other name. */
export const variationOps: ExtraOps = (name, op, run) => {
  const g = run.graph
  switch (name) {
    case 'copyVersion': {
      const sourceId = text(op, 'sourceId')
      const parent = text(op, 'parent')
      const overrides = nodeFields(op, 'overrides')
      refuseCloneIntoOwnSubtree(g, sourceId, parent)
      const copy = copyVersion(g, sourceId, parent, overrides)
      return encode(copy?.id ?? null)
    }
    case 'matchLayers':
      return encode([...matchLayers(g, text(op, 'originalId'), text(op, 'versionId'))])
    case 'standsIn':
      return encode(standsIn(nodeOf(g, op), nodeOf(g, op, 'originalId')))
    case 'readVariationSet': {
      const set = readVariationSet(nodeOf(g, op))
      return encode(set && JSON.stringify(set))
    }
    case 'withVariationSet': {
      // `originalId` absent clears the mark.
      const originalId = optionalText(op, 'originalId')
      const fingerprint = optionalText(op, 'originalFingerprint')
      const set =
        originalId === undefined
          ? null
          : { version: 1 as const, originalId, ...(fingerprint === undefined ? {} : { originalFingerprint: fingerprint }) }
      return canonicalNodeFields({ pluginData: withVariationSet(nodeOf(g, op), set) })
    }
    case 'withStandIn':
      return canonicalNodeFields({ pluginData: withStandIn(nodeOf(g, op), optionalText(op, 'mainId') ?? null) })
    case 'variationSetOf':
      return viewList(variationSetOf(g, text(op, 'id')))
    case 'versionOf':
      return encode(versionOf(g, setOf(g, op), text(op, 'id'))?.id ?? null)
    case 'variationSetsOnPage':
      return `[${variationSetsOnPage(g, text(op, 'pageId')).map(viewList).join(',')}]`
    case 'variationSetForOriginal':
      return viewList(variationSetForOriginal(g, text(op, 'originalId')))
    case 'variationFingerprint':
      return encode(variationFingerprint(g, text(op, 'id')))
    case 'originalChangedSince':
      return encode(originalChangedSince(g, setOf(g, op)))
    case 'variationPickProblem':
      return encode(variationPickProblem(g, setOf(g, op), text(op, 'versionId')))
    case 'variationToPick': {
      const { view, version, problem } = variationToPick(g, text(op, 'id'))
      return encode([view.section.id, version.id, problem])
    }
    case 'applyVariation':
      return encode(applyVariation(g, text(op, 'id')).originalId)
    case 'discardVariations':
      return encode(discardVariations(g, text(op, 'id')).originalId)
    // scaling/ on layers inside instances
    case 'rescaleNodeTree':
      rescaleNodeTree(g, text(op, 'rootId'), num(op, 'scale'))
      return encode(undefined)
    case 'rescaleNodeTreeChanges': {
      const root = nodeOf(g, op)
      const changes = rescaleNodeTreeChanges(g, rescaleSubtree(g, root), root.id, num(op, 'scale'))
      return `[${[...changes].map(([id, fields]) => `[${encode(id)},${canonicalNodeFields(fields)}]`).join(',')}]`
    }
    default:
      return undefined
  }
}
