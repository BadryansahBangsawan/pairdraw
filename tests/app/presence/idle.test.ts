import { describe, expect, test } from 'bun:test'

import {
  CURSOR_FLOAT_PERIOD_MS,
  CURSOR_FLOAT_RAMP_MS,
  CURSOR_IDLE_MS,
  cursorDots,
  cursorFloat,
  cursorStatus,
  isCursorIdle
} from '@/app/presence/idle'

describe('a resting agent cursor', () => {
  test('is idle only after the full wait', () => {
    expect(isCursorIdle(CURSOR_IDLE_MS - 1)).toBe(false)
    expect(isCursorIdle(CURSOR_IDLE_MS)).toBe(true)
  })

  test('floats inside one horizontal and two vertical pixels, from rest', () => {
    expect(cursorFloat(0)).toEqual({ x: 0, y: 0 })
    let widest = 0
    let tallest = 0
    for (let phase = 0; phase <= CURSOR_FLOAT_PERIOD_MS * 2; phase += 10) {
      const { x, y } = cursorFloat(phase)
      expect(Math.abs(x)).toBeLessThanOrEqual(1 + 1e-9)
      expect(Math.abs(y)).toBeLessThanOrEqual(2 + 1e-9)
      widest = Math.max(widest, Math.abs(x))
      tallest = Math.max(tallest, Math.abs(y))
    }
    expect(widest).toBeCloseTo(1)
    expect(tallest).toBeCloseTo(2)
  })

  test('eases in over its ramp, and an early frame moves less than a settled one', () => {
    expect(Math.abs(cursorFloat(CURSOR_FLOAT_RAMP_MS / 2).y)).toBeLessThan(
      Math.abs(cursorFloat(CURSOR_FLOAT_RAMP_MS).y)
    )
  })

  test('holds still under reduced motion', () => {
    expect(cursorFloat(900, false)).toEqual({ x: 0, y: 0 })
    expect(cursorStatus('Writing', 900, false)).toBe('Writing…')
  })

  test('climbs its dots one by one, then starts again', () => {
    expect(cursorDots(0, true)).toBe('.')
    expect(cursorDots(399, true)).toBe('.')
    expect(cursorDots(400, true)).toBe('..')
    expect(cursorDots(800, true)).toBe('...')
    expect(cursorDots(1200, true)).toBe('.')
    expect(cursorStatus('Placing image', 800, true)).toBe('Placing image...')
  })
})
