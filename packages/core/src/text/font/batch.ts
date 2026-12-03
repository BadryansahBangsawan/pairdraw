/**
 * Adds faces that arrive together to the page in one task. WebKit clears its style resolver on
 * every `document.fonts.add` and rebuilds it on the next style update, walking each registered
 * `@property` rule across every live animation, so a burst of font loads that adds one task per
 * face pays that rebuild once per face instead of once per burst.
 */
export interface FontFaceBatch<T> {
  /** Queues an item and schedules the batch's single add when none is scheduled. */
  push(item: T): void
  /** Adds everything queued now; a no-op when nothing is queued. */
  flush(): void
}

export interface FontFaceBatchOptions<T> {
  add: (item: T) => void
  /** Gets an item whose add failed; the rest of the batch is still added. */
  onError?: (item: T, error: unknown) => void
  /** Runs `flush` once after the caller's batch window, which a test drives by hand. */
  schedule: (run: () => void) => void
}

/** How long fonts loaded for the editor wait, so a burst reaches the page as one change. */
export const FONT_FACE_BATCH_DELAY_MS = 120

export function createFontFaceBatch<T>({
  add,
  onError,
  schedule
}: FontFaceBatchOptions<T>): FontFaceBatch<T> {
  let queued: T[] = []
  let scheduled = false

  function flush(): void {
    scheduled = false
    if (queued.length === 0) return
    const batch = queued
    queued = []
    // One face the page refuses must not take the rest of the burst with it, or throw from the
    // timer that called this.
    for (const item of batch) {
      try {
        add(item)
      } catch (error) {
        onError?.(item, error)
      }
    }
  }

  return {
    push(item: T): void {
      queued.push(item)
      if (scheduled) return
      scheduled = true
      schedule(flush)
    },
    flush
  }
}
