/**
 * Parity driver root for slice E4 of the Rust Core engine (`MAP.md` row 2.1): the component
 * actions of the editor (`editor/components/**`, `component-sync.ts`, `variations.ts`,
 * `statuses.ts`, `play/`) on a real headless TS `Editor`, chained after every E1 operation
 * (`editor/ops.ts`). The Rust counterpart is `rust/core-editor-e4-rs` on `rust/shared/core-editor`
 * (`src/e4/`).
 *
 * Component property ids come from `crypto.getRandomValues` in TS (`createComponentPropertyId`):
 * each script runs with that stubbed to a counter (the n-th call fills its bytes with n, big
 * endian), so the `prop:<16 hex>` ids a command mints are `prop:0000000000000001`, ... on both
 * sides.
 *
 * Operations (each named after the editor method it calls; `editor` in front where the name is a
 * `SceneGraph` operation of slice S4 too):
 * - Components: `editorCreateComponent` (`createComponentFromSelection`), `editorCreateComponentSet`
 *   (`createComponentSetFromComponents`), `editorCanCombineAsVariants` (`ids`).
 * - Instances: `editorCreateInstance` (`componentId`, `x`, `y`, `parentId`; returns the id or null),
 *   `editorDetachInstance`, `editorInstanceHasOverrides`, `editorLayerHasOverrides`,
 *   `editorCanOverrideFields`, `editorOverriddenFields` (`id`), `editorResetInstanceOverrides`,
 *   `editorResetLayerOverrides` (`id`), `editorResetLayerOverrideFields` (`id`, `fields`),
 *   `editorCanPushInstanceOverrides`, `editorPushInstanceOverrides` (`id`).
 * - Replace and swap: `editorSwapInstance` (`instanceId`, `componentId`),
 *   `editorReplaceableInstanceLayers` (`ids`), `editorReplaceInstanceLayersWith` (`targetIds`,
 *   `layerIds`), `editorRestoreReplacedInstanceLayer` (`id`).
 * - To frame: `editorCanConvertToFrame`, `editorComponentInstanceCount`,
 *   `editorRequestComponentToFrame`, `editorConvertComponentToFrame` (`id`).
 * - Slots: `editorResetSlot`, `editorClearSlot` (`frameId`), `editorAddInstanceToSlot`
 *   (`frameId`, `componentId`), `editorCreateSlot`, `editorConvertToSlot` (`frameId`),
 *   `editorUpdateSlot` (`ownerId`, `propertyId`, `patch`), `editorRemoveSlot` (`ownerId`,
 *   `propertyId`).
 * - Component sync: `flushComponentSync` brings the instances in line with the component edits
 *   scheduled so far, at that point of the script (TS otherwise does it in a microtask after the
 *   script).
 * - Statuses: `editorStatusWorkflow`, `editorGetShownStatus` (`id`), `editorSetStatus` (`ids`,
 *   `stateId`), `editorSetStatusWorkflow` (`workflow`, `moves`).
 * - Variations: `editorGetVariationSet` (`id`), `editorIsVariationOriginalChanged`,
 *   `editorCanCreateVariations` (`id`), `editorCreateVariations` (`id`, `count`, `labels`),
 *   `editorDuplicateAsVariation`, `editorPickVariation`, `editorDiscardVariations` (`id`).
 * - Play: `playIslandRoots` (`pageId`).
 *
 * Read the result with the E1 readouts and `editorGetNode`.
 */
