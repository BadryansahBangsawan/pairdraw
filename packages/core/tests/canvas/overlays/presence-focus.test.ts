import { describe, expect, test } from 'bun:test'

import {
  NO_FOCUS,
  focusOutlines,
  nextFocus,
  type FocusTransition
} from '#core/canvas/overlays/presence'

const first = { x: 10, y: 10, width: 100, height: 50 }
const second = { x: 200, y: 80, width: 60, height: 30 }

function moved(focus: FocusTransition, now: number, pulse = false) {
  return focusOutlines(focus, pulse, now).map(({ rect, alpha }) => ({ rect, alpha }))
}

/** The replaced outline's alpha, which fades independently of the current one's pulse. */
function fading(focus: FocusTransition, now: number) {
  return moved(focus, now, true).find(({ rect }) => rect !== focus.current)
}

describe('the outline of the element being written', () => {
  test('a new outline takes over, and the one it replaced fades out over 200 ms', () => {
    let focus = nextFocus(NO_FOCUS, first, 0)
    expect(focus).toEqual({ current: first, previous: null, since: 0 })
    expect(moved(focus, 0)).toEqual([{ rect: first, alpha: 0.75 }])

    focus = nextFocus(focus, second, 500)
    expect(focus).toEqual({ current: second, previous: first, since: 500 })
    expect(fading(focus, 500)).toEqual({ rect: first, alpha: 0.75 })
    expect(fading(focus, 600)).toEqual({ rect: first, alpha: 0.375 })
    // The replaced outline is gone, never left faded on the canvas.
    expect(fading(focus, 700)).toBeUndefined()
    expect(moved(focus, 700, true).map(({ rect }) => rect)).toEqual([second])
  })

  test('the same element keeps its outline rather than fading it against itself', () => {
    const focus = nextFocus(nextFocus(NO_FOCUS, first, 0), { ...first }, 400)
    expect(focus).toEqual({ current: first, previous: null, since: 0 })
  })

  test('the newest outline pulses between soft and full when motion is allowed', () => {
    const focus = nextFocus(NO_FOCUS, first, 0)
    const alphas = [0, 300, 600, 900].map(
      (now) => focusOutlines(focus, true, now)[0]?.alpha ?? 0
    )
    expect(Math.min(...alphas)).toBeGreaterThanOrEqual(0.35)
    expect(Math.max(...alphas)).toBeLessThanOrEqual(1)
    expect(new Set(alphas).size).toBeGreaterThan(1)
  })

  test('reduced motion keeps only the newest outline, with no fading previous outline', () => {
    const focus = nextFocus(nextFocus(NO_FOCUS, first, 0), second, 500)
    expect(moved(focus, 500)).toEqual([{ rect: second, alpha: 0.75 }])
    expect(moved(focus, 520)).toEqual([{ rect: second, alpha: 0.75 }])
  })

  test('nothing focused draws nothing, and a cleared focus clears at once', () => {
    expect(moved(NO_FOCUS, 0)).toEqual([])
    expect(nextFocus(nextFocus(NO_FOCUS, first, 0), undefined, 10)).toEqual(NO_FOCUS)
  })
})
