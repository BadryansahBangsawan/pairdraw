import { describe, expect, test } from 'bun:test'

import { FigmaAPI } from '#core/figma-api'
import { SceneGraph } from '@pairdraw/scene-graph'

describe('absolute auto-layout child hugging when its parent resizes', () => {
  test('a stretched absolute wrapping overlay keeps its reflowed Hug height instead of reverting to its stale height', () => {
    const figma = new FigmaAPI(new SceneGraph())
    const parent = figma.createFrame()
    parent.layoutMode = 'HORIZONTAL'
    parent.layoutSizingHorizontal = 'HUG'
    parent.layoutSizingVertical = 'FIXED'
    parent.resize(100, 100)

    const content = figma.createRectangle()
    content.resize(100, 40)
    parent.appendChild(content)
    expect(parent.width).toBe(100)

    const overlay = figma.createFrame()
    parent.appendChild(overlay)
    overlay.layoutPositioning = 'ABSOLUTE'
    overlay.x = 0
    overlay.y = 0
    overlay.layoutMode = 'HORIZONTAL'
    overlay.layoutWrap = 'WRAP'
    overlay.itemSpacing = 10
    overlay.counterAxisSpacing = 0
    overlay.layoutSizingHorizontal = 'FIXED'
    overlay.layoutSizingVertical = 'HUG'
    overlay.resize(100, 40)
    overlay.constraints = { horizontal: 'STRETCH', vertical: 'MIN' }

    const first = figma.createRectangle()
    first.resize(60, 20)
    const second = figma.createRectangle()
    second.resize(60, 20)
    overlay.appendChild(first)
    overlay.appendChild(second)

    // At width 100, two 60px chips wrap onto two rows (total height 40).
    expect([overlay.width, overlay.height]).toEqual([100, 40])
    expect([first.y, second.y]).toEqual([0, 20])

    // Widening the parent stretches the overlay to 180px so both chips fit on one row (height 20).
    content.resize(180, 40)
    expect(parent.width).toBe(180)
    expect(overlay.width).toBe(180)
    expect([first.y, second.y]).toEqual([0, 0])
    expect(overlay.height).toBe(20)
  })
})
