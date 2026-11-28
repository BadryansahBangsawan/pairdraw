import { shallowRef } from 'vue'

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
  return {
    failure,
    /** Bumped when the canvases should be made again; it keys the elements in the template. */
    attempt,
    fail(reason: CanvasFailureReason) {
      failure.value = reason
    },
    /** The canvas drew: whatever stopped it last time is over. */
    ready() {
      failure.value = null
    },
    retry() {
      failure.value = null
      attempt.value += 1
    }
  }
}
