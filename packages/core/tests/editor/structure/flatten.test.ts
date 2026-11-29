import { afterEach, describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { createEditor } from '@pairdraw/core'
import { SkiaRenderer } from '@pairdraw/core/canvas'
import { BLACK, TRANSPARENT } from '@pairdraw/core/constants'
import { initCanvasKit } from '@pairdraw/core/io/formats/raster'
import { fontManager } from '@pairdraw/core/text'
import { vectorNetworkToPath } from '@pairdraw/core/vector'
import { parseSVGPath } from '@pairdraw/scene-graph/parse-path'

import { makeBooleanOperationPath } from '#core/canvas/boolean'
import { textNodeToOutlineLayout } from '#core/text/outlines'

const cleanups: (() => void)[] = []

// A renderer installs the shared layout text measurer until its editor is disposed; left
// installed, it measures text in later files without their fonts.
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup()
})

async function createEditorWithRenderer() {
  const ck = await initCanvasKit()
  const surface = ck.MakeSurface(200, 200)
  if (!surface) throw new Error('Could not create CanvasKit surface')
  const renderer = new SkiaRenderer(ck, surface)
  const editor = createEditor()
  editor.setCanvasKit(ck, renderer)
  cleanups.push(() => {
    editor.dispose()
    renderer.destroy()
  })
  return { editor, renderer }
}

async function loadInterRegular() {
  const data = await Bun.file('packages/core/assets/InterVariable.ttf').arrayBuffer()
  await fontManager.markLoaded('Inter', 'Regular', data)
}

async function loadInterBold() {
  const data = await Bun.file('packages/core/assets/InterVariable.ttf').arrayBuffer()
  await fontManager.markLoaded('Inter', 'Bold', data)
}

async function loadNotoSansSC() {
  const file = Bun.file('tests/fixtures/fonts/NotoSansSC-Regular.ttf')
  const text = await file.slice(0, 32).text()
  if (text.startsWith('version ')) return false
  const data = await file.arrayBuffer()
  await fontManager.markLoaded('Noto Sans SC', 'Regular', data)
  fontManager.setCJKFallbackFamily('Noto Sans SC')
  return true
}

