import type { CanvasKit, SkPicture } from 'canvaskit-wasm'
import { uniq } from 'es-toolkit/array'
import { watch } from 'vue'

import type { TransientCanvasPreview } from '@pairdraw/core/canvas'
import {
  createJSXPreviewRecorder,
  stageJSXPreview,
  type JSXPreviewRecorder,
  type StagedJSXPreview
} from '@pairdraw/core/design-jsx'
import { computeContentBounds } from '@pairdraw/core/io/formats/raster'
import type { JSXPreviewNode } from '@pairdraw/design-jsx'
import type { SceneGraph } from '@pairdraw/scene-graph'
import type { Rect, Vector } from '@pairdraw/scene-graph/primitives'

import {
  getActiveEditorStoreOrNull,
  useActiveEditorStoreRef,
  type EditorStore
} from '@/app/editor/active-store'
import { animateFrames } from '@/app/presence/cursor-motion'
import { MAX_OUTLINE } from '@/app/presence/schema'
import { animationsEnabled } from '@/app/shell/motion'

import { createJSXPreviewController, type PreviewArtifact } from './controller'
import {
  PREVIEW_HANDOFF_MS,
  easedProgress,
  entranceProgress,
  newElementIds,
  unionRects
} from './focus'
import type { RenderPreviewInput } from './input'

interface PreviewTarget {
  graph: SceneGraph
  pageId: string
}

interface RecordedFrame {
  /** The previous restage, so elements already shown never re-enter. */
  base: SkPicture | null
  full: SkPicture
  /** New top-level elements, each drawn over the base while it enters. */
  entrance: SkPicture[]
}

/** The stage a call showed last, for the identity of what is new in the next one. */
interface PreviousStage {
  staged: StagedJSXPreview
  starts: ReadonlySet<number>
}

const MAX_RENDERED_PREVIEW_NODES = 500
/** A restage that adds more than this at once plays no entrance; the call is still arriving. */
const MAX_ENTRANCE_NODES = 12

/** Where streamed JSX is being built, in world coordinates: its newest element, and outlines. */
export interface PreviewFocus {
  cursor: Vector
  outline: Rect[]
  /** The element being written, which the canvas pulses while the agent rests on it. */
  focus: Rect
}

function nodeRect(graph: SceneGraph, nodeId: string): Rect | null {
  const bounds = computeContentBounds(graph, [nodeId])
  if (!bounds) return null
  return {
    x: bounds.minX,
    y: bounds.minY,
    width: bounds.maxX - bounds.minX,
    height: bounds.maxY - bounds.minY
  }
}

/** The element that appeared last: the source's last element is the end of the last-child chain. */
function newestElement(graph: SceneGraph, rootIds: readonly string[]): string | undefined {
  const rootId = rootIds.at(-1)
  let node = rootId ? graph.getNode(rootId) : undefined
  while (node) {
    const last = node.childIds.at(-1)
    const child = last ? graph.getNode(last) : undefined
    if (!child) return node.id
    node = child
  }
  return undefined
}

/** The cursor at the newest element's trailing corner, and outlines of the JSX and that element. */
export function previewFocus(staged: Pick<StagedJSXPreview, 'graph' | 'renderedIds'>) {
  const newest = newestElement(staged.graph, staged.renderedIds)
  const newestRect = newest ? nodeRect(staged.graph, newest) : null
  if (!newest || !newestRect) return null
  const outlined = uniq([...staged.renderedIds, newest]).slice(-MAX_OUTLINE)
  const outline = outlined.flatMap((id) => nodeRect(staged.graph, id) ?? [])
  // The trailing corner, where content grows, so the agent's name sits beside what it writes.
  const cursor = { x: newestRect.x + newestRect.width, y: newestRect.y + newestRect.height }
  return { cursor, outline, focus: newestRect } satisfies PreviewFocus
}

function countNodes(tree: JSXPreviewNode): number {
  return (
    1 +
    tree.children.reduce(
      (count, child) => count + (typeof child === 'string' ? 0 : countNodes(child)),
      0
    )
  )
}

export interface CanvasJSXPreviewOptions {
  /** Told where each shown preview is being built, so the agent can point there. */
  onFocus?: (focus: PreviewFocus) => void
  /** Told once a finished preview has handed off, for the done sheen over what it built. */
  onSheen?: (rect: Rect, callId: string) => void
  /**
   * Show previews only while this document is the active tab, and drop them when another tab
   * becomes active, as the chat's own preview does. A room shows its peers' previews whenever
   * the document's canvas is drawn, which is also true of several documents on one page.
   */
  activeTabOnly?: boolean
}

