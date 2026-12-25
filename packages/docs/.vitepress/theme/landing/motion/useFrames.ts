import { onUnmounted } from 'vue'

/** Runs `step` with the seconds passed, once a frame, until it answers that it is at rest. */
export function useFrames(step: (seconds: number) => boolean): {
  start: () => void
  stop: () => void
} {
  let frame = 0
  let last = 0
  const tick = (now: number): void => {
    const seconds = Math.min((now - last) / 1000, 0.05)
    last = now
    frame = step(seconds) ? requestAnimationFrame(tick) : 0
  }
  const stop = (): void => {
    cancelAnimationFrame(frame)
    frame = 0
  }
  onUnmounted(() => {
    if (frame !== 0) stop()
  })
  return {
    start(): void {
      if (frame !== 0) return
      last = performance.now()
      frame = requestAnimationFrame(tick)
    },
    stop
  }
}
