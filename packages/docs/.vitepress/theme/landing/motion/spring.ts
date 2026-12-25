export interface Spring {
  value: number
  velocity: number
}

export interface SpringForce {
  stiffness: number
  damping: number
}

/** Small steps keep a stiff spring stable when a frame comes late. */
const STEP = 1 / 240
const LONGEST = 0.25

/** Moves a spring towards `target` for `seconds`. */
export function spring(
  state: Spring,
  target: number,
  seconds: number,
  { stiffness, damping }: SpringForce = { stiffness: 260, damping: 22 }
): Spring {
  let { value, velocity } = state
  for (let left = Math.min(seconds, LONGEST); left > 0; left -= STEP) {
    const dt = Math.min(left, STEP)
    velocity += (stiffness * (target - value) - damping * velocity) * dt
    value += velocity * dt
  }
  return { value, velocity }
}

export function resting(state: Spring, target: number, within = 0.05): boolean {
  return Math.abs(state.value - target) < within && Math.abs(state.velocity) < within * 20
}
