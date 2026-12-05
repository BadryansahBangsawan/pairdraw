import { describe, expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'

import { FigmaAPI } from '#core/figma-api'

describe('absolute auto-layout child hugging when its parent resizes', () => {
  test('a stretched absolute wrapping overlay with HUG height keeps its reflowed height', () => {
    const graph = new SceneGraph()
    const figma = new FigmaAPI(graph)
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
    overlay.resize(100, 40)
    overlay.layoutSizingHorizontal = 'FIXED'
    overlay.layoutSizingVertical = 'HUG'
    overlay.constraints = { horizontal: 'STRETCH', vertical: 'MIN' }

    const first = figma.createRectangle()
    first.resize(60, 20)
    const second = figma.createRectangle()
    second.resize(60, 20)
    overlay.appendChild(first)
    overlay.appendChild(second)

    expect([overlay.width, overlay.height]).toEqual([100, 40])
    expect([first.y, second.y]).toEqual([0, 20])
    expect(graph.getNode(overlay.id)?.counterAxisSizing).toBe('HUG')

    // Widening the parent stretches the overlay to 180px so both chips fit on one row (height 20).
    content.resize(180, 40)
    expect(parent.width).toBe(180)
    expect(overlay.width).toBe(180)
    expect([first.y, second.y]).toEqual([0, 0])
    expect(overlay.height).toBe(20)
  })
})
