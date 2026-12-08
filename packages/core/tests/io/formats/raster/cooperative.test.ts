import type { MallocObj, Surface } from 'canvaskit-wasm'
import { afterEach, expect, mock, spyOn, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { SkiaRenderer } from '@pairdraw/core/canvas'
import {
  initCanvasKit,
  renderNodesToImage,
  renderNodesToImageAsync
} from '@pairdraw/core/io/formats/raster'
import { SceneGraph, type Effect } from '@pairdraw/scene-graph'

const ck = await initCanvasKit()

afterEach(() => mock.restore())

function solidFill(r: number, g: number, b: number) {
  return [{ type: 'SOLID' as const, color: { r, g, b, a: 1 }, opacity: 1, visible: true }]
}

function shadowEffect(type: 'DROP_SHADOW' | 'INNER_SHADOW'): Effect {
  return {
    type,
    color: { r: 0, g: 0, b: 0, a: 0.4 },
    offset: { x: 4, y: 6 },
    radius: 8,
    spread: 2,
    visible: true,
    blendMode: 'NORMAL',
    showShadowBehindNode: false
  }
}

function blurEffect(type: 'LAYER_BLUR' | 'BACKGROUND_BLUR', radius: number): Effect {
  return {
    type,
    color: { r: 0, g: 0, b: 0, a: 1 },
    offset: { x: 0, y: 0 },
    radius,
    spread: 0,
    visible: true,
    blendMode: 'NORMAL',
    showShadowBehindNode: false
  }
}

/** A small PNG with a gradient, so how the image is sampled shows in the export. */
function gradientPNG(): Uint8Array {
  const surface = expectDefined(ck.MakeSurface(16, 12), 'image surface')
  const paint = new ck.Paint()
  paint.setShader(
    ck.Shader.MakeLinearGradient(
      [0, 0],
      [16, 12],
      [ck.Color4f(1, 0.6, 0, 1), ck.Color4f(0, 0.3, 1, 1)],
      null,
      ck.TileMode.Clamp
    )
  )
  surface.getCanvas().drawRect(ck.LTRBRect(0, 0, 16, 12), paint)
  const snapshot = surface.makeImageSnapshot()
  const bytes = expectDefined(snapshot.encodeToBytes(), 'image png')
  snapshot.delete()
  paint.delete()
  surface.delete()
  return bytes
}

/**
 * A clipping frame large enough to export cooperatively, holding every construct whose drawing the
 * walk must reproduce: shadows, a layer and a background blur, a boolean, a mask, text, an image,
 * rotated content, and a reversed auto-layout stack whose children overlap.
 */
function effectScene() {
  const graph = new SceneGraph()
  const page = graph.getPages()[0]
  graph.images.set('gradient', gradientPNG())
  const frame = graph.createNode('FRAME', page.id, {
    x: 10.25,
    y: 10.5,
    width: 240,
    height: 200,
    cornerRadius: 24,
    clipsContent: true,
    fills: solidFill(0.95, 0.95, 0.95)
  })
  // Covers the rounded corner, which only the frame's clip cuts away.
  graph.createNode('RECTANGLE', frame.id, { width: 40, height: 40, fills: solidFill(0.2, 0.2, 0.2) })
  // Past the 32-layer mark, so the walk pauses inside the frame, not only around it.
  for (let index = 0; index < 40; index++) {
    graph.createNode('RECTANGLE', frame.id, {
      x: 4 + (index % 10) * 23.3,
      y: 4 + Math.floor(index / 10) * 15.7,
      width: 14,
      height: 10,
      fills: solidFill(index / 40, 0.4, 1 - index / 40)
    })
  }
  graph.createNode('RECTANGLE', frame.id, {
    x: 70,
    y: 40,
    width: 100,
    height: 80,
    fills: solidFill(0.9, 0.3, 0.2),
    effects: [blurEffect('LAYER_BLUR', 12)]
  })
  graph.createNode('RECTANGLE', frame.id, {
    x: 120,
    y: 60,
    width: 90,
    height: 70,
    fills: [{ type: 'SOLID', color: { r: 1, g: 1, b: 1, a: 1 }, opacity: 0.4, visible: true }],
    effects: [blurEffect('BACKGROUND_BLUR', 10)]
  })
  const operation = graph.createNode('BOOLEAN_OPERATION', frame.id, {
    x: 150,
    y: 130,
    width: 60,
    height: 50,
    booleanOperation: 'SUBTRACT',
    fills: solidFill(0.5, 0.1, 0.6)
  })
  graph.createNode('RECTANGLE', operation.id, { width: 60, height: 50, fills: solidFill(0, 0, 0) })
  graph.createNode('ELLIPSE', operation.id, {
    x: 15,
    y: 10,
    width: 30,
    height: 30,
    fills: solidFill(0, 0, 0)
  })
  const masked = graph.createNode('GROUP', frame.id, { x: 10, y: 120, width: 60, height: 60 })
  graph.createNode('ELLIPSE', masked.id, {
    width: 60,
    height: 60,
    isMask: true,
    maskType: 'ALPHA',
    fills: solidFill(0, 0, 0)
  })
  graph.createNode('RECTANGLE', masked.id, {
    x: -10,
    y: -10,
    width: 80,
    height: 80,
    fills: [
      {
        type: 'IMAGE',
        color: { r: 0, g: 0, b: 0, a: 1 },
        imageHash: 'gradient',
        imageScaleMode: 'FILL',
        visible: true,
        opacity: 1
      }
    ]
  })
  // `itemReverseZIndex` paints the first child on top; the overlap shows the order.
  const stack = graph.createNode('FRAME', frame.id, {
    x: 80,
    y: 150,
    width: 70,
    height: 40,
    layoutMode: 'HORIZONTAL',
    itemReverseZIndex: true,
    itemSpacing: -10,
    fills: []
  })
  graph.createNode('RECTANGLE', stack.id, { width: 30, height: 30, fills: solidFill(1, 0, 0) })
  graph.createNode('RECTANGLE', stack.id, {
    x: 20,
    width: 30,
    height: 30,
    fills: solidFill(0, 0, 1)
  })
  const group = graph.createNode('GROUP', frame.id, {
    x: 20,
    y: 70,
    width: 60,
    height: 40,
    rotation: -12
  })
  graph.createNode('TEXT', group.id, {
    width: 120,
    height: 24,
    text: 'Cooperative export',
    fontFamily: 'Inter',
    fontSize: 16,
    fills: solidFill(0.05, 0.05, 0.05)
  })
  const shadowed = graph.createNode('RECTANGLE', frame.id, {
    x: 30,
    y: 20,
    width: 80,
    height: 60,
    fills: solidFill(0.1, 0.7, 0.4),
    effects: [shadowEffect('DROP_SHADOW'), shadowEffect('INNER_SHADOW')],
    rotation: 8
  })
  return { graph, pageId: page.id, frameId: frame.id, shadowedId: shadowed.id }
}

async function rendererWithFonts() {
  const renderer = new SkiaRenderer(ck, expectDefined(ck.MakeSurface(1, 1), 'surface'))
  await renderer.loadFonts()
  return renderer
}

/** Large enough (960×800, drawn 2× supersampled) for the export to draw cooperatively. */
const LARGE_PNG = { scale: 4, format: 'PNG' as const }

test('a large cooperative export matches the synchronous export byte for byte', async () => {
  const { graph, pageId, frameId } = effectScene()
  const renderer = await rendererWithFonts()
  try {
    const synchronous = expectDefined(
      renderNodesToImage(ck, renderer, graph, pageId, [frameId], LARGE_PNG),
      'synchronous png'
    )
    let pauses = 0
    const cooperative = expectDefined(
      await renderNodesToImageAsync(ck, renderer, graph, pageId, [frameId], LARGE_PNG, async () => {
        pauses++
      }),
      'cooperative png'
    )
    expect(pauses).toBeGreaterThan(40)
    expect(Buffer.compare(Buffer.from(cooperative), Buffer.from(synchronous))).toBe(0)
  } finally {
    renderer.destroy()
  }
})

test('an edit and an editor frame during a pause do not reach the export', async () => {
  const { graph, pageId, frameId, shadowedId } = effectScene()
  const renderer = await rendererWithFonts()
  const screen = expectDefined(ck.MakeSurface(320, 260), 'screen surface')
  try {
    const before = expectDefined(
      renderNodesToImage(ck, renderer, graph, pageId, [frameId], LARGE_PNG),
      'before png'
    )
    let edited = false
    const cooperative = expectDefined(
      await renderNodesToImageAsync(ck, renderer, graph, pageId, [frameId], LARGE_PNG, async () => {
        if (edited) return
        edited = true
        // What the editor does while the export waits: change the document, then draw it.
        graph.updateNode(frameId, { fills: solidFill(1, 0, 0) })
        graph.updateNode(shadowedId, { fills: solidFill(0, 0, 0) })
        renderer.invalidateNodePicture(frameId)
        renderer.invalidateNodePicture(shadowedId)
        renderer.renderSceneToCanvas(screen.getCanvas(), graph, pageId)
      }),
      'cooperative png'
    )
    expect(edited).toBe(true)
    expect(Buffer.compare(Buffer.from(cooperative), Buffer.from(before))).toBe(0)
  } finally {
    screen.delete()
    renderer.destroy()
  }
})

test('an export abandoned during a pause frees what it allocated', async () => {
  const { graph, pageId, frameId } = effectScene()
  const renderer = await rendererWithFonts()
  const surfaces: Surface[] = []
  const buffers = new Set<MallocObj>()
  const makeDirect = ck.MakeRasterDirectSurface.bind(ck)
  const makeSurface = ck.MakeSurface.bind(ck)
  const malloc = ck.Malloc.bind(ck)
  const free = ck.Free.bind(ck)
  spyOn(ck, 'MakeRasterDirectSurface').mockImplementation((info, pixels, rowBytes) => {
    const surface = makeDirect(info, pixels, rowBytes)
    if (surface) surfaces.push(surface)
    return surface
  })
  spyOn(ck, 'MakeSurface').mockImplementation((width, height) => {
    const surface = makeSurface(width, height)
    if (surface) surfaces.push(surface)
    return surface
  })
  spyOn(ck, 'Malloc').mockImplementation((type, length) => {
    const buffer = malloc(type, length)
    buffers.add(buffer)
    return buffer
  })
  spyOn(ck, 'Free').mockImplementation((buffer) => {
    buffers.delete(buffer)
    free(buffer)
  })
  try {
    let pauses = 0
    const abandoned = renderNodesToImageAsync(
      ck,
      renderer,
      graph,
      pageId,
      [frameId],
      LARGE_PNG,
      async () => {
        if (++pauses === 3) throw new Error('export abandoned')
      }
    )
    await expect(abandoned).rejects.toThrow('export abandoned')
    expect(surfaces.length).toBeGreaterThan(0)
    expect(surfaces.filter((surface) => !surface.isDeleted())).toHaveLength(0)
    expect(buffers.size).toBe(0)
  } finally {
    renderer.destroy()
  }
})
