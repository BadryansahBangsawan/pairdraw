import { useElementSize, useEventListener } from '@vueuse/core'
import { computed, onScopeDispose, ref, watch, type Ref } from 'vue'

import { resolveEditorProfile, type VisibleCanvas } from '@pairdraw/core'
import {
  animationFor,
  createSmartAnimation,
  easingCSS,
  reactionAt,
  restartSession,
  shownFrame,
  snapshotPlayFrame,
  startFrame,
  startSession,
  step,
  timeoutReactions,
  transitionMs,
  type PlayClick,
  type PlaySession
} from '@pairdraw/core/prototype'
import type {
  PrototypeAction,
  PrototypeCubicBezier,
  PrototypeEasingType
} from '@pairdraw/scene-graph'
import { getAxisAlignedWorldBounds } from '@pairdraw/scene-graph/coordinate'
import type { Vector } from '@pairdraw/scene-graph/primitives'

import type { EditorStore } from '@/app/editor/active-store'
import { letterboxRects, nodeStageRect } from '@/app/slides/letterbox'

import { usePlayPointer } from './pointer'
import { usePlayScenes } from './scenes'
import { usePlayScroll } from './scroll'
import { usePlaySmartAnimate } from './smart-animate'
import { playFitArea, revealPan } from './viewport'

/** How long the crossfade's snapshot outlives its animation, so its last frame is never cut. */
const DISSOLVE_SETTLE_MS = 100

/**
 * Prototype play: the frame being played fitted to the canvas, everything around it blacked out,
 * and a click running the reaction under it. The session lives here, not in the document, so play
 * never changes what the design says; leaving the view drops it.
 */
