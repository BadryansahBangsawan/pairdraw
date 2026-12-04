/** How long an agent's cursor stays still before its label shows it is working. */
export const CURSOR_IDLE_MS = 1200
/** One slow loop of the float, which keeps a working agent's cursor from looking frozen. */
export const CURSOR_FLOAT_PERIOD_MS = 2400
/** How long the float takes to grow from rest, so it never starts with a jump. */
export const CURSOR_FLOAT_RAMP_MS = 300
/** How long the float takes to settle when the agent moves again. */
export const CURSOR_FLOAT_STOP_MS = 250
/** How long each of the label's climbing dots shows. */
export const CURSOR_STATUS_STEP_MS = 400
/** A frame near 30 fps, enough for a slow drift without waking the canvas at display rate. */
export const CURSOR_FLOAT_FRAME_MS = 33

/** The float's reach, in screen pixels: a little wider vertically, as a held cursor breathes. */
const FLOAT_X = 1
const FLOAT_Y = 2

export interface FloatOffset {
  x: number
  y: number
}

export const NO_FLOAT: FloatOffset = { x: 0, y: 0 }

/** The cursor has not moved for long enough to read as working rather than stuck. */
export function isCursorIdle(elapsed: number): boolean {
  return elapsed >= CURSOR_IDLE_MS
}

/**
 * Where the float is `phase` ms into its loop, in screen pixels. It grows from rest over the
 * ramp, follows a bounded loop, and is still under reduced motion.
 */
export function cursorFloat(phase: number, animate = true): FloatOffset {
  if (!animate) return NO_FLOAT
  const t = Math.max(0, phase)
  const ramp = Math.min(1, t / CURSOR_FLOAT_RAMP_MS)
  const angle = (t / CURSOR_FLOAT_PERIOD_MS) * 2 * Math.PI
  return { x: Math.sin(angle) * FLOAT_X * ramp, y: Math.cos(angle) * FLOAT_Y * ramp }
}

/** The climbing dots after an activity word: `.`, `..`, `...`, then again from one. */
export function cursorDots(idleFor: number, animate: boolean): string {
  if (!animate) return '…'
  const step = Math.floor(Math.max(0, idleFor) / CURSOR_STATUS_STEP_MS) % 3
  return '.'.repeat(step + 1)
}

/** What an agent's label says while its cursor rests: its activity and the climbing dots. */
export function cursorStatus(activity: string, idleFor: number, animate: boolean): string {
  return `${activity}${cursorDots(idleFor, animate)}`
}
