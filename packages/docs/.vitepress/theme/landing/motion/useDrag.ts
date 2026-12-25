/** What a drag needs to know about the pointer, whatever the thing being dragged. */
export interface DragMove {
  x: number
  y: number
  /** Milliseconds, for the speed of a throw. */
  at: number
}

/** Follows one pointer from its press until it lets go, wherever it goes. */
export function followPointer(
  event: PointerEvent,
  handlers: { move: (at: DragMove) => void; release: (at: DragMove, moved: boolean) => void }
): void {
  event.preventDefault()
  event.stopPropagation()
  const { pointerId } = event
  const stop = new AbortController()
  const options = { signal: stop.signal }
  const read = (from: PointerEvent): DragMove => ({
    x: from.clientX,
    y: from.clientY,
    at: from.timeStamp
  })
  let moved = false
  window.addEventListener(
    'pointermove',
    (move) => {
      if (move.pointerId !== pointerId) return
      moved ||= Math.hypot(move.clientX - event.clientX, move.clientY - event.clientY) > 5
      if (moved) handlers.move(read(move))
    },
    options
  )
  const release = (up: PointerEvent): void => {
    if (up.pointerId !== pointerId) return
    stop.abort()
    handlers.release(read(up), moved)
  }
  window.addEventListener('pointerup', release, options)
  window.addEventListener('pointercancel', release, options)
}
