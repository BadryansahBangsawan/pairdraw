/** How long a render works before handing the main thread back to the page. */
export const RENDER_YIELD_INTERVAL_MS = 16

/** Hands a long render's turns back to the page, so input and frames run while it continues. */
export interface RenderScheduler {
  now(): number
  /** Resolves on a later task, after the page has had a turn. */
  yield(): Promise<void>
}

const defaultScheduler: RenderScheduler = {
  now: () => performance.now(),
  yield: () => new Promise((resolve) => setTimeout(resolve, 0))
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
      if (now - lastYieldAt < RENDER_YIELD_INTERVAL_MS) return
      lastYieldAt = now
      await wrapYield(() => scheduler.yield())
    }
  }
}
