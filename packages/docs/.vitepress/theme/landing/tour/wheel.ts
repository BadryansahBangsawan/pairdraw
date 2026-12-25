/** Pixels of scrolling that make a step. */
const THRESHOLD = 36
/** Silence that ends a gesture; a trackpad's glide sends events far closer together. */
const REST_MS = 150
/** After a step, how long the rest of the same gesture is swallowed at least. */
const HOLD_MS = 900

/**
 * Turns wheel events into steps between stops: one gesture is one step, however long its glide.
 * A push that is clearly stronger than the glide counts as a new gesture.
 */
export function createWheelStepper(): (delta: number, at: number) => -1 | 0 | 1 {
  let sum = 0
  let last = -Infinity
  let steppedAt = -Infinity
  let spent = false
  let faintest = Infinity

  return (delta, at) => {
    const rested = at - last > REST_MS
    last = at
    if (rested) {
      sum = 0
      spent = false
    }
    const strength = Math.abs(delta)
    if (spent) {
      const pushed = strength > THRESHOLD && strength > faintest * 2
      faintest = Math.min(faintest, strength)
      if (at - steppedAt < HOLD_MS || !pushed) return 0
      sum = 0
      spent = false
    }
    if (at - steppedAt < HOLD_MS) return 0
    if (Math.sign(delta) !== Math.sign(sum)) sum = 0
    sum += delta
    if (Math.abs(sum) < THRESHOLD) return 0
    const direction = sum > 0 ? 1 : -1
    sum = 0
    spent = true
    faintest = strength
    steppedAt = at
    return direction
  }
}