import type { SceneGraph } from '../../../packages/scene-graph/src/graph.ts'
import type { ComponentPropertyType, SceneNode } from '../../../packages/scene-graph/src/types.ts'
import { playIslandRoots } from '../../../packages/core/src/editor/play/islands.ts'
import { resolvePlayState, type InstanceState } from '../../../packages/core/src/editor/play/states.ts'
import { reapplyInstanceComponentProperties } from '../../../packages/core/src/editor/components/properties.ts'
import type { StatusWorkflow } from '../../../packages/scene-graph/src/statuses/schema.ts'
import type { Behaviour } from '../../../packages/scene-graph/src/behaviours/schema.ts'
import { decode, encode, isRecord } from '../scene-graph/core/codec.ts'
import {
  InvalidOpError,
  nodeFields,
  encodeNode,
  num,
  type Op,
  optionalBool,
  optionalNum,
  optionalText,
  text,
  textList
} from '../scene-graph/core.ts'
import { editorOf, runEditorScriptWith, type SliceOps } from './editor/ops.ts'
import type { Editor } from '../../../packages/core/src/editor/create.ts'

/** The nodes of `ids`, each of which must exist. */
function nodesOf(graph: SceneGraph, ids: string[]): SceneNode[] {
  return ids.map((id) => {
    const node = graph.getNode(id)
    if (!node) throw new InvalidOpError('no such node')
    return node
  })
}

function fieldList(op: Op, key: string): string[] {
  return textList(op, key)
}

/** `{...}` of a decoded object argument. */
function objectArg(op: Op, key: string): Record<string, unknown> {
  const value = decode(op[key])
  if (typeof value !== 'object' || value === null || Array.isArray(value))
    throw new InvalidOpError(`"${key}" must be an object`)
  return value as Record<string, unknown>
}

/** `values` of `findVariantByValues`: an object of string values. */
function stringRecord(op: Op, key: string): Record<string, string> {
  const value = objectArg(op, key)
  const out: Record<string, string> = {}
  for (const [name, item] of Object.entries(value)) {
    if (typeof item !== 'string') throw new InvalidOpError(`"${key}" must hold strings`)
    out[name] = item
  }
  return out
}

/** The layer field a property op names. */
function layerField(op: Parameters<typeof text>[0]): 'TEXT' | 'VISIBLE' | 'INSTANCE_SWAP' {
  const field = text(op, 'field')
  if (field !== 'TEXT' && field !== 'VISIBLE' && field !== 'INSTANCE_SWAP')
    throw new InvalidOpError('"field" is not a layer field a property can drive')
  return field
}

const PROPERTY_TYPES = ['VARIANT', 'TEXT', 'BOOLEAN', 'INSTANCE_SWAP', 'SLOT']

/** The editor state a focus op reports back: the selection, page and viewport place. */
function focusState(editor: Editor): string {
  return `{"selectedIds":${encode([...editor.state.selectedIds])},"currentPageId":${encode(editor.state.currentPageId)},"panX":${encode(editor.state.panX)},"panY":${encode(editor.state.panY)},"zoom":${encode(editor.state.zoom)}}`
}

