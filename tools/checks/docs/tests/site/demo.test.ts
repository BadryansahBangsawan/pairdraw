import { describe, expect, test } from 'bun:test'

import { BRAND, contrast, SWATCHES, tryPaint } from '#docs-config/theme/landing/demo/palette'
import { MIN_BOX, planScene } from '#docs-config/theme/landing/demo/plan'
import type { DemoNode } from '#docs-config/theme/landing/demo/scene'
import { spring } from '#docs-config/theme/landing/motion/spring'
import { advance, homeward, type Ball } from '#docs-config/theme/landing/motion/throw'

const SIZES = [
  [296, 470],
  [250, 520],
  [640, 320],
  [900, 420],
  [260, 250],
  [MIN_BOX.width, MIN_BOX.height],
  [1200, 700],
  [130, 800],
  [900, 100]
] as const

const texts = (nodes: DemoNode[]): DemoNode[] =>
  nodes.flatMap((node) => [...(node.kind === 'text' ? [node] : []), ...texts(node.children ?? [])])

describe('what the agent draws in a box', () => {
  test.each(SIZES)('fits a box of %i by %i, outline first', (width, height) => {
    const plan = planScene(width, height)
    expect(plan.blocks.length).toBeGreaterThan(0)
    for (const { outline, node } of plan.blocks) {
      expect(outline.width).toBeGreaterThan(0)
      expect(outline.height).toBeGreaterThan(0)
      expect(outline.x).toBeGreaterThanOrEqual(0)
      expect(outline.x + outline.width).toBeLessThanOrEqual(width + 0.5)
      expect(outline.y).toBeLessThan(height)
      expect([node.x, node.y]).toEqual([outline.x, outline.y])
    }
  })

  test('is a phone screen in a tall box and a banner in a wide one', () => {
    expect(planScene(296, 470).shape).toBe('screen')
    expect(planScene(900, 420).shape).toBe('banner')
    expect(planScene(260, 250).shape).toBe('card')
    expect(texts(planScene(296, 470).blocks.map((b) => b.node)).map((n) => n.text)).toContain(
      'Kopi Senja'
    )
  })

  test('grows its rows with the box', () => {
    const few = planScene(300, 480).blocks.length
    expect(planScene(300, 1100).blocks.length).toBeGreaterThan(few)
  })
})

describe('the rules a colour must keep', () => {
  test('contrast follows WCAG', () => {
    expect(contrast('#000000', '#FFFFFF')).toBeCloseTo(21, 5)
    expect(contrast('#777777', '#FFFFFF')).toBeCloseTo(4.48, 2)
  })

  test('the brand itself keeps them', () => {
    for (const role of ['main', 'button', 'paper'] as const) {
      expect(tryPaint(BRAND, role, BRAND[role]).ok).toBe(true)
    }
  })

  test('night takes the place of the green, and everything that used it follows', () => {
    const result = tryPaint(BRAND, 'main', SWATCHES.night)
    expect(result.ok && result.palette.main).toBe(SWATCHES.night)
    expect(result.ok && result.palette.button).toBe(BRAND.button)
  })

  test('a colour its text cannot be read on is refused, with the number', () => {
    const result = tryPaint(BRAND, 'main', SWATCHES.lamp)
    expect(result.ok).toBe(false)
    expect(!result.ok && result.ratio).toBeLessThan(4.5)
    expect(tryPaint(BRAND, 'paper', SWATCHES.night).ok).toBe(false)
  })

  test('every swatch fits somewhere and is refused somewhere, or the game is dull', () => {
    for (const hex of [SWATCHES.caramel, SWATCHES.lamp, SWATCHES.matcha, SWATCHES.night]) {
      const verdicts = (['main', 'button', 'paper'] as const).map(
        (role) => tryPaint(BRAND, role, hex).ok
      )
      expect(new Set(verdicts).size).toBe(2)
    }
  })
})

describe('a thrown colour', () => {
  const area = { width: 1440, height: 900 }
  const run = (ball: Ball, frames: number) => {
    let now = ball
    for (let i = 0; i < frames; i++) now = advance(now, 1 / 60, area)
    return now
  }

  test('flies on, slows down and stays on the canvas', () => {
    const start: Ball = { x: 300, y: 600, vx: 1800, vy: -900, radius: 60 }
    const soon = run(start, 6)
    expect(soon.x).toBeGreaterThan(400)
    const late = run(start, 400)
    expect(Math.hypot(late.vx, late.vy)).toBeLessThan(5)
    expect(late.x).toBeLessThanOrEqual(area.width - 60)
    expect(late.x).toBeGreaterThanOrEqual(60)
  })

  test('bounces off an edge', () => {
    const hit = run({ x: 1350, y: 400, vx: 1500, vy: 0, radius: 60 }, 4)
    expect(hit.vx).toBeLessThan(0)
  })

  test('comes home when nothing takes it, at any frame rate', () => {
    for (const fps of [30, 60, 120]) {
      let ball: Ball = { x: 1000, y: 200, vx: 900, vy: 0, radius: 60 }
      for (let i = 0; i < fps * 4; i++) ball = homeward(ball, { x: 300, y: 600 }, 1 / fps)
      expect(Math.hypot(ball.x - 300, ball.y - 600)).toBeLessThan(1)
    }
  })
})

test('a spring settles on its target even after a long pause', () => {
  let state = { value: 0, velocity: 0 }
  for (let i = 0; i < 40; i++) state = spring(state, 100, 0.25)
  expect(state.value).toBeCloseTo(100, 0)
})
