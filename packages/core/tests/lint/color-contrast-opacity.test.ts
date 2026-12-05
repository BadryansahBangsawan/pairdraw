import { describe, expect, test } from 'bun:test'

import { SceneGraph } from '@pairdraw/scene-graph'
import { parseColor } from '@pairdraw/scene-graph/color'

import { createLinter } from '#core/lint'

function lintContrast(graph: SceneGraph, pageId: string) {
  return createLinter({
    rules: ['color-contrast'],
    config: { rules: { 'color-contrast': 'error' } }
  }).lintGraph(graph, [pageId])
}

describe('color-contrast with layer opacity', () => {
  test('flags text whose own low opacity reduces effective contrast below WCAG AA', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const frame = graph.createNode('FRAME', page.id, {
      name: 'Card',
      width: 200,
      height: 100,
      fills: [{ type: 'SOLID', color: parseColor('#FFFFFF'), opacity: 1, visible: true }]
    })
    const text = graph.createNode('TEXT', frame.id, {
      name: 'Faded',
      text: 'Barely visible',
      fontSize: 16,
      width: 120,
      height: 24,
      opacity: 0.1,
      fills: [{ type: 'SOLID', color: parseColor('#000000'), opacity: 1, visible: true }]
    })

    const result = lintContrast(graph, page.id)
    expect(result.messages).toHaveLength(1)
    expect(result.messages[0]?.nodeId).toBe(text.id)
  })

  test('accounts for parent frame opacity when compositing the backdrop', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    // Dark outer backdrop (#000000), white inner card at 0.1 opacity -> effective backdrop ~#1A1A1A.
    const outer = graph.createNode('FRAME', page.id, {
      name: 'Dark Backdrop',
      width: 200,
      height: 100,
      fills: [{ type: 'SOLID', color: parseColor('#000000'), opacity: 1, visible: true }]
    })
    const inner = graph.createNode('FRAME', outer.id, {
      name: 'Translucent Overlay',
      width: 200,
      height: 100,
      opacity: 0.1,
      fills: [{ type: 'SOLID', color: parseColor('#FFFFFF'), opacity: 1, visible: true }]
    })
    // Black text on ~#1A1A1A effective backdrop has ~1.1:1 contrast, well below 4.5:1.
    const text = graph.createNode('TEXT', inner.id, {
      name: 'Unreadable',
      text: 'Dark on dark',
      fontSize: 16,
      width: 120,
      height: 24,
      fills: [{ type: 'SOLID', color: parseColor('#000000'), opacity: 1, visible: true }]
    })

    const result = lintContrast(graph, page.id)
    expect(result.messages).toHaveLength(1)
    expect(result.messages[0]?.nodeId).toBe(text.id)
  })
})

function frame(
  graph: SceneGraph,
  parentId: string,
  props: Parameters<SceneGraph['createNode']>[2]
) {
  return graph.createNode('FRAME', parentId, { width: 200, height: 100, ...props })
}

function solidFill(hex: string) {
  return [{ type: 'SOLID' as const, color: parseColor(hex), opacity: 1, visible: true }]
}

function label(graph: SceneGraph, parentId: string, hex: string, props = {}) {
  return graph.createNode('TEXT', parentId, {
    name: 'Label',
    text: 'Label',
    fontSize: 16,
    width: 120,
    height: 24,
    fills: solidFill(hex),
    ...props
  })
}