describe('flattenSelected', () => {
  test('converts selected shapes into a vector path', async () => {
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const first = editor.graph.createNode('RECTANGLE', pageId, {
      x: 10,
      y: 20,
      width: 50,
      height: 40
    })
    const second = editor.graph.createNode('ELLIPSE', pageId, {
      x: 40,
      y: 30,
      width: 50,
      height: 40
    })

    editor.select([first.id, second.id])
    editor.flattenSelected()

    const [vectorId] = [...editor.state.selectedIds]
    const vector = editor.graph.getNode(vectorId)
    expect(vector?.type).toBe('VECTOR')
    expect(vector?.x).toBe(10)
    expect(vector?.y).toBe(20)
    expect(vector?.width).toBe(80)
    expect(vector?.height).toBe(50)
    expect(vector?.vectorNetwork?.vertices.length).toBeGreaterThan(0)
    expect(editor.graph.getNode(first.id)).toBeUndefined()
    expect(editor.graph.getNode(second.id)).toBeUndefined()
  })

  // The shape only: Figma keeps each layer's fill on its own region, which needs region fills.
  test("shapes a flattened frame by its children, leaving the frame's own area out", async () => {
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const solid = { type: 'SOLID' as const, color: BLACK, opacity: 1, visible: true }
    const frame = editor.graph.createNode('FRAME', pageId, {
      x: 20,
      y: 20,
      width: 40,
      height: 40,
      fills: [solid],
      strokes: [{ ...solid, weight: 4, align: 'INSIDE' as const }]
    })
    editor.graph.createNode('RECTANGLE', frame.id, { x: 30, y: 2, width: 8, height: 8 })

    editor.select([frame.id])
    editor.flattenSelected()

    const vector = editor.graph.getNode([...editor.state.selectedIds][0])
    expect([vector?.x, vector?.y, vector?.width, vector?.height]).toEqual([50, 22, 8, 8])
  })

  test('keeps an outside stroke as a stroke around the shape', async () => {
    const { editor } = await createEditorWithRenderer()
    const solid = { type: 'SOLID' as const, color: BLACK, opacity: 1, visible: true }
    const ellipse = editor.graph.createNode('ELLIPSE', editor.state.currentPageId, {
      width: 120,
      height: 70,
      fills: [{ ...solid, visible: false }],
      strokes: [{ ...solid, weight: 4, align: 'OUTSIDE' as const }]
    })

    editor.select([ellipse.id])
    editor.flattenSelected()

    const vector = editor.graph.getNode([...editor.state.selectedIds][0])
    const network = vector?.vectorNetwork
    if (!vector || !network) throw new Error('Expected a flattened vector')
    // One layer flattens to itself: its outline is the shape, its stroke stays a stroke, and its
    // hidden fill stays hidden rather than a stroke-shaped outline appearing.
    expect(vector.strokes).toHaveLength(1)
    expect(vector.fills[0]?.visible).toBe(false)
    expect([vector.width, vector.height]).toEqual([120, 70])
    const [path] = vectorNetworkToPath(await initCanvasKit(), network)
    expect(path?.contains(60 - vector.x, 35 - vector.y)).toBe(true)
    path?.delete()
  })

  test('outlines loaded text through the shared text outline path', async () => {
    await loadInterRegular()
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const text = editor.graph.createNode('TEXT', pageId, {
      text: 'Hi',
      fontFamily: 'Inter',
      fontWeight: 400,
      fontSize: 32,
      width: 80,
      height: 40
    })

    editor.select([text.id])
    editor.outlineTextSelected()

    const [vectorId] = [...editor.state.selectedIds]
    const vector = editor.graph.getNode(vectorId)
    expect(vector?.type).toBe('VECTOR')
    expect(vector?.name).toBe('Outline text')
    expect(vector?.vectorNetwork?.vertices.length).toBeGreaterThan(0)
    expect(editor.graph.getNode(text.id)).toBeUndefined()
  })

  test('flattens loaded text as outlines', async () => {
    await loadInterRegular()
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const text = editor.graph.createNode('TEXT', pageId, {
      text: 'Hi',
      fontFamily: 'Inter',
      fontWeight: 400,
      fontSize: 32,
      width: 80,
      height: 40
    })

    editor.select([text.id])
    editor.flattenSelected()

    const [vectorId] = [...editor.state.selectedIds]
    const vector = editor.graph.getNode(vectorId)
    expect(vector?.type).toBe('VECTOR')
    expect(vector?.vectorNetwork?.vertices.length).toBeGreaterThan(0)
    expect(editor.graph.getNode(text.id)).toBeUndefined()
  })

  // Saved glyphs draw a decoration on one baseline; outlines carry none, so lines don't matter.
  test.each(['NONE', 'UNDERLINE'] as const)(
    'flattens a list with its bullets, as the canvas draws it (%s)',
    async (textDecoration) => {
      await loadInterRegular()
      const { editor, renderer } = await createEditorWithRenderer()
      await renderer.loadFonts()
      const pageId = editor.state.currentPageId
      const text = editor.graph.createNode('TEXT', pageId, {
        x: 100,
        text: 'One\nTwo',
        fontFamily: 'Inter',
        fontWeight: 400,
        fontSize: 16,
        width: 120,
        height: 40,
        textDecoration,
        textParagraphs: [
          { listType: 'UNORDERED', indentation: 1 },
          { listType: 'UNORDERED', indentation: 1 }
        ]
      })

      editor.select([text.id])
      editor.flattenSelected()

      const [vectorId] = [...editor.state.selectedIds]
      const vector = editor.graph.getNode(vectorId)
      // The bullets sit in the first 24px of indent, left of the items' text.
      expect(vector?.x).toBeGreaterThan(106)
      expect(vector?.x).toBeLessThan(112)
    }
  )

  test('wraps loaded text style runs as outlines', async () => {
    await loadInterRegular()
    await loadInterBold()
    const editor = createEditor()
    const pageId = editor.state.currentPageId
    const text = editor.graph.createNode('TEXT', pageId, {
      text: 'Hello world',
      fontFamily: 'Inter',
      fontWeight: 400,
      fontSize: 32,
      width: 100,
      height: 100,
      styleRuns: [{ start: 6, length: 5, style: { fontWeight: 700 } }]
    })

    const layout = textNodeToOutlineLayout(text)

    expect(layout).not.toBeNull()
    expect(layout?.height).toBeGreaterThan(40)
  })

  test('flattens loaded text style runs as outlines', async () => {
    await loadInterRegular()
    await loadInterBold()
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const text = editor.graph.createNode('TEXT', pageId, {
      text: 'Hi',
      fontFamily: 'Inter',
      fontWeight: 400,
      fontSize: 32,
      width: 80,
      height: 40,
      styleRuns: [{ start: 1, length: 1, style: { fontWeight: 700, fontSize: 40 } }]
    })

    editor.select([text.id])
    editor.flattenSelected()

    const [vectorId] = [...editor.state.selectedIds]
    const vector = editor.graph.getNode(vectorId)
    expect(vector?.type).toBe('VECTOR')
    expect(vector?.vectorNetwork?.vertices.length).toBeGreaterThan(0)
  })

  test('flattens mixed Latin and CJK text with loaded fallback outlines', async () => {
    await loadInterRegular()
    const hasCJKFallback = await loadNotoSansSC()
    if (!hasCJKFallback) return
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const text = editor.graph.createNode('TEXT', pageId, {
      text: 'Hi你',
      fontFamily: 'Inter',
      fontWeight: 400,
      fontSize: 32,
      width: 120,
      height: 40
    })

    editor.select([text.id])
    editor.flattenSelected()

    const [vectorId] = [...editor.state.selectedIds]
    const vector = editor.graph.getNode(vectorId)
    expect(vector?.type).toBe('VECTOR')
    expect(vector?.vectorNetwork?.vertices.length).toBeGreaterThan(0)
  })

  test('does not flatten complex script text without shaping support', async () => {
    await loadInterRegular()
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const text = editor.graph.createNode('TEXT', pageId, {
      text: 'مرحبا',
      fontFamily: 'Inter',
      fontWeight: 400,
      fontSize: 32,
      width: 120,
      height: 40
    })

    editor.select([text.id])
    const result = editor.flattenSelected()

    expect(result).toBeNull()
    expect(editor.graph.getNode(text.id)?.type).toBe('TEXT')
  })

  test('does not flatten unsupported text nodes', async () => {
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const text = editor.graph.createNode('TEXT', pageId, {
      text: 'Nope',
      fontFamily: 'Definitely Missing Font'
    })
    const rect = editor.graph.createNode('RECTANGLE', pageId)

    editor.select([text.id, rect.id])
    const result = editor.flattenSelected()

    expect(result).toBeNull()
    expect(editor.graph.getNode(pageId)?.childIds).toEqual([text.id, rect.id])
    expect(editor.state.selectedIds).toEqual(new Set([text.id, rect.id]))
  })

  test('does not flatten containers with unsupported descendants', async () => {
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const rect = editor.graph.createNode('RECTANGLE', pageId)
    const image = editor.graph.createNode('RECTANGLE', pageId, {
      fills: [
        {
          type: 'IMAGE',
          imageHash: 'image',
          imageScaleMode: 'FILL',
          color: TRANSPARENT,
          opacity: 1,
          visible: true
        }
      ]
    })
    editor.select([rect.id, image.id])
    editor.groupSelected()
    const [groupId] = [...editor.state.selectedIds]

    const result = editor.flattenSelected()

    expect(result).toBeNull()
    expect(editor.graph.getNode(groupId)?.type).toBe('GROUP')
  })

  test('flattens visual descendants from groups', async () => {
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const rect = editor.graph.createNode('RECTANGLE', pageId, {
      x: 10,
      y: 20,
      width: 50,
      height: 40
    })
    const ellipse = editor.graph.createNode('ELLIPSE', pageId, {
      x: 70,
      y: 20,
      width: 30,
      height: 30
    })
    editor.select([rect.id, ellipse.id])
    editor.groupSelected()
    const [groupId] = [...editor.state.selectedIds]

    editor.flattenSelected()

    const [vectorId] = [...editor.state.selectedIds]
    const vector = editor.graph.getNode(vectorId)
    expect(vector?.type).toBe('VECTOR')
    expect(vector?.vectorNetwork?.vertices.length).toBeGreaterThan(0)
    expect(editor.graph.getNode(groupId)).toBeUndefined()
  })

  test('flattens a stroke-only rectangle to its own box', async () => {
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const rect = editor.graph.createNode('RECTANGLE', pageId, {
      x: 10,
      y: 20,
      width: 50,
      height: 40,
      fills: [],
      strokes: [
        { type: 'SOLID', color: BLACK, opacity: 1, visible: true, weight: 8, align: 'CENTER' }
      ]
    })

    editor.select([rect.id])
    editor.flattenSelected()

    const [vectorId] = [...editor.state.selectedIds]
    const vector = editor.graph.getNode(vectorId)
    expect(vector?.type).toBe('VECTOR')
    expect([vector?.width, vector?.height]).toEqual([50, 40])
    expect(vector?.strokes).toHaveLength(1)
  })

  test('undo and redo restore flattened children and vector', async () => {
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const before = editor.graph.createNode('RECTANGLE', pageId, { name: 'Before' })
    const first = editor.graph.createNode('RECTANGLE', pageId, { name: 'First' })
    const second = editor.graph.createNode('ELLIPSE', pageId, { name: 'Second', x: 50 })
    const after = editor.graph.createNode('RECTANGLE', pageId, { name: 'After' })

    editor.select([first.id, second.id])
    editor.flattenSelected()
    const [vectorId] = [...editor.state.selectedIds]
    expect(editor.graph.getNode(pageId)?.childIds).toEqual([before.id, vectorId, after.id])

    editor.undo.undo()
    expect(editor.graph.getNode(pageId)?.childIds).toEqual([
      before.id,
      first.id,
      second.id,
      after.id
    ])
    expect(editor.state.selectedIds).toEqual(new Set([first.id, second.id]))

    editor.undo.redo()
    expect(editor.graph.getNode(pageId)?.childIds).toEqual([before.id, vectorId, after.id])
    expect(editor.graph.getNode(vectorId)?.type).toBe('VECTOR')
  })
})

