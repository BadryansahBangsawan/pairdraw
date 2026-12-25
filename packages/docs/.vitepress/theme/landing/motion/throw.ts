import type { Vector } from '@pairdraw/scene-graph/primitives'

import { spring, type SpringForce } from './spring'

/** A thrown colour: its middle, its speed in pixels a second, and its radius. */
export interface Ball {
  x: number
  y: number
  vx: number
  vy: number
  radius: number
}

/** The share of its speed a ball keeps after a second of flight. */
const GLIDE = 0.045
/** The share it keeps after an edge. */
const BOUNCE = 0.62
const HOME: SpringForce = { stiffness: 150, damping: 17 }

function edge(at: number, speed: number, low: number, high: number): [number, number] {
  if (high <= low) return [low, 0]
  if (at < low) return [Math.min(low + (low - at) * BOUNCE, high), Math.abs(speed) * BOUNCE]
  if (at > high) return [Math.max(high - (at - high) * BOUNCE, low), -Math.abs(speed) * BOUNCE]
  return [at, speed]
}

/** One frame of free flight inside the canvas. */
export function advance(
  ball: Ball,
  seconds: number,
  area: { width: number; height: number }
): Ball {
  const kept = GLIDE ** seconds
  // The distance covered while slowing down, so the path does not depend on the frame rate.
  const covered = (1 - kept) / -Math.log(GLIDE)
  const { radius } = ball
  const [x, vx] = edge(ball.x + ball.vx * covered, ball.vx * kept, radius, area.width - radius)
  const [y, vy] = edge(ball.y + ball.vy * covered, ball.vy * kept, radius, area.height - radius)
  return { x, y, vx, vy, radius }
}

/** One frame of the way back to where the ball lies. */
export function homeward(ball: Ball, home: Vector, seconds: number): Ball {
  const x = spring({ value: ball.x, velocity: ball.vx }, home.x, seconds, HOME)
  const y = spring({ value: ball.y, velocity: ball.vy }, home.y, seconds, HOME)
  return { x: x.value, y: y.value, vx: x.velocity, vy: y.velocity, radius: ball.radius }
}

export function speedOf(ball: Ball): number {
  return Math.hypot(ball.vx, ball.vy)
}
