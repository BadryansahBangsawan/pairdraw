import { computed } from 'vue'

import { takesOwnSize } from '@pairdraw/scene-graph/instances'

import {
  createGridTrackActions,
  createLayoutActions,
  createLayoutSelectionState,
  createPaddingActions,
  createTrackSizingOptions,
  trackLabel
} from '#vue/controls/layout/helpers'
import { useEditor } from '#vue/editor/context'
import { useI18n } from '#vue/i18n'

/**
 * Returns layout-related state and actions for the current selection.
 *
 * Use this composable to build auto-layout and grid panels that need sizing,
 * padding, alignment, and track editing behavior.
 */
export function useLayout() {
  const editor = useEditor()
  const { panels } = useI18n()

  const {
    node,
    layoutDirection,
    gapAuto,
    alignGrid,
    isInAutoLayout,
    isGrid,
    isGridChild,
    isFlex,
    widthSizing,
    heightSizing,
    widthSizingOptions,
    heightSizingOptions,
    aspectRatioLocked,
    aspectRatioLockable
  } = createLayoutSelectionState(editor, panels)

  const {
    showIndividualPadding,
    hasUniformPadding,
    hasSymmetricPadding,
    setHorizontalPadding,
    commitHorizontalPadding,
    setVerticalPadding,
    commitVerticalPadding,
    toggleIndividualPadding,
    cancelPaddingPreview
  } = createPaddingActions(editor, node)

  const layoutActions = createLayoutActions({ editor, node })

  const { updateGridTrack, addTrack, removeTrack } = createGridTrackActions(editor, node)

  /** Whether more than one layer is selected, so the panel edits all of them. */
  const isMulti = computed(() => editor.state.selectedIds.size > 1)

  /** Whether Figma lets the selected layer take a size of its own; see `takesOwnSize`. */
  const resizes = computed(() => (node.value ? takesOwnSize(editor.graph, node.value) : false))

  return {
    editor,
    node,
    isMulti,
    resizes,
    layoutDirection,
    gapAuto,
    isInAutoLayout,
    isGrid,
    isGridChild,
    isFlex,
    widthSizing,
    heightSizing,
    widthSizingOptions,
    heightSizingOptions,
    aspectRatioLocked,
    aspectRatioLockable,
    alignGrid,
    showIndividualPadding,
    hasUniformPadding,
    hasSymmetricPadding,
    trackSizingOptions: createTrackSizingOptions(panels.value),
    cancelPreview: () => {
      cancelPaddingPreview()
      layoutActions.cancelPreview()
    },
    updateProp: layoutActions.updateProp,
    updateSizeLimit: layoutActions.updateSizeLimit,
    setSizeLimitToCurrent: layoutActions.setSizeLimitToCurrent,
    commitSizeLimit: layoutActions.commitSizeLimit,
    addSizeLimit: layoutActions.addSizeLimit,
    removeSizeLimit: layoutActions.removeSizeLimit,
    commitProp: layoutActions.commitProp,
    setAxisSizing: layoutActions.setAxisSizing,
    updateAxisSize: layoutActions.updateAxisSize,
    commitAxisSize: layoutActions.commitAxisSize,
    toggleAspectRatioLock: layoutActions.toggleAspectRatioLock,
    setHorizontalPadding,
    commitHorizontalPadding,
    setVerticalPadding,
    commitVerticalPadding,
    setAlignment: layoutActions.setAlignment,
    setGapAuto: layoutActions.setGapAuto,
    setLayoutDirection: layoutActions.setLayoutDirection,
    updateGridTrack,
    addTrack,
    removeTrack,
    trackLabel,
    toggleIndividualPadding
  }
}