describe('flattening a boolean operation', () => {
  test('outlines its result and leaves one undo step back to the operands', async () => {
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const first = editor.graph.createNode('RECTANGLE', pageId, {
      x: 0,
      y: 0,
      width: 40,
      height: 40
    })
    const second = editor.graph.createNode('RECTANGLE', pageId, {
      x: 20,
      y: 20,
      width: 40,
      height: 40
    })
    editor.select([first.id, second.id])
    const booleanId = editor.booleanOperationSelected('UNION')
    if (!booleanId) throw new Error('Expected a boolean')
    const boolean = editor.graph.getNode(booleanId)
    if (!boolean) throw new Error('Missing boolean')

    editor.select([booleanId])
    const vectorId = editor.flattenSelected()
    const vector = vectorId ? editor.graph.getNode(vectorId) : undefined
    expect(vector?.type).toBe('VECTOR')
    expect(vector?.vectorNetwork?.vertices.length).toBeGreaterThan(0)

    editor.undo.undo()
    expect(editor.graph.getNode(booleanId)?.type).toBe('BOOLEAN_OPERATION')
    expect(editor.graph.getNode(vectorId ?? '')).toBeUndefined()
  })

  test('refuses an operand it cannot outline instead of dropping it', async () => {
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const box = editor.graph.createNode('RECTANGLE', pageId, { width: 40, height: 40 })
    // A visible image fill cannot become part of an outline, so the boolean must refuse rather
    // than flatten without that operand.
    const picture = editor.graph.createNode('RECTANGLE', pageId, {
      width: 40,
      height: 20,
      fills: [
        {
          type: 'IMAGE',
          imageHash: 'a'.repeat(40),
          imageScaleMode: 'FILL',
          color: { r: 1, g: 1, b: 1, a: 1 },
          opacity: 1,
          visible: true
        }
      ]
    })
    const boolean = editor.graph.createNode('BOOLEAN_OPERATION', pageId, {
      width: 40,
      height: 40,
      booleanOperation: 'UNION'
    })
    editor.reparentNodes([box.id], boolean.id)
    editor.reparentNodes([picture.id], boolean.id)
    expect(editor.graph.getNode(boolean.id)?.childIds).toEqual([box.id, picture.id])

    editor.select([boolean.id])
    expect(editor.flattenSelected()).toBeNull()
    expect(editor.graph.getNode(boolean.id)?.childIds).toEqual([box.id, picture.id])
  })

  test('excludes a hidden operand from the outline', async () => {
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const first = editor.graph.createNode('RECTANGLE', pageId, {
      x: 0,
      y: 0,
      width: 40,
      height: 40
    })
    const second = editor.graph.createNode('RECTANGLE', pageId, {
      x: 100,
      y: 0,
      width: 40,
      height: 40
    })
    editor.select([first.id, second.id])
    const booleanId = editor.booleanOperationSelected('UNION')
    if (!booleanId) throw new Error('Expected a boolean')
    editor.updateNodeWithUndo(second.id, { visible: false })

    editor.select([booleanId])
    const vectorId = editor.flattenSelected()
    const vector = vectorId ? editor.graph.getNode(vectorId) : undefined
    expect(vector?.width).toBe(40)
  })

  test('keeps the outline the painter draws for the same boolean', async () => {
    const { editor, renderer } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const first = editor.graph.createNode('RECTANGLE', pageId, {
      x: 0,
      y: 0,
      width: 40,
      height: 40
    })
    const second = editor.graph.createNode('ELLIPSE', pageId, {
      x: 20,
      y: 0,
      width: 40,
      height: 40
    })
    editor.select([first.id, second.id])
    const booleanId = editor.booleanOperationSelected('SUBTRACT')
    if (!booleanId) throw new Error('Expected a boolean')
    const boolean = expectDefined(editor.graph.getNode(booleanId))
    const painted = expectDefined(makeBooleanOperationPath(renderer, boolean, editor.graph))
    const expected = parseSVGPath(painted.toSVGString(), 'NONZERO')
    painted.delete()

    editor.select([boolean.id])
    const vectorId = editor.flattenSelected()
    const network = expectDefined(editor.graph.getNode(vectorId ?? '')?.vectorNetwork)

    expect(network.vertices).toHaveLength(expected.vertices.length)
    for (const [index, vertex] of expected.vertices.entries()) {
      expect(network.vertices[index]?.x).toBeCloseTo(vertex.x, 3)
      expect(network.vertices[index]?.y).toBeCloseTo(vertex.y, 3)
    }
  })
})

