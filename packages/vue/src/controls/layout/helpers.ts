import { computed, ref } from 'vue'
import type { ComputedRef } from 'vue'

import type { Editor } from '@pairdraw/core'
import type {
  GridTrack,
  LayoutAlign,
  LayoutCounterAlign,
  LayoutSizing,
  NumericNodeProperty,
  SceneGraph,
  SceneNode
} from '@pairdraw/scene-graph'
import {
  aspectRatioLockEditable,
  enforcedAspectRatio,
  layoutSizing,
  layoutSizingOptions,
  layoutSizingUpdates,
  lockedAspectRatioTarget,
  sizeKeepingAspectRatio,
  type LayoutSizingAxis
} from '@pairdraw/scene-graph/layout'
import {
  collectResizeDescendants,
  computeConstrainedResizeChanges,
  type ResizeSnapshot
} from '@pairdraw/scene-graph/resize'

import { useNodePreview } from '#vue/controls/node-preview/use'
import { useSelectedNodeState } from '#vue/editor/selection-state/nodes'
import type { useI18n } from '#vue/i18n'

type AlignCell = { primary: LayoutAlign; counter: LayoutCounterAlign }

type GridTrackProp = 'gridTemplateColumns' | 'gridTemplateRows'

type LayoutPanelStrings = {
  sizingFixed: string
  sizingHug: string
  sizingFill: string
}

export type LayoutAxis = 'width' | 'height'
export type SizeLimitProp = 'minWidth' | 'maxWidth' | 'minHeight' | 'maxHeight'

type ValueRef<T> = { readonly value: T }

const ALIGN_HORIZONTAL: AlignCell[] = [
  { primary: 'MIN', counter: 'MIN' },
  { primary: 'CENTER', counter: 'MIN' },
  { primary: 'MAX', counter: 'MIN' },
  { primary: 'MIN', counter: 'CENTER' },
  { primary: 'CENTER', counter: 'CENTER' },
  { primary: 'MAX', counter: 'CENTER' },
  { primary: 'MIN', counter: 'MAX' },
  { primary: 'CENTER', counter: 'MAX' },
  { primary: 'MAX', counter: 'MAX' }
]

const ALIGN_VERTICAL: AlignCell[] = [
  { primary: 'MIN', counter: 'MIN' },
  { primary: 'MIN', counter: 'CENTER' },
  { primary: 'MIN', counter: 'MAX' },
  { primary: 'CENTER', counter: 'MIN' },
  { primary: 'CENTER', counter: 'CENTER' },
  { primary: 'CENTER', counter: 'MAX' },
  { primary: 'MAX', counter: 'MIN' },
  { primary: 'MAX', counter: 'CENTER' },
  { primary: 'MAX', counter: 'MAX' }
]

export function createLayoutSelectionState(
  editor: Editor,
  panels: ReturnType<typeof useI18n>['panels']
) {
  const { node } = useSelectedNodeState(editor)
  const layoutDirection = computed<SceneNode['layoutDirection']>(
    () => node.value?.layoutDirection ?? 'AUTO'
  )
  const sizingState = createLayoutSizingState(editor, node, panels)
  const gapAuto = computed(() => node.value?.primaryAxisAlign === 'SPACE_BETWEEN')
  const alignGrid = computed(() =>
    node.value?.layoutMode === 'VERTICAL' ? ALIGN_VERTICAL : ALIGN_HORIZONTAL
  )

  return { node, layoutDirection, gapAuto, alignGrid, ...sizingState }
}

export function createTrackSizingOptions(panels: ReturnType<typeof useI18n>['panels']['value']) {
  return [
    { value: 'FR' as const, label: panels.sizingFillFr },
    { value: 'FIXED' as const, label: panels.sizingFixedPx },
    { value: 'AUTO' as const, label: panels.auto }
  ]
}

export function trackLabel(track: GridTrack): string {
  if (track.sizing === 'FR') return `${track.value}fr`
  if (track.sizing === 'FIXED') return `${track.value}px`
  return 'Auto'
}

