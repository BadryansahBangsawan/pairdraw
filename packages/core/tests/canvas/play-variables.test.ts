import { afterAll, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { SkiaRenderer, type RenderedPlayScene } from '@pairdraw/core/canvas'
import { initCanvasKit } from '@pairdraw/core/io/formats/raster'
import { createPlayScenes, startSession } from '@pairdraw/core/prototype'
import { SceneGraph } from '@pairdraw/scene-graph'

const SIZE = 40

const ck = await initCanvasKit()
const renderer = new SkiaRenderer(ck, expectDefined(ck.MakeSurface(SIZE, SIZE), 'surface'))
afterAll(() => renderer.destroy())

const RED = { r: 1, g: 0, b: 0, a: 1 }
const GREEN = { r: 0, g: 0.8, b: 0, a: 1 }
const BLUE = { r: 0, g: 0, b: 1, a: 1 }

const DROP_SHADOW = {
  type: 'DROP_SHADOW' as const,
  color: { r: 0, g: 0, b: 0, a: 0.4 },
  offset: { x: 0, y: 2 },
  radius: 4,
  spread: 0,
  visible: true,
  blendMode: 'NORMAL' as const
}

const BACKGROUND_BLUR = {
  type: 'BACKGROUND_BLUR' as const,
  color: { r: 0, g: 0, b: 0, a: 0 },
  offset: { x: 0, y: 0 },
  radius: 2,
  spread: 0,
  visible: true,
  blendMode: 'NORMAL' as const
}

/** A frame holding a rectangle whose fill colour a variable gives it. */
function boundFrame(effects: Array<typeof DROP_SHADOW | typeof BACKGROUND_BLUR> = []) {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const collection = graph.createCollection('State')
  const color = graph.createVariable('fill', 'COLOR', collection.id, RED)
  const frame = graph.createNode('FRAME', page.id, {
    name: 'A',
    x: 0,
    y: 0,
    width: SIZE,
    height: SIZE
  })
  const rect = graph.createNode('RECTANGLE', frame.id, {
    width: SIZE,
    height: SIZE,
    fills: [{ type: 'SOLID', color: RED, opacity: 1, visible: true, blendMode: 'NORMAL' }],
    effects,
    boundVariables: { 'fills/0/color': color.id }
  })
  return { graph, page, collection, frame, rect, color }
}

/** One pixel of the frame as the playing canvas draws it, reusing whatever the renderer cached. */
function pixelAt(
  graph: SceneGraph,
  frameId: string,
  x: number,
  y: number,
  playScenes?: ReadonlyMap<string, RenderedPlayScene>
): number[] {
  const viewport = renderer.worldViewport
  renderer.worldViewport = { x: -SIZE, y: -SIZE, w: 3 * SIZE, h: 3 * SIZE }
  try {
    const canvas = renderer.surface.getCanvas()
    canvas.clear(ck.TRANSPARENT)
    renderer.renderNode(canvas, graph, frameId, { playing: true, playScenes })
    renderer.surface.flush()
    const image = renderer.surface.makeImageSnapshot()
    try {
      const pixels = expectDefined(
        image.readPixels(x, y, {
          width: 1,
          height: 1,
          colorType: ck.ColorType.RGBA_8888,
          alphaType: ck.AlphaType.Unpremul,
          colorSpace: ck.ColorSpace.SRGB
        })
      )
      return Array.from(pixels.subarray(0, 4))
    } finally {
      image.delete()
    }
  } finally {
    renderer.worldViewport = viewport
  }
}

/** The frame's centre as the playing canvas draws it, reusing whatever the renderer cached. */
function centerPixel(
  graph: SceneGraph,
  frameId: string,
  playScenes?: ReadonlyMap<string, RenderedPlayScene>
): number[] {
  return pixelAt(graph, frameId, SIZE / 2, SIZE / 2, playScenes)
}

test('a variable action repaints a bound fill in the playing canvas', () => {
  const { graph, frame, color } = boundFrame()
  const before = centerPixel(graph, frame.id)
  expect(before[0]).toBeGreaterThan(150)

  const play = createPlayScenes(() => graph)
  const step = play.run(startSession(frame.id), {
    sourceId: frame.id,
    action: { type: 'SET_VARIABLE', variableId: color.id, value: { kind: 'color', value: GREEN } },
    transition: null
  })
  expect(step.repaint).toBe(true)

  const after = centerPixel(graph, frame.id, play.views)
  expect(after[0]).toBeLessThan(100)
  expect(after[1]).toBeGreaterThan(150)
})

test('a Set variable action repaints a bound fill on a layer with a drop shadow', () => {
  const { graph, frame, color } = boundFrame([DROP_SHADOW])
  const before = centerPixel(graph, frame.id)
  expect(before[0]).toBeGreaterThan(150)

  const play = createPlayScenes(() => graph)
  const step = play.run(startSession(frame.id), {
    sourceId: frame.id,
    action: { type: 'SET_VARIABLE', variableId: color.id, value: { kind: 'color', value: GREEN } },
    transition: null
  })
  expect(step.repaint).toBe(true)

  const after = centerPixel(graph, frame.id, play.views)
  expect(after[0]).toBeLessThan(100)
  expect(after[1]).toBeGreaterThan(150)

  // A second variable update on the same play scene must also repaint.
  play.run(startSession(frame.id), {
    sourceId: frame.id,
    action: { type: 'SET_VARIABLE', variableId: color.id, value: { kind: 'color', value: BLUE } },
    transition: null
  })
  const third = centerPixel(graph, frame.id, play.views)
  expect(third[1]).toBeLessThan(100)
  expect(third[2]).toBeGreaterThan(150)
})

test('a Set variable mode action repaints a bound fill on a layer with a blur', () => {
  const { graph, collection, frame, color } = boundFrame([BACKGROUND_BLUR])
  const darkModeId = 'dark'
  graph.addMode(collection.id, darkModeId, 'Dark')
  graph.addVariable({
    ...color,
    valuesByMode: { [collection.defaultModeId]: RED, [darkModeId]: GREEN }
  })

  const before = centerPixel(graph, frame.id)
  expect(before[0]).toBeGreaterThan(150)

  const play = createPlayScenes(() => graph)
  const step = play.run(startSession(frame.id), {
    sourceId: frame.id,
    action: { type: 'SET_VARIABLE_MODE', collectionId: collection.id, modeId: darkModeId },
    transition: null
  })
  expect(step.repaint).toBe(true)

  const after = centerPixel(graph, frame.id, play.views)
  expect(after[0]).toBeLessThan(100)
  expect(after[1]).toBeGreaterThan(150)
})

test('a variable action repaints a shadowed layer inside an instance swapped by Change to', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const collection = graph.createCollection('Theme')
  const darkModeId = 'dark'
  graph.addMode(collection.id, darkModeId, 'Dark')
  const color = graph.createVariable('surface', 'COLOR', collection.id, RED)
  graph.addVariable({
    ...color,
    valuesByMode: { [collection.defaultModeId]: RED, [darkModeId]: BLUE }
  })

  const set = graph.createNode('COMPONENT_SET', page.id, { y: 200 })
  const off = graph.createNode('COMPONENT', set.id, {
    name: 'State=Off',
    width: SIZE,
    height: SIZE
  })
  graph.createNode('RECTANGLE', off.id, {
    width: SIZE,
    height: SIZE,
    fills: [{ type: 'SOLID', color: RED, opacity: 1, visible: true, blendMode: 'NORMAL' }],
    effects: [DROP_SHADOW],
    boundVariables: { 'fills/0/color': color.id }
  })
  const on = graph.createNode('COMPONENT', set.id, { name: 'State=On', width: SIZE, height: SIZE })
  graph.createNode('RECTANGLE', on.id, {
    width: SIZE,
    height: SIZE,
    fills: [{ type: 'SOLID', color: RED, opacity: 1, visible: true, blendMode: 'NORMAL' }],
    effects: [DROP_SHADOW],
    boundVariables: { 'fills/0/color': color.id }
  })

  const frame = graph.createNode('FRAME', page.id, { name: 'A', width: SIZE, height: SIZE })
  const instance = expectDefined(graph.createInstance(off.id, frame.id, { x: 0, y: 0 }))

  const play = createPlayScenes(() => graph)
  const session = startSession(frame.id)

  // Draw initial state, then swap instance via Change to, then draw swapped state.
  expect(centerPixel(graph, frame.id, play.views)[0]).toBeGreaterThan(150)
  play.run(session, {
    sourceId: instance.id,
    action: {
      type: 'NODE',
      nodeId: on.id,
      navigation: 'CHANGE_TO',
      transition: { type: 'INSTANT', duration: 0 },
      overlayPosition: 'CENTER'
    },
    transition: null
  })
  expect(centerPixel(graph, frame.id, play.views)[0]).toBeGreaterThan(150)

  // Set variable mode, then Set variable, on the swapped shadowed layer.
  play.run(session, {
    sourceId: frame.id,
    action: { type: 'SET_VARIABLE_MODE', collectionId: collection.id, modeId: darkModeId },
    transition: null
  })
  const afterMode = centerPixel(graph, frame.id, play.views)
  expect(afterMode[0]).toBeLessThan(100)
  expect(afterMode[2]).toBeGreaterThan(150)

  play.run(session, {
    sourceId: frame.id,
    action: { type: 'SET_VARIABLE', variableId: color.id, value: { kind: 'color', value: GREEN } },
    transition: null
  })
  const afterVar = centerPixel(graph, frame.id, play.views)
  expect(afterVar[0]).toBeLessThan(100)
  expect(afterVar[1]).toBeGreaterThan(150)

  // And after clearing play scenes back to the document, it must show RED again.
  play.clear()
  const afterClear = centerPixel(graph, frame.id, play.views)
  expect(afterClear[0]).toBeGreaterThan(150)
  expect(afterClear[1]).toBeLessThan(100)
})