describe('color-contrast composites layer opacity as the canvas renders it', () => {
  test('keeps the ratio of a fully opaque design', () => {
    // #777777 on #FFFFFF: L(0x77) = ((0x77/255 + 0.055) / 1.055)^2.4 = 0.1845,
    // (1 + 0.05) / (0.1845 + 0.05) = 4.477, reported as 4.47 (truncated).
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const card = frame(graph, page.id, { fills: solidFill('#FFFFFF') })
    const text = label(graph, card.id, '#777777')

    const result = lintContrast(graph, page.id)

    expect(result.messages.map((m) => m.nodeId)).toEqual([text.id])
    expect(result.messages[0]?.data).toMatchObject({
      ratio: 4.47,
      foreground: '#777777',
      background: '#FFFFFF'
    })
  })

  test('fades a frame and its text together, as one layer', () => {
    // The white frame at 50% holds the black text. The canvas draws the frame's content (black
    // text on white) and then fades it by half over the black frame below: the text pixel is
    // #000000 and the background around it #808080. L(0.5) = 0.2140, (0.214 + 0.05) / 0.05 = 5.28.
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const outer = frame(graph, page.id, { fills: solidFill('#000000') })
    const inner = frame(graph, outer.id, { fills: solidFill('#FFFFFF'), opacity: 0.5 })
    label(graph, inner.id, '#000000')

    expect(lintContrast(graph, page.id).messages).toEqual([])
  })

  test('fades an opaque card by the opacity of a frame above it', () => {
    // An opaque white card inside a fill-less frame at 10% over black: the card shows as
    // 0.1 * white over black = #1A1A1A, and the black text on it stays #000000.
    // L(0.1) = 0.0100, (0.0100 + 0.05) / 0.05 = 1.20.
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const outer = frame(graph, page.id, { fills: solidFill('#000000') })
    const faded = frame(graph, outer.id, { fills: [], opacity: 0.1 })
    const card = frame(graph, faded.id, { fills: solidFill('#FFFFFF') })
    const text = label(graph, card.id, '#000000')

    const result = lintContrast(graph, page.id)

    expect(result.messages.map((m) => m.nodeId)).toEqual([text.id])
    expect(result.messages[0]?.data).toMatchObject({
      ratio: 1.2,
      foreground: '#000000',
      background: '#1A1A1A'
    })
  })

  test('fades a layer under the text by the opacity of the frame holding both', () => {
    // Same as above with the white card as a rectangle painted before the text.
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const outer = frame(graph, page.id, { fills: solidFill('#000000') })
    const faded = frame(graph, outer.id, { fills: [], opacity: 0.1 })
    graph.createNode('RECTANGLE', faded.id, {
      width: 200,
      height: 100,
      fills: solidFill('#FFFFFF')
    })
    const text = label(graph, faded.id, '#000000')

    const result = lintContrast(graph, page.id)

    expect(result.messages.map((m) => m.nodeId)).toEqual([text.id])
    expect(result.messages[0]?.data).toMatchObject({ foreground: '#000000', background: '#1A1A1A' })
  })

  test('reports a translucent top-level frame whose text fails over anything behind it', () => {
    // #777777 text in a white frame at 90% with nothing in the design under the frame. Whatever
    // shows through (b), the text pixel is 0.9 * 0x77/255 + 0.1b and the background 0.9 + 0.1b.
    // Over black: #6B6B6B on #E6E6E6, L = 0.1473 and 0.7874, ratio 4.24.
    // Over white: #858585 on #FFFFFF, L = 0.2330 and 1, ratio 3.71. Both fail 4.5:1.
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const card = frame(graph, page.id, { fills: solidFill('#FFFFFF'), opacity: 0.9 })
    const text = label(graph, card.id, '#777777')

    const result = lintContrast(graph, page.id)

    expect(result.messages.map((m) => m.nodeId)).toEqual([text.id])
    expect(result.messages[0]?.data?.ratio).toBe(4.24)
  })

  test('skips text that is not drawn', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const card = frame(graph, page.id, { fills: solidFill('#FFFFFF') })
    label(graph, card.id, '#FFFFFF', { opacity: 0 })

    expect(lintContrast(graph, page.id).messages).toEqual([])
  })
})

// Binding a translucent color variable stores its alpha as the paint's opacity (color alpha 1),
// and the canvas draws the paint at that opacity once.
describe('color-contrast with a translucent color variable bound to a paint', () => {
  test('counts a bound scrim behind the text once', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const colors = graph.createCollection('Colors')
    const scrim = graph.createVariable('scrim', 'COLOR', colors.id, { r: 0, g: 0, b: 0, a: 0.6 })
    const frame = graph.createNode('FRAME', page.id, {
      name: 'Page',
      width: 300,
      height: 200,
      fills: [{ type: 'SOLID', color: parseColor('#FFFFFF'), opacity: 1, visible: true }]
    })
    const card = graph.createNode('FRAME', frame.id, {
      name: 'Scrim',
      width: 200,
      height: 100,
      fills: [{ type: 'SOLID', color: parseColor('#000000'), opacity: 1, visible: true }]
    })
    graph.bindVariable(card.id, 'fills/0/color', scrim.id)
    graph.createNode('TEXT', card.id, {
      name: 'Label',
      text: 'On scrim',
      fontSize: 16,
      width: 120,
      height: 24,
      fills: [{ type: 'SOLID', color: parseColor('#FFFFFF'), opacity: 1, visible: true }]
    })

    // Black at 0.6 over white is #666666; white on #666666 is 5.74:1, above AA.
    expect(lintContrast(graph, page.id).messages).toEqual([])
  })

  test('counts a bound translucent text color once', () => {
    const graph = new SceneGraph()
    const page = graph.getPages()[0]
    const colors = graph.createCollection('Colors')
    const ink = graph.createVariable('ink', 'COLOR', colors.id, { r: 0, g: 0, b: 0, a: 0.7 })
    const frame = graph.createNode('FRAME', page.id, {
      name: 'Page',
      width: 300,
      height: 200,
      fills: [{ type: 'SOLID', color: parseColor('#FFFFFF'), opacity: 1, visible: true }]
    })
    const text = graph.createNode('TEXT', frame.id, {
      name: 'Body',
      text: 'Ink at 70%',
      fontSize: 16,
      width: 120,
      height: 24,
      fills: [{ type: 'SOLID', color: parseColor('#000000'), opacity: 1, visible: true }]
    })
    graph.bindVariable(text.id, 'fills/0/color', ink.id)

    // Black at 0.7 over white is #4D4D4D; on white that is about 8.4:1, above AA.
    expect(lintContrast(graph, page.id).messages).toEqual([])
  })
})
