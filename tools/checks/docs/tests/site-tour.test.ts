import { describe, expect, test } from 'bun:test'

import { flight, nearestStop, restCamera } from '#docs-config/theme/landing/tour/camera'
import { STOPS, stopFromHash, stopHash } from '#docs-config/theme/landing/tour/stops'
import { createWheelStepper } from '#docs-config/theme/landing/tour/wheel'

const VIEW = { width: 1440, height: 900 }

describe('the six stops', () => {
  test('each have an address that opens them', () => {
    expect(STOPS.map((stop) => stop.id)).toEqual([
      'draw',
      'rewind',
      'colour',
      'plug-in',
      'files',
      'get-it'
    ])
    for (const [index] of STOPS.entries()) expect(stopFromHash(stopHash(index))).toBe(index)
  })

  test('an unknown or damaged address opens the first', () => {
    expect(stopFromHash('')).toBe(0)
    expect(stopFromHash('#nothing')).toBe(0)
    expect(stopFromHash('#%E0%A4%A')).toBe(0)
  })
})

describe('the camera', () => {
  test('starts and ends a flight exactly on its stops, at full size', () => {
    expect(flight(0, 1, 0, VIEW)).toEqual(restCamera(0, VIEW))
    expect(flight(0, 1, 1, VIEW)).toEqual(restCamera(1, VIEW))
    expect(restCamera(3, VIEW).zoom).toBe(1)
  })

  test('pulls back in the middle, so both stops are seen on the way', () => {
    const middle = flight(0, 1, 0.5, VIEW)
    expect(middle.zoom).toBeLessThan(0.7)
    expect(middle.zoom).toBeGreaterThan(0.2)
  })

  test('no two stops lie on each other', () => {
    for (const [a] of STOPS.entries()) {
      for (const [b] of STOPS.entries()) {
        if (a === b) continue
        const from = restCamera(a, VIEW)
        const to = restCamera(b, VIEW)
        expect(
          Math.abs(from.x - to.x) >= VIEW.width || Math.abs(from.y - to.y) >= VIEW.height
        ).toBe(true)
      }
    }
  })

  test('let go after a drag, it settles on the nearest stop', () => {
    const { x, y } = restCamera(2, VIEW)
    expect(nearestStop({ x: x + 200, y: y - 150, zoom: 1 }, VIEW)).toBe(2)
  })
})

describe('the wheel', () => {
  test('one gesture with its long tail is one step', () => {
    const wheel = createWheelStepper()
    const steps = Array.from({ length: 60 }, (_, i) =>
      wheel(Math.max(120 - i * 2, 1), 1000 + i * 16)
    )
    expect(steps.filter((step) => step !== 0)).toEqual([1])
  })

  test('a new gesture after a rest steps again, also the other way', () => {
    const wheel = createWheelStepper()
    expect(wheel(100, 1000)).toBe(1)
    expect(wheel(100, 2200)).toBe(1)
    expect(wheel(-100, 3400)).toBe(-1)
  })

  test('small touches of a trackpad add up before they step', () => {
    const wheel = createWheelStepper()
    expect(wheel(8, 1000)).toBe(0)
    expect([1016, 1032, 1048, 1064, 1080].map((at) => wheel(8, at)).includes(1)).toBe(true)
  })
})