test('a variable action repaints a bound stroke on a layer with a drop shadow', () => {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  const collection = graph.createCollection('State')
  const strokeColor = graph.createVariable('stroke', 'COLOR', collection.id, RED)
  const frame = graph.createNode('FRAME', page.id, {
    name: 'A',
    x: 0,
    y: 0,
    width: SIZE,
    height: SIZE
  })
  graph.createNode('RECTANGLE', frame.id, {
    width: SIZE,
    height: SIZE,
    fills: [],
    strokes: [
      {
        type: 'SOLID',
        color: RED,
        weight: 10,
        opacity: 1,
        visible: true,
        align: 'INSIDE'
      }
    ],
    effects: [DROP_SHADOW],
    boundVariables: { 'strokes/0/color': strokeColor.id }
  })

  expect(pixelAt(graph, frame.id, 4, SIZE / 2)[0]).toBeGreaterThan(150)

  const play = createPlayScenes(() => graph)
  play.run(startSession(frame.id), {
    sourceId: frame.id,
    action: {
      type: 'SET_VARIABLE',
      variableId: strokeColor.id,
      value: { kind: 'color', value: GREEN }
    },
    transition: null
  })

  const after = pixelAt(graph, frame.id, 4, SIZE / 2, play.views)
  expect(after[0]).toBeLessThan(100)
  expect(after[1]).toBeGreaterThan(150)
})

