/** How long a render works before handing the main thread back to the page. */
export const RENDER_YIELD_INTERVAL_MS = 48

/** Wider yield budget while the window is hidden and WebKit throttles background tasks. */
export const HIDDEN_RENDER_YIELD_INTERVAL_MS = 250

/** Hands a long render's turns back to the page, so input and frames run while it continues. */
export interface RenderScheduler {
  now(): number
  /** Resolves on a later task, after the page has had a turn. */
  yield(): Promise<void>
  /** True when the page is hidden/occluded and does not need frame-paced yields. */
  isHidden?: () => boolean
}

function yieldTask(): Promise<void> {
  if (typeof MessageChannel !== 'undefined') {
    return new Promise((resolve) => {
      const channel = new MessageChannel()
      channel.port1.onmessage = () => {
        channel.port1.close()
        channel.port2.close()
        resolve()
      }
      channel.port2.postMessage(undefined)
    })
  }
  return new Promise((resolve) => setTimeout(resolve, 0))
}

const defaultScheduler: RenderScheduler = {
  now: () => performance.now(),
  yield: yieldTask,
  isHidden: () => typeof document !== 'undefined' && document.visibilityState === 'hidden'
}

export interface CooperativeRender {
  /** Yields once the render has run for a frame's worth of time. */
  yieldIfDue(): Promise<void>
}

/**
 * A render of many layers is one task, so the page cannot answer a click, a scroll, or a pan
 * until it ends, which for a large agent render takes seconds. This checks the elapsed time
 * between layers and gives the page a turn, keeping every stall near a frame instead.
 */
export function createCooperativeRender(
  scheduler: RenderScheduler = defaultScheduler,
  wrapYield: (yieldTurn: () => Promise<void>) => Promise<void> = (yieldTurn) => yieldTurn()
): CooperativeRender {
  let lastYieldAt = scheduler.now()
  return {
    async yieldIfDue() {
      const now = scheduler.now()
      const interval = scheduler.isHidden?.()
        ? HIDDEN_RENDER_YIELD_INTERVAL_MS
        : RENDER_YIELD_INTERVAL_MS
      if (now - lastYieldAt < interval) return
      await wrapYield(() => scheduler.yield())
      // Start the next slice after resuming so time spent yielding (e.g. a browser paint) does
      // not immediately trigger another yield on the very next layer.
      lastYieldAt = scheduler.now()
    }
  }
}