const e4Ops: SliceOps = (name, op, run) => {
  switch (name) {
    // Components
    case 'editorCreateComponent':
      editorOf(run.graph).editor.createComponentFromSelection()
      return encode(undefined)
    case 'editorCreateComponentSet':
      editorOf(run.graph).editor.createComponentSetFromComponents()
      return encode(undefined)
    case 'editorCanCombineAsVariants': {
      const ids = textList(op, 'ids')
      const nodes = nodesOf(run.graph, ids)
      return encode(editorOf(run.graph).editor.canCombineComponentsAsVariants(nodes))
    }
    // Instances
    case 'editorCreateInstance': {
      const componentId = text(op, 'componentId')
      const x = optionalNum(op, 'x')
      const y = optionalNum(op, 'y')
      const parentId = optionalText(op, 'parentId')
      return encode(
        editorOf(run.graph).editor.createInstanceFromComponent(componentId, x, y, parentId)
      )
    }
    case 'editorDetachInstance':
      editorOf(run.graph).editor.detachInstance()
      return encode(undefined)
    case 'editorInstanceHasOverrides':
      return encode(editorOf(run.graph).editor.instanceHasOverrides(text(op, 'id')))
    case 'editorLayerHasOverrides':
      return encode(editorOf(run.graph).editor.layerHasOverrides(text(op, 'id')))
    case 'editorCanOverrideFields':
      return encode(editorOf(run.graph).editor.canOverrideFields(text(op, 'id')))
    case 'editorOverriddenFields':
      return encode([...editorOf(run.graph).editor.overriddenFields(text(op, 'id'))])
    case 'editorResetInstanceOverrides':
      editorOf(run.graph).editor.resetInstanceOverrides(text(op, 'id'))
      return encode(undefined)
    case 'editorResetLayerOverrides':
      editorOf(run.graph).editor.resetLayerOverrides(text(op, 'id'))
      return encode(undefined)
    case 'editorResetLayerOverrideFields': {
      const id = text(op, 'id')
      const fields = fieldList(op, 'fields')
      editorOf(run.graph).editor.resetLayerOverrideFields(id, fields)
      return encode(undefined)
    }
    case 'editorCanPushInstanceOverrides':
      return encode(editorOf(run.graph).editor.canPushInstanceOverrides(text(op, 'id')))
    case 'editorPushInstanceOverrides':
      return encode(editorOf(run.graph).editor.pushInstanceOverrides(text(op, 'id')))
    // Replace and swap
    case 'editorSwapInstance': {
      const instanceId = text(op, 'instanceId')
      const componentId = text(op, 'componentId')
      return encode(editorOf(run.graph).editor.swapInstance(instanceId, componentId))
    }
    case 'editorReplaceableInstanceLayers':
      return encode(editorOf(run.graph).editor.replaceableInstanceLayers(textList(op, 'ids')))
    case 'editorReplaceInstanceLayersWith': {
      const targetIds = textList(op, 'targetIds')
      const layerIds = textList(op, 'layerIds')
      return encode(editorOf(run.graph).editor.replaceInstanceLayersWith(targetIds, layerIds))
    }
    case 'editorRestoreReplacedInstanceLayer':
      return encode(editorOf(run.graph).editor.restoreReplacedInstanceLayer(text(op, 'id')))
    // To frame
    case 'editorCanConvertToFrame':
      return encode(editorOf(run.graph).editor.canConvertToFrame(text(op, 'id')))
    case 'editorComponentInstanceCount':
      return encode(editorOf(run.graph).editor.componentInstanceCount(text(op, 'id')))
    case 'editorRequestComponentToFrame': {
      const e = editorOf(run.graph)
      e.editor.requestComponentToFrame(text(op, 'id'))
      return encode(undefined)
    }
    case 'editorConvertComponentToFrame':
      return encode(editorOf(run.graph).editor.convertComponentToFrame(text(op, 'id')))
    // Slots
    case 'editorResetSlot':
      editorOf(run.graph).editor.resetSlot(text(op, 'frameId'))
      return encode(undefined)
    case 'editorClearSlot':
      editorOf(run.graph).editor.clearSlot(text(op, 'frameId'))
      return encode(undefined)
    case 'editorAddInstanceToSlot': {
      const frameId = text(op, 'frameId')
      const componentId = text(op, 'componentId')
      return encode(editorOf(run.graph).editor.addInstanceToSlot(frameId, componentId))
    }
    case 'editorCreateSlot':
      return encode(
        editorOf(run.graph).editor.createSlot()
      )
    case 'editorConvertToSlot':
      return encode(editorOf(run.graph).editor.convertToSlot(text(op, 'frameId')))
    case 'editorUpdateSlot': {
      const ownerId = text(op, 'ownerId')
      const propertyId = text(op, 'propertyId')
      const patch = objectArg(op, 'patch')
      // JSON has no undefined, which clears a limit: a script writes null for it.
      const settings = patch.slotSettings
      if (isRecord(settings)) {
        for (const limit of ['minChildren', 'maxChildren']) {
          if (settings[limit] === null) settings[limit] = undefined
        }
      }
      editorOf(run.graph).editor.updateSlot(ownerId, propertyId, patch as never)
      return encode(undefined)
    }
    case 'editorRemoveSlot': {
      const ownerId = text(op, 'ownerId')
      const propertyId = text(op, 'propertyId')
      editorOf(run.graph).editor.removeSlot(ownerId, propertyId)
      return encode(undefined)
    }
    // Component sync
    case 'flushComponentSync':
      editorOf(run.graph).editor.flushComponentSync()
      return encode(undefined)
    // Variants
    case 'editorAddPropertyDefinition': {
      const setId = text(op, 'setId')
      const name = text(op, 'name')
      const type = optionalText(op, 'type')
      if (type !== undefined && !PROPERTY_TYPES.includes(type))
        throw new InvalidOpError('"type" is not a property type')
      return encode(
        editorOf(run.graph).editor.addPropertyDefinition(
          setId,
          name,
          type as ComponentPropertyType | undefined,
          optionalText(op, 'defaultValue')
        )
      )
    }
    case 'editorRemovePropertyDefinition':
      return encode(
        editorOf(run.graph).editor.removePropertyDefinition(
          text(op, 'setId'),
          text(op, 'propertyId')
        )
      )
    case 'editorRenamePropertyDefinition':
      return encode(
        editorOf(run.graph).editor.renamePropertyDefinition(
          text(op, 'setId'),
          text(op, 'propertyId'),
          text(op, 'newName')
        )
      )
    case 'editorReorderPropertyDefinitions':
      return encode(
        editorOf(run.graph).editor.reorderPropertyDefinitions(
          text(op, 'setId'),
          textList(op, 'propertyIds')
        )
      )
    case 'editorRenameVariantValue':
      return encode(
        editorOf(run.graph).editor.renameVariantValue(
          text(op, 'setId'),
          text(op, 'propertyId'),
          text(op, 'previousValue'),
          text(op, 'newValue')
        )
      )
    case 'editorReorderVariantValues':
      return encode(
        editorOf(run.graph).editor.reorderVariantValues(
          text(op, 'setId'),
          text(op, 'propertyId'),
          textList(op, 'values')
        )
      )
    case 'editorSetVariantPropertyValue':
      return encode(
        editorOf(run.graph).editor.setVariantPropertyValue(
          text(op, 'variantId'),
          text(op, 'propertyId'),
          text(op, 'value')
        )
      )
    case 'editorAddVariantValue':
      return encode(
        editorOf(run.graph).editor.addVariantValue(
          text(op, 'setId'),
          text(op, 'propertyId'),
          text(op, 'value')
        )
      )
    case 'editorRemoveVariantValue':
      return encode(
        editorOf(run.graph).editor.removeVariantValue(
          text(op, 'setId'),
          text(op, 'propertyId'),
          text(op, 'value'),
          optionalText(op, 'replacement')
        )
      )
    case 'editorSwitchInstanceVariant':
      return encode(
        editorOf(run.graph).editor.switchInstanceVariant(
          text(op, 'instanceId'),
          text(op, 'propertyName'),
          text(op, 'newValue')
        )
      )
    case 'editorGetVariantOptions':
      return encode(
        editorOf(run.graph).editor.getVariantOptions(text(op, 'setId'), text(op, 'propertyId'))
      )
    case 'editorFindVariantByValues': {
      const setId = text(op, 'setId')
      const values = stringRecord(op, 'values')
      const node = editorOf(run.graph).editor.findVariantByValues(setId, values)
      return node ? encodeNode(node) : encode(undefined)
    }
    case 'editorSetInstanceComponentProperty':
      editorOf(run.graph).editor.setInstanceComponentProperty(
        text(op, 'instanceId'),
        text(op, 'propertyId'),
        text(op, 'value')
      )
      return encode(undefined)
    case 'editorReapplyInstanceComponentProperties':
      reapplyInstanceComponentProperties(editorOf(run.graph).editor, text(op, 'id'))
      return encode(undefined)
    case 'editorEnabledLibraryBindings':
      return encode([...editorOf(run.graph).editor.graph.enabledLibraries.values()])
    case 'editorEnabledLibrary':
      return encode(
        editorOf(run.graph).editor.graph.enabledLibraries.get(text(op, 'libraryId'))
      )
    case 'editorSetEnabledLibrary': {
      const editor = editorOf(run.graph).editor
      const libraryId = text(op, 'libraryId')
      const revisionId = text(op, 'revisionId')
      const enabled = optionalBool(op, 'enabled')
      if (enabled === undefined) throw new InvalidOpError('"enabled" must be a boolean')
      editor.updateEnabledLibraries((bindings) =>
        bindings.set(libraryId, { libraryId, revisionId, enabled })
      )
      return encode(undefined)
    }
    case 'editorDeleteEnabledLibrary': {
      const libraryId = text(op, 'libraryId')
      editorOf(run.graph).editor.updateEnabledLibraries((bindings) => {
        bindings.delete(libraryId)
      })
      return encode(undefined)
    }
    case 'editorPushUndoEntry': {
      const r = editorOf(run.graph)
      const graph = run.graph
      const id = text(op, 'id')
      const label = text(op, 'label')
      const x = num(op, 'x')
      const node = graph.getNode(id)
      if (!node) throw new InvalidOpError('no such node')
      const previousX = node.x
      graph.updateNode(id, { x })
      r.editor.pushUndoEntry({
        label,
        forward: () => {
          graph.updateNode(id, { x })
        },
        inverse: () => {
          graph.updateNode(id, { x: previousX })
        }
      })
      return encode(undefined)
    }
    case 'editorGetInstanceComponentPropertyValue': {
      const editor = editorOf(run.graph).editor
      const definition = editor
        .getInstanceComponentPropertyDefinitions(text(op, 'instanceId'))
        .find((item) => item.id === text(op, 'propertyId'))
      return encode(
        definition
          ? editor.getInstanceComponentPropertyValue(text(op, 'instanceId'), definition)
          : undefined
      )
    }
    case 'editorGetVariationSet': {
      const view = editorOf(run.graph).editor.getVariationSet(text(op, 'nodeId'))
      return encode(
        view
          ? {
              sectionId: view.section.id,
              originalId: view.original?.id ?? null,
              versionIds: view.versions.map((version) => version.id),
              versionId: view.version?.id ?? null,
              pickProblem: view.pickProblem
            }
          : null
      )
    }
    case 'editorIsVariationOriginalChanged':
      return encode(editorOf(run.graph).editor.isVariationOriginalChanged(text(op, 'nodeId')))
    case 'editorCanCreateVariations':
      return encode(editorOf(run.graph).editor.canCreateVariations(text(op, 'nodeId')))
    case 'editorCreateVariations':
    case 'editorDuplicateAsVariation': {
      const editor = editorOf(run.graph).editor
      const created =
        op.op === 'editorCreateVariations'
          ? editor.createVariations(text(op, 'nodeId'), {
              count: optionalNum(op, 'count') ?? Number.NaN,
              labels: textList(op, 'labels')
            })
          : editor.duplicateAsVariation(text(op, 'nodeId'))
      return encode({
        sectionId: created.sectionId,
        originalId: created.originalId,
        versionIds: created.versions.map((version) => version.id)
      })
    }
    case 'editorPickVariation':
      return encode(editorOf(run.graph).editor.pickVariation(text(op, 'versionId')))
    case 'editorDiscardVariations':
      return encode(editorOf(run.graph).editor.discardVariations(text(op, 'nodeId')))
    case 'editorGetComponentPropertyAuthoring': {
      const context = editorOf(run.graph).editor.getComponentPropertyAuthoring(text(op, 'nodeId'))
      return encode(
        context
          ? {
              nodeId: context.node.id,
              componentId: context.component.id,
              ownerId: context.owner.id,
              ownerIds: context.owners.map((owner) => owner.id),
              fields: context.fields,
              editable: context.editable
            }
          : null
      )
    }
    case 'editorGetComponentPropertyBindings':
      return encode(
        editorOf(run.graph).editor.getComponentPropertyBindings(
          text(op, 'ownerId'),
          text(op, 'propertyId')
        )
      )
    case 'editorGetExposableInstances':
      return encode(
        editorOf(run.graph)
          .editor.getExposableInstances(text(op, 'componentId'))
          .map((node) => node.id)
      )
    case 'editorCreateComponentProperty': {
      const type = text(op, 'type')
      if (!PROPERTY_TYPES.includes(type)) throw new InvalidOpError('"type" is not a property type')
      return encode(
        editorOf(run.graph).editor.createComponentProperty(
          text(op, 'ownerId'),
          text(op, 'name'),
          type as ComponentPropertyType,
          text(op, 'defaultValue')
        )
      )
    }
    case 'editorExposeComponentProperty':
      return encode(
        editorOf(run.graph).editor.exposeComponentProperty(
          text(op, 'nodeId'),
          layerField(op),
          text(op, 'name')
        )
      )
    case 'editorBindComponentProperty':
      return encode(
        editorOf(run.graph).editor.bindComponentProperty(
          text(op, 'nodeId'),
          layerField(op),
          optionalText(op, 'propertyId') ?? null
        )
      )
    case 'editorRenameComponentProperty':
      return encode(
        editorOf(run.graph).editor.renameComponentProperty(
          text(op, 'ownerId'),
          text(op, 'propertyId'),
          text(op, 'name')
        )
      )
    case 'editorSetComponentPropertyDefault':
      return encode(
        editorOf(run.graph).editor.setComponentPropertyDefault(
          text(op, 'ownerId'),
          text(op, 'propertyId'),
          text(op, 'value')
        )
      )
    case 'editorDeleteComponentProperty':
      return encode(
        editorOf(run.graph).editor.deleteComponentProperty(
          text(op, 'ownerId'),
          text(op, 'propertyId')
        )
      )
    case 'editorMoveComponentProperty':
      return encode(
        editorOf(run.graph).editor.moveComponentProperty(
          text(op, 'ownerId'),
          text(op, 'propertyId'),
          optionalNum(op, 'index') ?? Number.NaN
        )
      )
    case 'editorSetInstanceExposed':
      return encode(
        editorOf(run.graph).editor.setInstanceExposed(
          text(op, 'nodeId'),
          optionalBool(op, 'exposed') ?? false
        )
      )
    case 'editorAddBehaviourText':
      return encode(
        editorOf(run.graph).editor.addBehaviourText(
          text(op, 'ownerId'),
          text(op, 'valueId'),
          text(op, 'name')
        )
      )
    case 'editorAddBehaviourVariant':
      return encode(
        editorOf(run.graph).editor.addBehaviourVariant(
          text(op, 'ownerId'),
          text(op, 'valueId'),
          text(op, 'name')
        )
      )
    case 'editorAddBehaviourPart':
      return encode(
        editorOf(run.graph).editor.addBehaviourPart(
          text(op, 'ownerId'),
          text(op, 'partId'),
          text(op, 'name')
        )
      )
    case 'editorAddBehaviourStates':
      return encode(editorOf(run.graph).editor.addBehaviourStates(text(op, 'ownerId')))
    case 'editorAddVariant':
      return encode(editorOf(run.graph).editor.addVariant(text(op, 'nodeId')))
    case 'editorDuplicateVariant':
      return encode(editorOf(run.graph).editor.duplicateVariant(text(op, 'variantId')))
    case 'editorRemoveVariant':
      return encode(editorOf(run.graph).editor.removeVariant(text(op, 'variantId')))
    // Statuses
    case 'editorStatusWorkflow':
      return encode(editorOf(run.graph).editor.statusWorkflow())
    case 'editorGetShownStatus':
      return encode(editorOf(run.graph).editor.getShownStatus(text(op, 'id')))
    case 'editorSetStatus':
      return encode(
        editorOf(run.graph).editor.setStatus(textList(op, 'ids'), optionalText(op, 'stateId') ?? null)
      )
    case 'editorSetStatusWorkflow': {
      const workflow = objectArg(op, 'workflow') as unknown as StatusWorkflow
      const moves = op.moves === undefined || op.moves === null ? {} : objectArg(op, 'moves')
      editorOf(run.graph).editor.setStatusWorkflow(
        workflow,
        moves as Record<string, string | null>
      )
      return encode(undefined)
    }
    // Behaviours
    case 'editorSetBehaviour': {
      const ownerId = text(op, 'ownerId')
      const behaviour =
        op.behaviour === undefined || op.behaviour === null ? null : objectArg(op, 'behaviour')
      editorOf(run.graph).editor.setBehaviour(ownerId, behaviour as unknown as Behaviour | null)
      return encode(undefined)
    }
    // Focus (`components/focus.ts`): same-page calls finish synchronously, so the driver reads the
    // state right after; a component on another page is not recorded.
    case 'editorFocusComponent': {
      const editor = editorOf(run.graph).editor
      void editor.focusComponent(text(op, 'id'))
      return focusState(editor)
    }
    case 'editorGoToMainComponent': {
      const editor = editorOf(run.graph).editor
      void editor.goToMainComponent()
      return focusState(editor)
    }
    // Play
    case 'playIslandRoots':
      return encode(playIslandRoots(run.graph, text(op, 'pageId')))
    case 'resolvePlayState': {
      const states = new Map(
        Object.entries((op.states ?? {}) as Record<string, InstanceState>)
      )
      const graph = resolvePlayState(run.graph, text(op, 'rootId'), states)
      const nodes = [...graph.getAllNodes()].sort((a, b) =>
        a.id < b.id ? -1 : a.id > b.id ? 1 : 0
      )
      return `[${nodes.map((node) => encodeNode(node)).join(',')}]`
    }
    default:
      return undefined
  }
}

