import { nextTick, onScopeDispose, shallowRef, watch, type Ref } from 'vue'

import { CanvasStartError } from '@pairdraw/vue/canvas'

/**
 * Why a canvas could not start, as the banner names it. The loader names the one case it can tell
 * apart; the panel reads this fact through the app's notifications instead of showing raw text.
 */
export type CanvasFailureReason = 'webgl' | 'unknown'

/** The loader's typed failure first, then its older English message for callers that still throw it. */
export function classifyCanvasFailure(error: unknown): CanvasFailureReason {
  if (error instanceof CanvasStartError) return error.reason
  const message = error instanceof Error ? error.message : String(error)
  return message.includes('WebGL is unavailable') ? 'webgl' : 'unknown'
}

/**
 * A canvas that cannot start leaves the page blank, and nothing in the app says so: a pending
 * open reports it once through `failCanvas`, but after the document is committed that failure has
 * no listener. Keep the reason here so the canvas can show it and offer another attempt, which
 * replaces the elements and lets the CanvasKit loader (which forgets a failed load) run again.
 */
export function createCanvasFailureState() {
  const failure = shallowRef<CanvasFailureReason | null>(null)
  const attempt = shallowRef(0)
  // `retry()` clears `failure` at once so the banner leaves while the new canvas starts; remember
  // that banner stole focus so `ready()` can return it after recovery finishes.
  let pendingFocus = false
  return {
    failure,
    /** Bumped when the canvases should be made again; it keys the elements in the template. */
    attempt,
    fail(reason: CanvasFailureReason) {
      failure.value = reason
    },
    /**
     * The canvas drew: whatever stopped it last time is over. Reports whether the banner had
     * failed before this recovery so focus can return to the canvas.
     */
    ready(): boolean {
      const hadFailure = failure.value !== null || pendingFocus
      failure.value = null
      pendingFocus = false
      return hadFailure
    },
    retry() {
      if (failure.value !== null) pendingFocus = true
      failure.value = null
      attempt.value += 1
    }
  }
}

export type CanvasFailureState = ReturnType<typeof createCanvasFailureState>

/**
 * Keeps keyboard focus aligned with canvas recovery: moves focus to the retry button when the
 * failure banner opens, and gives it back to the current epoch's `<canvas>` element once Vue has
 * finished re-keying it on recovery, unless the person moved focus to another control meanwhile.
 */
export function useCanvasFailureFocus(
  canvasFailure: CanvasFailureState,
  canvasRef: Ref<HTMLCanvasElement | null>,
  retryButton: Ref<HTMLButtonElement | null>
) {
  let disposed = false
  onScopeDispose(() => {
    disposed = true
  })

  async function focusRetry(reason: CanvasFailureReason) {
    await nextTick()
    if (disposed || canvasFailure.failure.value !== reason) return
    retryButton.value?.focus()
  }

  async function focusCanvas(epoch: number) {
    await nextTick()
    if (disposed) return
    if (canvasFailure.attempt.value !== epoch || canvasFailure.failure.value !== null) return
    // The banner took focus when it opened; if the person moved to another control while the
    // canvas started, leave it there. A retry button that already left the page leaves focus on
    // the body, which is how the restored canvas takes it back.
    const active = document.activeElement
    const fromRetry = retryButton.value !== null && active === retryButton.value
    if (!fromRetry && active !== document.body) return
    canvasRef.value?.focus()
  }

  watch(canvasFailure.failure, (reason) => {
    if (reason) void focusRetry(reason)
  })

  function restoreOnReady(hadFailure: boolean): void {
    if (hadFailure) void focusCanvas(canvasFailure.attempt.value)
  }

  return { restoreOnReady }
}
