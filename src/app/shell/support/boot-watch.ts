export interface BootWatchOptions {
  /** How long a normal first load may take before the screen says it is slow. */
  deadline: number
  showSlow: () => void
  hideSlow: () => void
  report: (error: unknown) => void
}

export interface BootWatch {
  /** The boot finished; a revealed slow notice goes away and the app stays. */
  settle: () => void
  /** The boot failed; hide the slow notice and report the final failure once. */
  reject: (error: unknown) => void
}

/**
 * A watchdog that never owns the screen: at the deadline it only shows a dismissible slow-load
 * notice over the still-booting page, so a load that finishes later clears it and uses the app.
 * The first failure reported wins; later rejections are ignored.
 */
export function startBootWatch(options: BootWatchOptions): BootWatch {
  let settled = false
  let failed = false
  let slow = false
  const timer = setTimeout(() => {
    if (settled || failed) return
    slow = true
    options.showSlow()
  }, options.deadline)
  return {
    settle() {
      if (settled || failed) return
      settled = true
      clearTimeout(timer)
      if (slow) options.hideSlow()
    },
    reject(error) {
      if (settled || failed) return
      failed = true
      clearTimeout(timer)
      if (slow) options.hideSlow()
      options.report(error)
    }
  }
}

/** Runs a boot load under the watch; the watch owns both outcomes and this only rethrows for logs. */
export async function bootWithWatch<T>(load: () => Promise<T>, watch: BootWatch): Promise<T> {
  try {
    const value = await load()
    watch.settle()
    return value
  } catch (error) {
    watch.reject(error)
    throw error
  }
}