export function createGridTrackActions(editor: Editor, node: ComputedRef<SceneNode | null>) {
  function updateGridTrack(prop: GridTrackProp, index: number, updates: Partial<GridTrack>) {
    if (!node.value) return
    const tracks = [...node.value[prop]]
    tracks[index] = { ...tracks[index], ...updates }
    editor.updateNodeWithUndo(node.value.id, { [prop]: tracks }, 'Change grid track')
  }

  function addTrack(prop: GridTrackProp) {
    if (!node.value) return
    editor.updateNodeWithUndo(
      node.value.id,
      { [prop]: [...node.value[prop], { sizing: 'FR' as const, value: 1 }] },
      'Add grid track'
    )
  }

  function removeTrack(prop: GridTrackProp, index: number) {
    if (!node.value) return
    editor.removeGridTrack(node.value.id, prop, index)
  }

  return { updateGridTrack, addTrack, removeTrack }
}

export function createPaddingActions(editor: Editor, node: ComputedRef<SceneNode | null>) {
  const showIndividualPadding = ref(false)
  const preview = useNodePreview(editor)

  const hasUniformPadding = computed(() => {
    const n = node.value
    if (!n) return true
    return (
      n.paddingTop === n.paddingRight &&
      n.paddingRight === n.paddingBottom &&
      n.paddingBottom === n.paddingLeft
    )
  })

  const hasSymmetricPadding = computed(() => {
    const n = node.value
    if (!n) return true
    return n.paddingLeft === n.paddingRight && n.paddingTop === n.paddingBottom
  })

  function setHorizontalPadding(v: number) {
    if (!node.value) return
    preview.update(
      [node.value.id],
      { paddingLeft: v, paddingRight: v },
      'Change horizontal padding'
    )
  }

  function commitHorizontalPadding(_value: number, _previous: number) {
    preview.commit()
  }

  function setVerticalPadding(v: number) {
    if (!node.value) return
    preview.update([node.value.id], { paddingTop: v, paddingBottom: v }, 'Change vertical padding')
  }

  function commitVerticalPadding(_value: number, _previous: number) {
    preview.commit()
  }

  function toggleIndividualPadding() {
    showIndividualPadding.value = !showIndividualPadding.value
  }

  return {
    cancelPaddingPreview: preview.cancel,
    showIndividualPadding,
    hasUniformPadding,
    hasSymmetricPadding,
    setHorizontalPadding,
    commitHorizontalPadding,
    setVerticalPadding,
    commitVerticalPadding,
    toggleIndividualPadding
  }
}

function sizingAxis(axis: LayoutAxis): LayoutSizingAxis {
  return axis === 'width' ? 'HORIZONTAL' : 'VERTICAL'
}

export function axisSizingPatchForNode(
  graph: SceneGraph,
  node: SceneNode,
  axis: LayoutAxis,
  sizing: LayoutSizing
): Partial<SceneNode> {
  return layoutSizingUpdates(graph, node, sizingAxis(axis), sizing)
}