test('a variable change repaints only affected effect layers and keeps sibling caches intact', () => {
  const { graph, frame, rect, color } = boundFrame([DROP_SHADOW])
  const staticSibling = graph.createNode('RECTANGLE', frame.id, {
    x: 0,
    y: 0,
    width: 4,
    height: 4,
    fills: [{ type: 'SOLID', color: BLUE, opacity: 1, visible: true, blendMode: 'NORMAL' }],
    effects: [DROP_SHADOW]
  })

  centerPixel(graph, frame.id)
  const boundPicBefore = expectDefined(renderer.nodePictureCache.get(rect.id))
  const staticPicBefore = expectDefined(renderer.nodePictureCache.get(staticSibling.id))

  const play = createPlayScenes(() => graph)
  play.run(startSession(frame.id), {
    sourceId: frame.id,
    action: { type: 'SET_VARIABLE', variableId: color.id, value: { kind: 'color', value: GREEN } },
    transition: null
  })

  const after = centerPixel(graph, frame.id, play.views)
  expect(after[0]).toBeLessThan(100)
  expect(after[1]).toBeGreaterThan(150)
  expect(renderer.nodePictureCache.get(rect.id)).not.toBe(boundPicBefore)
  expect(renderer.nodePictureCache.get(staticSibling.id)).toBe(staticPicBefore)
})

test('a variable change invalidates the effect raster cache for a bound shadowed layer', () => {
  const { graph, frame, rect, color } = boundFrame([DROP_SHADOW])
  const prevBacking = renderer.renderingSceneBacking
  renderer.renderingSceneBacking = true
  try {
    const before = centerPixel(graph, frame.id)
    expect(before[0]).toBeGreaterThan(150)
    expect(renderer.effectRasterCache.get(rect.id)).toBeDefined()

    const play = createPlayScenes(() => graph)
    play.run(startSession(frame.id), {
      sourceId: frame.id,
      action: {
        type: 'SET_VARIABLE',
        variableId: color.id,
        value: { kind: 'color', value: GREEN }
      },
      transition: null
    })

    const after = centerPixel(graph, frame.id, play.views)
    expect(after[0]).toBeLessThan(100)
    expect(after[1]).toBeGreaterThan(150)
  } finally {
    renderer.renderingSceneBacking = prevBacking
  }
})
