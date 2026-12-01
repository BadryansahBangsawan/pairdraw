import { computed, shallowRef } from 'vue'

import { canMakeBooleanSourceNode, layersToOutline } from '@pairdraw/core/canvas'
import { groupPlacementRefusal, nodeMovementRefusal } from '@pairdraw/scene-graph/slots'

import { useEditorEvent } from '#vue/editor/events/use'
import { useSelectionState } from '#vue/editor/selection-state/use'
import { useSceneComputed } from '#vue/internal/scene-computed/use'

/**
 * Returns reactive booleans describing which selection-dependent actions are
 * currently available.
 *
 * This is useful for menus, toolbars, shortcuts, and action buttons that need
 * command-friendly capability checks.
 */
export function useSelectionCapabilities() {
  const selection = useSelectionState()
  const { editor, selectedIds, selectedNode, selectedCount, hasSelection } = selection
  // A change counter, not the undo manager itself: an editor that follows the active document
  // must answer for the document that is active now.
  const historyVersion = shallowRef(0)
  useEditorEvent('history:changed', () => {
    historyVersion.value++
  })

  const selectedNodesCanFlatten = useSceneComputed(() => {
    const nodes = editor.getSelectedNodes()
    return nodes.length > 0 && nodes.every((node) => canMakeBooleanSourceNode(node, editor.graph))
  })

  /**
   * Why a structure command on this selection would hit the instance guard, or null. The same
   * pure refusal the commands' actions throw keeps menus and shortcuts greyed out instead of
   * offering a click that cannot do anything.
   */
  const structureRefusal = useSceneComputed(() => {
    const ids = [...editor.state.selectedIds]
    const nodes = ids
      .map((id) => editor.graph.getNode(id))
      .filter((node): node is NonNullable<typeof node> => node !== undefined)
    const first = nodes[0]
    if (nodes.length === 0) return null
    if (!first.parentId) return null
    if (nodes.some((node) => node.parentId !== first.parentId)) {
      // Mixed parents: every member must be movable out of its own parent, not just the first.
      for (const node of nodes) {
        const refusal = nodeMovementRefusal(editor.graph, node.id, 'command')
        if (refusal) return refusal
      }
      return null
    }
    return groupPlacementRefusal(editor.graph, first.parentId, ids, 'command')
  })
  const canEditStructure = computed(() => structureRefusal.value === null)

  return {
    selectedIds,
    canEditStructure,
    selectedNode,
    canCopy: computed(() => hasSelection.value),
    canCut: computed(() => hasSelection.value),
    canPaste: computed(() => true),
    canDelete: computed(() => hasSelection.value),
    canDuplicate: computed(() => hasSelection.value && canEditStructure.value),
    canExportSelection: computed(() => hasSelection.value),
    canGroup: computed(() => selectedCount.value >= 2 && canEditStructure.value),
    canFrameSelection: computed(() => hasSelection.value && canEditStructure.value),
    canUngroup: computed(() => selection.isGroup.value && canEditStructure.value),
    canCreateComponent: computed(() => hasSelection.value && canEditStructure.value),
    canCreateComponentSet: selection.canCreateComponentSet,
    canDetachInstance: computed(() => selection.isInstance.value),
    canDetachIcon: computed(() => selection.isIcon.value),
    canWrapInAutoLayout: computed(() => hasSelection.value && canEditStructure.value),
    canToggleMask: computed(() => hasSelection.value && canEditStructure.value),
    canBringToFront: computed(() => hasSelection.value),
    canSendToBack: computed(() => hasSelection.value),
    canToggleVisibility: computed(() => hasSelection.value),
    canToggleLock: computed(() => hasSelection.value),
    canFlip: computed(() => hasSelection.value),
    canDistribute: useSceneComputed(() => editor.canDistributeNodes([...editor.state.selectedIds])),
    canArrange: useSceneComputed(() => editor.canArrangeNodes([...editor.state.selectedIds])),
    canAutoArrange: useSceneComputed(() =>
      editor.canAutoArrangeNodes([...editor.state.selectedIds])
    ),
    canBooleanOperation: computed(
      () =>
        ((selectedCount.value === 1 && selectedNode.value?.type === 'BOOLEAN_OPERATION') ||
          (selectedCount.value >= 2 && selectedNodesCanFlatten.value)) &&
        canEditStructure.value
    ),
    canFlatten: computed(() => selectedNodesCanFlatten.value && canEditStructure.value),
    canOutlineText: useSceneComputed(() => {
      const nodes = editor.getSelectedNodes()
      return (
        canEditStructure.value &&
        nodes.length > 0 &&
        nodes.every((node) => node.type === 'TEXT' && canMakeBooleanSourceNode(node, editor.graph))
      )
    }),
    canOutlineStroke: useSceneComputed(
      () =>
        canEditStructure.value &&
        layersToOutline(editor.getSelectedNodes(), editor.graph).length > 0
    ),
    canCropImage: useSceneComputed(
      () =>
        editor.state.selectedIds.size === 1 && editor.canEditImage([...editor.state.selectedIds][0])
    ),
    canGoToMainComponent: computed(() => selection.isInstance.value),
    // Figma leaves Reset all changes for an instance that holds an edit of its own.
    canResetInstanceOverrides: useSceneComputed(() => {
      const node = selectedNode.value
      return node?.type === 'INSTANCE' && editor.instanceHasOverrides(node.id)
    }),
    // A layer inside an instance can go back to its component without the instance's other changes.
    canResetLayerOverrides: useSceneComputed(() => {
      const node = selectedNode.value
      return !!node && node.type !== 'INSTANCE' && editor.layerHasOverrides(node.id)
    }),
    // A library's main component is read-only, so its instances cannot push changes to it.
    canPushInstanceOverrides: useSceneComputed(() => {
      const node = selectedNode.value
      return node?.type === 'INSTANCE' && editor.canPushInstanceOverrides(node.id)
    }),
    canCreateInstance: computed(() => selectedNode.value?.type === 'COMPONENT'),
    canConvertToFrame: selection.canConvertToFrame,
    canCreateSlot: selection.canCreateSlot,
    canCreateVariations: selection.canCreateVariations,
    canMoveToPage: useSceneComputed(() => hasSelection.value && editor.graph.getPages().length > 1),
    canSetOpacity: computed(() => hasSelection.value),
    canSelectAll: useSceneComputed(
      () => editor.graph.getChildren(editor.state.currentPageId).length > 0
    ),
    // In vector edit mode, undo/redo route to the session-local history —
    // keep the commands enabled so the shortcut reaches them.
    canUndo: useSceneComputed(
      () => historyVersion.value >= 0 && (editor.state.nodeEditState != null || editor.undo.canUndo)
    ),
    canRedo: useSceneComputed(
      () => historyVersion.value >= 0 && (editor.state.nodeEditState != null || editor.undo.canRedo)
    ),
    canZoomToSelection: computed(() => hasSelection.value)
  }
}
