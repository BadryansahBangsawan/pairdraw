import type {
  PrototypeCubicBezier,
  PrototypeEasingType,
  PrototypeSpring
} from '@pairdraw/scene-graph'
import {
  DEFAULT_PROTOTYPE_EASING,
  PROTOTYPE_EASING_CURVES,
  PROTOTYPE_SPRING_PRESETS
} from '@pairdraw/scene-graph/constants'

/** Bisection steps that solve a curve's x for its t; 32 halvings are far below a pixel. */
const BISECTION_STEPS = 32

function bezier(t: number, p1: number, p2: number): number {
  return 3 * (1 - t) * (1 - t) * t * p1 + 3 * (1 - t) * t * t * p2 + t * t * t
}

/** How a transition's easing plays: its type and the data a custom type needs. */
export interface EasingPlayback {
  curve?: PrototypeCubicBezier
  spring?: PrototypeSpring
  /** The transition's length in seconds; a spring settles over it. */
  duration?: number
}

function springAt(spring: PrototypeSpring, progress: number, duration: number): number {
  const time = progress * duration
  const { mass, stiffness, damping, initialVelocity } = spring
  if (mass <= 0 || stiffness <= 0) return progress
  const omega = Math.sqrt(stiffness / mass)
  const zeta = damping / (2 * Math.sqrt(stiffness * mass))
  if (zeta < 1) {
    const damped = omega * Math.sqrt(1 - zeta * zeta)
    return (
      1 -
      Math.exp(-zeta * omega * time) *
        (Math.cos(damped * time) +
          ((zeta * omega + initialVelocity) / damped) * Math.sin(damped * time))
    )
  }
  if (zeta === 1) return 1 - Math.exp(-omega * time) * (1 + (omega + initialVelocity) * time)
  // Overdamped: two real roots, not the critical-damping approximation.
  const root = omega * Math.sqrt(zeta * zeta - 1)
  const r1 = -zeta * omega + root
  const r2 = -zeta * omega - root
  const e1 = Math.exp(r1 * time)
  const e2 = Math.exp(r2 * time)
  return 1 + (r2 * e1 - r1 * e2) / (r1 - r2) + (initialVelocity * (e1 - e2)) / (r1 - r2)
}

/**
 * How far along a transition eased by `easing` is at `progress` of its time, from 0 to 1; no
 * easing eases as Figma's default does. The player and a recording both read it, so they move
 * alike. A spring plays its damped-oscillator solution over the transition's own duration, which
 * Figma exposes beside the spring in the transition panel.
 */
export function easingAt(
  easing: PrototypeEasingType | undefined,
  progress: number,
  playback: EasingPlayback = {}
): number {
  if (progress <= 0) return 0
  if (progress >= 1) return 1
  const type = easing ?? DEFAULT_PROTOTYPE_EASING
  if (type === 'CUSTOM_SPRING' || type in PROTOTYPE_SPRING_PRESETS) {
    const spring =
      type === 'CUSTOM_SPRING'
        ? (playback.spring ?? PROTOTYPE_SPRING_PRESETS.GENTLE)
        : PROTOTYPE_SPRING_PRESETS[type as keyof typeof PROTOTYPE_SPRING_PRESETS]
    return springAt(spring, progress, playback.duration ?? 0.45)
  }
  const curve = type === 'CUSTOM_CUBIC_BEZIER' && playback.curve ? playback.curve : undefined
  const DEFAULT_CURVE =
    PROTOTYPE_EASING_CURVES[DEFAULT_PROTOTYPE_EASING] ?? ([0, 0, 0.58, 1] as const)
  const [x1, y1, x2, y2] = curve
    ? [curve.x1, curve.y1, curve.x2, curve.y2]
    : (PROTOTYPE_EASING_CURVES[type] ?? DEFAULT_CURVE)
  if (x1 === y1 && x2 === y2) return progress
  // x(t) rises monotonically, so bisection finds the t whose x is `progress`.
  let low = 0
  let high = 1
  for (let index = 0; index < BISECTION_STEPS; index++) {
    const middle = (low + high) / 2
    if (bezier(middle, x1, x2) < progress) low = middle
    else high = middle
  }
  return bezier((low + high) / 2, y1, y2)
}

/** `easing` as a CSS timing function, for a transition the browser animates. */
export function easingCSS(
  easing: PrototypeEasingType | undefined,
  curve?: PrototypeCubicBezier
): string {
  if (easing === 'CUSTOM_CUBIC_BEZIER' && curve)
    return `cubic-bezier(${curve.x1}, ${curve.y1}, ${curve.x2}, ${curve.y2})`
  // The app baseline predates CSS `linear()` (Chrome 111, Safari 16.4), so a spring dissolve
  // snapshot eases out instead of sampling the physical curve; documented on the roadmap.
  if (easing === 'CUSTOM_SPRING' || (easing !== undefined && easing in PROTOTYPE_SPRING_PRESETS))
    return 'ease-out'
  const points =
    PROTOTYPE_EASING_CURVES[easing ?? DEFAULT_PROTOTYPE_EASING] ??
    PROTOTYPE_EASING_CURVES[DEFAULT_PROTOTYPE_EASING] ??
    ([0, 0, 0.58, 1] as const)
  const [x1, y1, x2, y2] = points
  if (x1 === y1 && x2 === y2) return 'linear'
  return `cubic-bezier(${x1}, ${y1}, ${x2}, ${y2})`
}