describe('a flattened layer keeps its own paint', () => {
  test('carries strokes, effects, opacity and blend mode onto the vector', async () => {
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const box = editor.graph.createNode('RECTANGLE', pageId, {
      x: 10,
      y: 20,
      width: 40,
      height: 40,
      fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }],
      strokes: [{ type: 'SOLID', color: { r: 0, g: 0, b: 1, a: 1 }, opacity: 1, visible: true }],
      strokeWeight: 4,
      strokeAlign: 'INSIDE',
      opacity: 0.5,
      blendMode: 'MULTIPLY',
      effects: [
        {
          type: 'DROP_SHADOW',
          color: { r: 0, g: 0, b: 0, a: 0.5 },
          offset: { x: 4, y: 4 },
          radius: 4,
          visible: true
        }
      ]
    })

    editor.select([box.id])
    const vectorId = editor.flattenSelected()
    const vector = expectDefined(editor.graph.getNode(vectorId ?? ''))

    expect(vector.strokes).toHaveLength(1)
    expect(vector.strokeWeight).toBe(4)
    expect(vector.strokeAlign).toBe('INSIDE')
    expect(vector.effects).toHaveLength(1)
    expect(vector.opacity).toBe(0.5)
    expect(vector.blendMode).toBe('MULTIPLY')
    // The outline is the shape's fill path, so the stroke is not baked into its box.
    expect(vector.width).toBe(40)
    expect(vector.height).toBe(40)
  })
})