export function createLayoutActions({
  editor,
  node
}: {
  editor: Editor
  node: ComputedRef<SceneNode | null>
}) {
  const preview = useNodePreview(editor)

  function updateProp(key: NumericNodeProperty, value: number) {
    if (node.value) preview.update([node.value.id], { [key]: value }, `Change ${key}`)
  }

  function updateSizeLimit(prop: SizeLimitProp, value: number) {
    if (!node.value) return
    preview.update([node.value.id], { [prop]: value }, `Change ${prop}`)
  }

  /**
   * The layers a size-limit action applies to: every selected layer, so a panel edit keeps the
   * selection wide behaviour, each limit taken from that layer's own size.
   */
  function sizeLimitTargets(): SceneNode[] {
    const selected = editor.getSelectedNodes()
    return selected.length > 0 ? selected : node.value ? [node.value] : []
  }

  function setSizeLimitFor(prop: SizeLimitProp, label: string) {
    const targets = sizeLimitTargets()
    if (targets.length === 0) return
    const set = (target: SceneNode) => {
      const value = prop === 'minWidth' || prop === 'maxWidth' ? target.width : target.height
      editor.updateNodeWithUndo(target.id, { [prop]: Math.round(value) }, label)
    }
    if (targets.length > 1) editor.undo.runBatch(label, () => targets.forEach(set))
    else set(targets[0] as SceneNode)
  }

  function setSizeLimitToCurrent(prop: SizeLimitProp) {
    setSizeLimitFor(prop, `Set ${prop}`)
  }

  function commitSizeLimit(_prop: SizeLimitProp, _value: number, _previous: number) {
    preview.commit()
  }

  function addSizeLimit(prop: SizeLimitProp) {
    setSizeLimitFor(prop, `Add ${prop}`)
  }

  function removeSizeLimit(prop: SizeLimitProp) {
    if (!node.value) return
    editor.updateNodeWithUndo(node.value.id, { [prop]: null }, `Remove ${prop}`)
  }

  function commitProp(_key: NumericNodeProperty, _value: number, _previous: number) {
    preview.commit()
  }

  function setAxisSizing(axis: LayoutAxis, sizing: LayoutSizing) {
    const n = node.value
    if (!n) return
    editor.updateNodeWithUndo(
      n.id,
      axisSizingPatchForNode(editor.graph, n, axis, sizing),
      `Set ${axis} sizing`
    )
  }

  function fixedAxisPatch(n: SceneNode, axis: LayoutAxis): Partial<SceneNode> {
    return axisSizingForNode(editor.graph, n, axis) === 'FIXED'
      ? {}
      : axisSizingPatchForNode(editor.graph, n, axis, 'FIXED')
  }

  /**
   * What the size edit running in the preview started from. A size typed in the panel places the
   * layers inside by their constraints, as a corner drag does in Figma, instead of leaving them
   * pinned to their old offsets; every keystroke and scrub step of one edit previews the same
   * frame, so a later value measures from where the edit began instead of from the size the
   * previous keystroke already gave.
   */
  let sizeEditStart:
    | {
        nodeId: string
        size: { width: number; height: number }
        originals: ReadonlyMap<string, ResizeSnapshot>
      }
    | undefined

  function startOfSizeEdit(n: SceneNode) {
    if (!preview.isActive() || sizeEditStart?.nodeId !== n.id) {
      sizeEditStart = {
        nodeId: n.id,
        size: { width: n.width, height: n.height },
        originals: collectResizeDescendants(editor.graph, n.id) ?? new Map()
      }
    }
    return sizeEditStart
  }

  function previewSize(
    n: SceneNode,
    size: { width: number; height: number },
    label: string,
    sizing: Partial<SceneNode>
  ) {
    const start = startOfSizeEdit(n)
    const placed = computeConstrainedResizeChanges(
      editor.graph,
      n.id,
      start.size,
      size,
      start.originals
    )
    preview.update([n.id], { ...sizing, ...size }, label)
    preview.updateNodes(placed, label)
  }

  // A locked layer keeps its ratio as either side is typed, as in Figma.
  function updateAxisSize(axis: LayoutAxis, value: number) {
    const n = node.value
    if (!n) return
    const ratio = enforcedAspectRatio(n)
    if (ratio === null) {
      previewSize(
        n,
        { width: n.width, height: n.height, [axis]: value },
        `Change ${axis}`,
        fixedAxisPatch(n, axis)
      )
      return
    }
    const size = sizeKeepingAspectRatio(ratio, axis, value)
    const sizing = { ...fixedAxisPatch(n, 'width'), ...fixedAxisPatch(n, 'height') }
    previewSize(n, size, `Change ${axis}`, sizing)
  }

  function toggleAspectRatioLock() {
    const n = node.value
    if (!n || !aspectRatioLockEditable(editor.graph, n)) return
    const locked = n.targetAspectRatio !== null
    editor.updateNodeWithUndo(
      n.id,
      { targetAspectRatio: locked ? null : lockedAspectRatioTarget(n.width, n.height) },
      'Toggle aspect ratio lock'
    )
  }

  function commitAxisSize(_axis: LayoutAxis, _value: number, _previous: number) {
    preview.commit()
  }

  function setAlignment(primary: LayoutAlign, counter: LayoutCounterAlign) {
    if (!node.value) return
    editor.updateNodeWithUndo(
      node.value.id,
      { primaryAxisAlign: primary, counterAxisAlign: counter },
      'Change alignment'
    )
  }

  function setGapAuto(enabled: boolean) {
    const n = node.value
    if (!n) return
    editor.updateNodeWithUndo(
      n.id,
      { primaryAxisAlign: enabled ? 'SPACE_BETWEEN' : 'MIN' },
      enabled ? 'Set gap to auto' : 'Set gap to fixed'
    )
  }

  function setLayoutDirection(direction: SceneNode['layoutDirection']) {
    if (!node.value) return
    editor.updateNodeWithUndo(
      node.value.id,
      { layoutDirection: direction },
      'Change layout direction'
    )
  }

  return {
    cancelPreview: preview.cancel,
    updateProp,
    updateSizeLimit,
    setSizeLimitToCurrent,
    commitSizeLimit,
    addSizeLimit,
    removeSizeLimit,
    commitProp,
    setAxisSizing,
    updateAxisSize,
    commitAxisSize,
    toggleAspectRatioLock,
    setAlignment,
    setGapAuto,
    setLayoutDirection
  }
}