/**
 * Bind speculative pictures to this editor. Previews belong to `pageId()`, the run's page:
 * the renderer shows them only while that page is on screen, so page switches hide them.
 */
export function createCanvasJSXPreview(
  store: EditorStore,
  pageId: () => string,
  { onFocus, onSheen, activeTabOnly = true }: CanvasJSXPreviewOptions = {}
) {
  let subscriptions: (() => void)[] = []
  // One per CanvasKit while previews run, so a growing preview reuses what its text shaped to.
  const recorders = new Map<CanvasKit, JSXPreviewRecorder>()
  // What each call showed last, keyed by call id, so a restage knows its new elements.
  const stages = new Map<string, PreviousStage>()
  // Fading hand-offs outlive their call, so clear() must reach and cancel them too.
  const handOffs = new Set<() => void>()

  function recorderFor(ck: CanvasKit): JSXPreviewRecorder {
    const existing = recorders.get(ck)
    if (existing) return existing
    const recorder = createJSXPreviewRecorder(ck)
    recorders.set(ck, recorder)
    return recorder
  }

  const isShown = () => !activeTabOnly || getActiveEditorStoreOrNull() === store

  function isCurrent(target: PreviewTarget): boolean {
    return (
      isShown() &&
      store.graph === target.graph &&
      store.graph.getNode(target.pageId)?.type === 'CANVAS'
    )
  }

  function unsubscribe(): void {
    for (const stop of subscriptions) stop()
    subscriptions = []
    for (const recorder of recorders.values()) recorder.destroy()
    recorders.clear()
  }

  function capture(): PreviewTarget | null {
    if (!isShown() || !store.renderer) return null
    if (subscriptions.length === 0) {
      subscriptions = [
        store.onEditorEvent('graph:replaced', () => controller.clear()),
        // Edits, including an earlier render call committing, restage previews on the new document.
        store.onEditorEvent('node:created', () => controller.invalidate()),
        store.onEditorEvent('node:updated', () => controller.invalidate()),
        store.onEditorEvent('node:deleted', () => controller.invalidate()),
        store.onEditorEvent('node:reparented', () => controller.invalidate()),
        store.onEditorEvent('node:reordered', () => controller.invalidate())
      ]
      if (activeTabOnly) {
        subscriptions.push(
          watch(
            useActiveEditorStoreRef(),
            (active) => {
              if (active !== store) controller.clear()
            },
            { flush: 'sync' }
          )
        )
      }
    }
    return { graph: store.graph, pageId: pageId() }
  }

  async function build(
    target: PreviewTarget,
    tree: JSXPreviewNode,
    input: RenderPreviewInput,
    signal: AbortSignal,
    callId: string
  ): Promise<PreviewArtifact | null> {
    if (countNodes(tree) > MAX_RENDERED_PREVIEW_NODES) return null
    const staged = await stageJSXPreview(target.graph, tree, input, target.pageId, signal)
    if (!staged) return null
    const previous = stages.get(callId)
    const starts = new Set(staged.sources.values())
    const animate = animationsEnabled.value
    let fresh: string[] = []
    if (animate) {
      fresh = previous
        ? newElementIds(staged.graph, staged.sources, previous.starts)
        : [...staged.renderedIds]
    }
    // Too many at once is a bulk import, not an element being written; it appears in place.
    const entering = fresh.length <= MAX_ENTRANCE_NODES ? fresh : []
    const frames = new Map<CanvasKit, RecordedFrame>()
    function deletePictures() {
      const pictures = new Set<SkPicture>()
      for (const frame of frames.values()) {
        if (frame.base) pictures.add(frame.base)
        pictures.add(frame.full)
        for (const picture of frame.entrance) pictures.add(picture)
      }
      for (const picture of pictures) picture.delete()
      frames.clear()
    }
    try {
      for (const renderer of store.canvasRenderers) {
        if (frames.has(renderer.ck)) continue
        const recorder = recorderFor(renderer.ck)
        const full = await recorder.record(staged, signal)
        if (!full) {
          deletePictures()
          return null
        }
        let base: SkPicture | null = null
        const entrance: SkPicture[] = []
        if (entering.length > 0) {
          if (previous) base = await recorder.record(previous.staged, signal)
          for (const nodeId of entering) {
            signal.throwIfAborted()
            const rect = nodeRect(staged.graph, nodeId)
            if (!rect) continue
            const picture = await recorder.recordNode(
              staged.graph,
              nodeId,
              {
                minX: rect.x,
                minY: rect.y,
                maxX: rect.x + rect.width,
                maxY: rect.y + rect.height
              },
              signal
            )
            if (picture) entrance.push(picture)
          }
          if (entrance.length === 0) base = null
        }
        frames.set(renderer.ck, { base, full, entrance })
      }
    } catch (error) {
      deletePictures()
      throw error
    }
    if (frames.size === 0) return null
    const focus = previewFocus(staged)
    const sheen = unionRects(
      (staged.renderedIds.length > 0 ? staged.renderedIds : staged.nodeIds).flatMap(
        (id) => nodeRect(staged.graph, id) ?? []
      )
    )
    const stage: PreviousStage = { staged, starts }
    stages.set(callId, stage)
    const id = crypto.randomUUID()
    const entries = new Map<EditorStore['canvasRenderers'][number], TransientCanvasPreview>()
    let disposed = false
    let handedOff = false
    let stopEntrance: (() => void) | null = null
    let stopPulse: (() => void) | null = null
    let stopHandOff: (() => void) | null = null
    let cancelled = false

    function dispose(): void {
      if (disposed) return
      disposed = true
      stopEntrance?.()
      stopPulse?.()
      stopHandOff?.()
      if (stages.get(callId) === stage) stages.delete(callId)
      for (const canvasRenderer of entries.keys())
        if (canvasRenderer.transientPreviews.get(id)) canvasRenderer.transientPreviews.delete(id)
      entries.clear()
      deletePictures()
      store.requestRepaint()
    }

    return {
      show() {
        if (disposed || !isCurrent(target)) return
        for (const canvasRenderer of store.canvasRenderers) {
          const frame = frames.get(canvasRenderer.ck)
          if (!frame) continue
          const enteringFrame = frame.entrance.length > 0
          const entry: TransientCanvasPreview = {
            ...target,
            picture: enteringFrame ? (frame.base ?? undefined) : frame.full,
            replaceId: staged.replaceId,
            insertIndex: staged.insertIndex
          }
          if (enteringFrame) entry.entrance = { pictures: frame.entrance, progress: 0 }
          canvasRenderer.transientPreviews.set(id, entry)
          entries.set(canvasRenderer, entry)
        }
        store.requestRepaint()
        if (focus) onFocus?.(focus)
        if (!animate || entries.size === 0) return
        // The newest outline pulses while the agent writes; frames run until the call ends.
        stopPulse = animateFrames(store, () => {
          store.requestRepaint()
          return !disposed && !handedOff
        })
        if (!Array.from(entries.values()).some((entry) => entry.entrance)) return
        const start = performance.now()
        stopEntrance = animateFrames(store, (now) => {
          const progress = entranceProgress(now - start)
          for (const [canvasRenderer, entry] of entries) {
            if (progress >= 1) {
              const frame = frames.get(canvasRenderer.ck)
              if (frame) entry.picture = frame.full
              entry.entrance = undefined
            } else if (entry.entrance) {
              entry.entrance.progress = progress
            }
          }
          store.requestRepaint()
          return progress < 1
        })
      },
      handOff() {
        if (disposed || handedOff) return
        handedOff = true
        stopEntrance?.()
        stopPulse?.()
        if (stages.get(callId) === stage) stages.delete(callId)
        const cancel = (): void => {
          cancelled = true
          dispose()
        }
        handOffs.add(cancel)
        for (const [canvasRenderer, entry] of entries) {
          const frame = frames.get(canvasRenderer.ck)
          if (frame) entry.picture = frame.full
          entry.entrance = undefined
        }
        // Reduced motion hands over at once, and keeps no sheen.
        if (!animate || entries.size === 0) {
          handOffs.delete(cancel)
          dispose()
          return
        }
        const start = performance.now()
        stopHandOff = animateFrames(store, (now) => {
          if (cancelled || disposed) {
            handOffs.delete(cancel)
            return false
          }
          const progress = easedProgress(now - start, PREVIEW_HANDOFF_MS)
          const fade = 1 - progress
          for (const entry of entries.values()) entry.fade = fade
          store.requestRepaint()
          if (progress < 1) return true
          handOffs.delete(cancel)
          dispose()
          if (sheen) queueMicrotask(() => onSheen?.(sheen, callId))
          return false
        })
      },
      dispose
    }
  }

  const controller = createJSXPreviewController({ capture, isCurrent, build, onIdle: unsubscribe })
  const clear = controller.clear
  controller.clear = () => {
    clear()
    for (const cancel of [...handOffs]) cancel()
  }
  return controller
}