describe('flattening one container', () => {
  const solid = (r: number, g: number, b: number) => ({
    type: 'SOLID' as const,
    color: { r, g, b, a: 1 },
    opacity: 1,
    visible: true
  })

  test('keeps the topmost visible child paint on the merged outline', async () => {
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const frame = editor.graph.createNode('FRAME', pageId, {
      name: 'Frame',
      width: 100,
      height: 60
    })
    editor.graph.createNode('RECTANGLE', frame.id, {
      x: 0,
      y: 0,
      width: 40,
      height: 40,
      fills: [solid(1, 0, 0)]
    })
    editor.graph.createNode('ELLIPSE', frame.id, {
      x: 40,
      y: 10,
      width: 40,
      height: 40,
      fills: [solid(0, 0, 1)]
    })

    editor.select([frame.id])
    const vectorId = editor.flattenSelected()
    const vector = expectDefined(editor.graph.getNode(vectorId ?? ''))

    expect(vector.type).toBe('VECTOR')
    expect(vector.fills[0]).toMatchObject({ color: { r: 0, g: 0, b: 1 } })
    expect(vector.strokes).toEqual([])
    expect([vector.width, vector.height]).toEqual([80, 50])
  })

  test('takes the paint from content, not from the mask above it', async () => {
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const frame = editor.graph.createNode('FRAME', pageId, {
      name: 'Masked',
      width: 100,
      height: 100
    })
    editor.graph.createNode('RECTANGLE', frame.id, {
      width: 100,
      height: 100,
      fills: [solid(0, 0, 1)]
    })
    editor.graph.createNode('RECTANGLE', frame.id, {
      width: 100,
      height: 100,
      fills: [solid(1, 0, 0)],
      isMask: true
    })

    editor.select([frame.id])
    const vectorId = editor.flattenSelected()
    const vector = expectDefined(editor.graph.getNode(vectorId ?? ''))

    // A mask shapes what is drawn; the layer it masks is the one that paints.
    expect(vector.fills[0]).toMatchObject({ color: { r: 0, g: 0, b: 1 } })
  })

  test('gives a flattened instance its visible content paint instead of a blank vector', async () => {
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const component = editor.graph.createNode('COMPONENT', pageId, { name: 'C' })
    editor.graph.createNode('RECTANGLE', component.id, {
      width: 30,
      height: 30,
      fills: [solid(0, 1, 0)]
    })
    const instance = expectDefined(editor.graph.createInstance(component.id, pageId), 'instance')

    editor.select([instance.id])
    const vectorId = editor.flattenSelected()
    const vector = expectDefined(editor.graph.getNode(vectorId ?? ''))

    expect(vector.type).toBe('VECTOR')
    expect(vector.fills).toHaveLength(1)
    expect(vector.fills[0]).toMatchObject({ color: { r: 0, g: 1, b: 0 } })
    expect([vector.width, vector.height]).toEqual([30, 30])
  })

  test('gives a flattened group its topmost visible child paint', async () => {
    const { editor } = await createEditorWithRenderer()
    const pageId = editor.state.currentPageId
    const first = editor.graph.createNode('RECTANGLE', pageId, {
      width: 20,
      height: 20,
      fills: [solid(1, 0, 0)]
    })
    const second = editor.graph.createNode('RECTANGLE', pageId, {
      x: 20,
      width: 20,
      height: 20,
      fills: [solid(0, 1, 0)]
    })
    editor.select([first.id, second.id])
    editor.groupSelected()
    const groupId = expectDefined([...editor.state.selectedIds][0], 'group')

    expect(editor.graph.getNode(groupId)?.type).toBe('GROUP')
    editor.select([groupId])
    const vectorId = editor.flattenSelected()
    const vector = expectDefined(editor.graph.getNode(vectorId ?? ''))
    expect(vector.fills[0]).toMatchObject({ color: { r: 0, g: 1, b: 0 } })
  })
})

describe('flattenSelected inside an instance', () => {
  test('refuses the locked part and leaves the graph and undo unchanged', () => {
    const editor = createEditor()
    const pageId = editor.state.currentPageId
    const component = editor.graph.createNode('COMPONENT', pageId, { width: 100, height: 100 })
    editor.graph.createNode('RECTANGLE', component.id, {
      width: 20,
      height: 20,
      fills: [{ type: 'SOLID', color: { r: 1, g: 0, b: 0, a: 1 }, opacity: 1, visible: true }]
    })
    const instance = editor.graph.createInstance(component.id, pageId)
    if (!instance) throw new Error('missing instance')
    const copy = editor.graph.getChildren(instance.id)[0]
    editor.select([copy.id])
    const before = [...editor.graph.nodes.keys()]

    expect(() => editor.flattenSelected()).toThrow(
      /Cannot move node\. New parent is an instance or is inside of an instance\. Instance/
    )
    expect([...editor.graph.nodes.keys()]).toEqual(before)
    expect(editor.graph.getNode(instance.id)?.childIds).toEqual([copy.id])
    expect(editor.undo.canUndo).toBe(false)
  })
})