export function usePrototypeStage(store: EditorStore, area: Ref<HTMLCanvasElement | null>) {
  const session = ref<PlaySession | null>(null)
  const size = useElementSize(area)
  /**
   * The frame before a dissolve started, as the PNG the crossfade fades out over the canvas, with
   * how long it fades and along which CSS curve.
   */
  const dissolvingFrom = ref<{
    src: string
    rect: VisibleCanvas
    durationMs: number
    easing: string
  } | null>(null)
  /**
   * How long the transition into the shown frame runs. Its After delays count from when that ends,
   * as Figma's do, so the timers arming for it wait this much longer.
   */
  let enteringMs = 0
  /** Why the last variable action could not run, shown until the next action that runs. */
  const refusal = ref<string | null>(null)

  /**
   * How the canvas is behaving while a prototype plays. A slide presentation is live too, and it
   * keeps its own zoom and scroll, so only the play view starts a session and fits its frame.
   */
  const live = computed(() =>
    store.getPresentation() ? null : resolveEditorProfile(store.state).live
  )

  /** The frame the canvas fits and shows, which is the top overlay when one is open. */
  const frameId = computed(() => {
    const shown = session.value
    return shown ? shownFrame(shown) : null
  })

  /** Where that frame sits on the stage. */
  const shownRect = computed<VisibleCanvas | null>(() => {
    const shown = session.value
    return shown ? nodeStageRect(store.graph, shownFrame(shown), store.state) : null
  })

  const letterbox = computed(() =>
    shownRect.value
      ? letterboxRects(shownRect.value, { width: size.width.value, height: size.height.value })
      : []
  )

  /**
   * Fits the shown frame edge to edge, which is what play shows; a frame that scrolls and is
   * longer than the stage fits across, and the canvas pans through the rest.
   */
  function fit() {
    const rect = shownRect.value
    if (!rect) return
    const { panX, panY, zoom } = store.state
    // An overlay fits whole, as it opens over the screen.
    const base = session.value?.overlays.length === 0 ? frameId.value : null
    const overflow = base ? store.graph.getNode(base)?.overflowDirection : 'NONE'
    const area = playFitArea(
      {
        x: (rect.left - panX) / zoom,
        y: (rect.top - panY) / zoom,
        width: rect.width / zoom,
        height: rect.height / zoom
      },
      overflow ?? 'NONE',
      { width: size.width.value, height: size.height.value }
    )
    store.zoomToArea(area.x, area.y, area.x + area.width, area.y + area.height)
  }

  /** Pans a screen that scrolls by panning so the layer a Scroll to reached meets its top. */
  function reveal(point: Vector) {
    const shown = session.value
    const node = shown?.overlays.length === 0 ? store.graph.getNode(shown.frameId) : undefined
    if (!node) return
    const bounds = getAxisAlignedWorldBounds(node, store.graph)
    const stage = { width: size.width.value, height: size.height.value }
    const { dx, dy } = revealPan(bounds, point, node.overflowDirection, store.state, stage)
    if (dx !== 0 || dy !== 0) store.pan(dx, dy)
  }

  /** Smart animations running over the frame they animate into. */
  const smart = usePlaySmartAnimate(store)
  /** The frames play changed, which the canvas draws from their copies. */
  const play = usePlayScenes(store, session, live, {
    onReveal: reveal,
    beforeDissolve: (rootId, durationMs, easing) => snapshotBefore(durationMs, rootId, easing),
    onFrameTransition: (durationMs) => {
      enteringMs = durationMs
    },
    onAnimation: (animation, durationMs) => smart.start(animation, durationMs),
    onAnimationStopped: (rootId) => smart.stop(rootId)
  })
  usePlayPointer(store, area, session, play, live)
  usePlayScroll(store, area, session, play)

  /** Whether an overlay is open, which dims everything but the overlay frame. */
  const scrim = computed(() => (session.value?.overlays.length ?? 0) > 0)

  /**
   * The previous frame drawn to a PNG the canvas crossfades from during a dissolve, as play shows
   * it: from its copy of a frame it changed, scrolled as play scrolled it. A frame that cannot be
   * drawn leaves none, so the transition falls back to a cut instead of wrong pixels.
   */
  function snapshotBefore(
    durationMs: number,
    rootId: string,
    easing?: PrototypeEasingType,
    curve?: PrototypeCubicBezier
  ): VisibleCanvas | null {
    const graph = play.graphFor(rootId)
    const node = graph.getNode(rootId)
    if (!session.value || !node || !store.renderer) return null
    const bounds = getAxisAlignedWorldBounds(node, graph)
    const scale = Math.min(1, 640 / Math.max(bounds.width, bounds.height, 1))
    const bytes = snapshotPlayFrame(store.renderer, graph, node.id, {
      scale,
      scroll: play.scroll(),
      touched: play.views().get(rootId)?.touched
    })
    if (!bytes) return null
    const blob = new Blob([bytes], { type: 'image/png' })
    const { panX, panY, zoom } = store.state
    const rect: VisibleCanvas = {
      left: bounds.x * zoom + panX,
      top: bounds.y * zoom + panY,
      width: bounds.width * zoom,
      height: bounds.height * zoom
    }
    // A dissolve that starts while another runs replaces its snapshot; each timer clears only its own.
    if (dissolvingFrom.value) URL.revokeObjectURL(dissolvingFrom.value.src)
    const src = URL.createObjectURL(blob)
    dissolvingFrom.value = { src, rect, durationMs, easing: easingCSS(easing, curve) }
    window.setTimeout(() => {
      if (dissolvingFrom.value?.src !== src) return
      URL.revokeObjectURL(src)
      dissolvingFrom.value = null
    }, durationMs + DISSOLVE_SETTLE_MS)
    return rect
  }

  /**
   * Runs a reaction from a click or a timeout with the transition it asks for: a dissolve
   * crossfades for its own duration, and the next frame's timers wait until it ends.
   */
  function runAction(current: PlaySession, click: PlayClick): boolean {
    if (click.action.type === 'CONDITIONAL') {
      const branch = play.resolveBranch(click.action, shownFrame(current))
      if ('refused' in branch) {
        refusal.value = branch.refused
        return false
      }
      refusal.value = null
      for (const item of branch.actions) {
        const active = session.value
        if (!active) break
        const ok = runAction(active, {
          sourceId: click.sourceId,
          action: item,
          transition: item.type === 'NODE' ? item.transition : null
        })
        if (!ok) return false
      }
      return true
    }
    const action = click.action
    // A variable action runs on play's session state, which only its own frame copies show.
    if (action.type !== 'NODE') {
      const result = play.run({ ...click, action })
      refusal.value = result?.variablesRefused ?? null
      return refusal.value === null
    }
    refusal.value = null
    // A Change to and a Scroll to run on play's copy of the frame, which crossfades or eases it.
    if (action.navigation !== 'NAVIGATE' && action.navigation !== 'OVERLAY') {
      play.run({ ...click, action })
      return true
    }
    const next = step(store.graph, current, action)
    if (next === current) return true
    const durationMs = transitionMs(action)
    const animation = animationFor(current, action)
    const transition = action.transition
    if (animation === 'smart') {
      const from = { graph: play.graphFor(current.frameId), rootId: current.frameId }
      const to = { graph: play.graphFor(next.frameId), rootId: next.frameId }
      smart.start(
        createSmartAnimation(from, to, transition.easing, {
          curve: transition.easingCurve,
          spring: transition.easingSpring,
          duration: transition.duration
        }),
        durationMs
      )
    } else {
      smart.stop()
      if (animation === 'dissolve')
        snapshotBefore(durationMs, shownFrame(current), transition.easing, transition.easingCurve)
    }
    enteringMs = durationMs
    session.value = next
    return true
  }

  watch(
    live,
    (playing) => {
      enteringMs = 0
      smart.stop()
      refusal.value = null
      if (!playing) {
        session.value = null
        return
      }
      if (session.value) session.value = restartSession(session.value)
      else {
        const frameId = startFrame(store.graph, store.state.currentPageId, store.state.selectedIds)
        session.value = frameId ? startSession(frameId) : null
      }
      fit()
    },
    { immediate: true }
  )

  // The shown frame's AFTER_TIMEOUT reactions run once their delay passes, counted from the end of
  // the transition that brought the frame in. Restart and a new
  // document drop timers even when the frame id stays, and leaving play or unmounting drops them
  // too. A callback that still runs after that does not step.
  const timers = new Set<number>()
  let timerGeneration = 0
  function clearTimers() {
    timerGeneration += 1
    for (const timer of timers) window.clearTimeout(timer)
    timers.clear()
  }
  function armTimers() {
    clearTimers()
    const shown = session.value
    const generation = timerGeneration
    const readyInMs = enteringMs
    enteringMs = 0
    if (!shown) return
    const frameId = shownFrame(shown)
    const schedule = (action: PrototypeAction, delayMs: number) => {
      const timer = window.setTimeout(() => {
        timers.delete(timer)
        if (generation !== timerGeneration) return
        const current = session.value
        if (!current || shownFrame(current) !== frameId) return
        runAction(current, { sourceId: frameId, action, transition: null })
      }, readyInMs + delayMs)
      timers.add(timer)
    }
    for (const { action, delayMs } of timeoutReactions(store.graph, shown)) {
      schedule(action, delayMs)
    }
  }
  watch(
    () => {
      const shown = session.value
      if (!shown || !live.value) return null
      return `${live.value.revision}:${shownFrame(shown)}`
    },
    armTimers,
    { immediate: true }
  )
  onScopeDispose(clearTimers)

  // A frame switched to, or a canvas resized, is fitted again: play always shows its whole frame.
  watch([() => (session.value ? shownFrame(session.value) : null), size.width, size.height], () =>
    fit()
  )

  // A click on the canvas runs the reaction under it, as Figma's presentation does. The listener
  // sits ahead of the canvas's own, which in play neither selects nor pans, and it leaves clicks on
  // live controls, which are elements of their own, to them.
  useEventListener(
    area,
    'click',
    (event: MouseEvent) => {
      const shown = session.value
      if (!shown || !(event.target instanceof HTMLCanvasElement)) return
      const bounds = event.target.getBoundingClientRect()
      const point = store.screenToCanvas(event.clientX - bounds.left, event.clientY - bounds.top)
      const graph = play.graphFor(shownFrame(shown))
      const click = reactionAt(graph, shown, point.x, point.y, 'ON_CLICK', play.scroll())
      if (click) runAction(shown, click)
    },
    { capture: true }
  )

  return {
    session,
    letterbox,
    frameRect: shownRect,
    frameId,
    scrim,
    dissolvingFrom,
    refusal,
    playScenes: () => smart.views(play.views()),
    playScroll: play.scroll
  }
}