export function axisSizingForNode(
  graph: SceneGraph,
  node: SceneNode | null,
  axis: LayoutAxis
): LayoutSizing {
  return node ? layoutSizing(graph, node, sizingAxis(axis)) : 'FIXED'
}

export function sizingOptionsForNode(
  graph: SceneGraph,
  node: SceneNode | null,
  labels: Partial<Record<LayoutSizing, string>> = {}
): { value: LayoutSizing; label: string }[] {
  const allowed = node ? layoutSizingOptions(graph, node) : []
  // A node outside auto-layout still shows its fixed size.
  const values: LayoutSizing[] = allowed.length > 0 ? allowed : ['FIXED']
  const fallback: Record<LayoutSizing, string> = { FIXED: 'Fixed', HUG: 'Hug', FILL: 'Fill' }
  return values.map((value) => ({ value, label: labels[value] ?? fallback[value] }))
}

function createLayoutSizingState(
  editor: Editor,
  node: ComputedRef<SceneNode | null>,
  panels: ValueRef<LayoutPanelStrings>
) {
  const isInAutoLayout = computed(() => {
    const n = node.value
    if (!n?.parentId) return false
    const parent = editor.getNode(n.parentId)
    return parent ? parent.layoutMode !== 'NONE' : false
  })

  const isGrid = computed(() => node.value?.layoutMode === 'GRID')
  const isGridChild = computed(() => {
    const n = node.value
    if (!n?.parentId) return false
    return editor.getNode(n.parentId)?.layoutMode === 'GRID'
  })
  const isFlex = computed(
    () => node.value?.layoutMode === 'HORIZONTAL' || node.value?.layoutMode === 'VERTICAL'
  )
  const widthSizing = computed(() => axisSizingForNode(editor.graph, node.value, 'width'))
  const heightSizing = computed(() => axisSizingForNode(editor.graph, node.value, 'height'))

  function sizingOptions() {
    return sizingOptionsForNode(editor.graph, node.value, {
      FIXED: panels.value.sizingFixed,
      HUG: panels.value.sizingHug,
      FILL: panels.value.sizingFill
    })
  }

  const widthSizingOptions = computed(sizingOptions)
  const heightSizingOptions = computed(sizingOptions)
  const aspectRatioLocked = computed(() => node.value?.targetAspectRatio != null)
  const aspectRatioLockable = computed(() => {
    const n = node.value
    return !!n && aspectRatioLockEditable(editor.graph, n)
  })

  return {
    isInAutoLayout,
    aspectRatioLocked,
    aspectRatioLockable,
    isGrid,
    isGridChild,
    isFlex,
    widthSizing,
    heightSizing,
    widthSizingOptions,
    heightSizingOptions
  }
}