/** `crypto.getRandomValues` as a counter: the n-th call fills its bytes with n, big endian. */
function withCountedRandomValues<T>(run: () => T): T {
  const original = Object.getOwnPropertyDescriptor(globalThis.crypto, 'getRandomValues')
  let count = 0
  const counted = <A extends ArrayBufferView>(array: A): A => {
    count += 1
    const bytes = new Uint8Array(array.buffer, array.byteOffset, array.byteLength)
    bytes.fill(0)
    for (let i = 0, rest = count; i < bytes.length && rest > 0; i++, rest = Math.floor(rest / 256))
      bytes[bytes.length - 1 - i] = rest % 256
    return array
  }
  Object.defineProperty(globalThis.crypto, 'getRandomValues', {
    value: counted,
    configurable: true,
    writable: true
  })
  try {
    return run()
  } finally {
    if (original) Object.defineProperty(globalThis.crypto, 'getRandomValues', original)
    else Reflect.deleteProperty(globalThis.crypto, 'getRandomValues')
  }
}

export function runEditorE4Script(script: string): string {
  // `createComponentPropertyId` counts per script under the ids hook (`parity/ids/load.mjs`),
  // like the E3, E9, E10 and E11 drivers: start it again so both sides mint the same ids.
  const reset: unknown = Reflect.get(globalThis, Symbol.for('pairdraw.ids.reset'))
  if (typeof reset === 'function') reset(4)
  return withCountedRandomValues(() => runEditorScriptWith(script, e4Ops))
}

void num
void optionalBool
void nodeFields
