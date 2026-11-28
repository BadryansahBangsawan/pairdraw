import { shallowRef } from 'vue'

/**
 * Why a canvas could not start, as the banner names it. The loader's own message is English, so
 * the panel reads this fact through the app's notifications instead of showing the raw text.
 */
export type CanvasFailureReason = 'webgl' | 'unknown'

/** The one failure the loader names itself; anything else is reported without its raw message. */
export function classifyCanvasFailure(error: unknown): CanvasFailureReason {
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
