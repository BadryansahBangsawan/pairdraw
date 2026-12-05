import { describe, expect, test } from 'bun:test'

import { expectDefined } from '#core-tests/helpers/assert'

import { setPageBackgrounds } from '@pairdraw/core/figma-api'
import { computeContentBounds, type RGBAImage } from '@pairdraw/core/io/formats/raster'
import {
  filledImage,
  recordPrototype,
  type RenderFrame,
  type VideoSink
} from '@pairdraw/core/io/formats/video'
import { planTimeline, type Timeline } from '@pairdraw/core/prototype'
import { SceneGraph, type PrototypeReaction } from '@pairdraw/scene-graph'

const PAGE = { r: 0, g: 0, b: 0, a: 1 }

interface Added {
  image: RGBAImage
  timestampMs: number
  durationMs: number
}

function recordingSink(): VideoSink & { frames: Added[]; cancelled: () => boolean } {
  const frames: Added[] = []
  let cancelled = false
  return {
    frames,
    cancelled: () => cancelled,
    cancel: () => {
      cancelled = true
      return Promise.resolve()
    },
    add: (image, timestampMs, durationMs) => {
      frames.push({ image, timestampMs, durationMs })
      return Promise.resolve()
    },
    finish: () => Promise.resolve(new Uint8Array([1, 2, 3])),
    byteLength: 0
  }
}

/** Draws every frame as a flat color named by the frame, and counts the renders. */
function flatRenderer(graph: SceneGraph, colors: Record<string, number>) {
  const calls: string[] = []
  const render: RenderFrame = (frameId, scale) => {
    calls.push(frameId)
    const bounds = graph.getAbsoluteBounds(frameId)
    const value = colors[frameId] ?? 0
    return Promise.resolve(
      filledImage(Math.ceil(bounds.width * scale), Math.ceil(bounds.height * scale), {
        r: value / 255,
        g: value / 255,
        b: value / 255,
        a: 1
      })
    )
  }
  return { render, calls }
}

function after(seconds: number, action: PrototypeReaction['actions'][number]): PrototypeReaction {
  return {
    id: `t-${seconds}`,
    trigger: { type: 'AFTER_TIMEOUT', delay: seconds },
    actions: [action]
  }
}

function setup() {
  const graph = new SceneGraph()
  const pageId = graph.getPages()[0].id
  const page = graph.getNode(pageId)
  if (!page) throw new Error('The graph has no page')
  setPageBackgrounds(graph, page, [
    { type: 'SOLID', color: PAGE, opacity: 1, visible: true, blendMode: 'NORMAL' }
  ])
  const a = graph.createNode('FRAME', pageId, { name: 'A', x: 0, y: 0, width: 40, height: 20 })
  const b = graph.createNode('FRAME', pageId, { name: 'B', x: 100, y: 0, width: 20, height: 20 })
  return { graph, a: a.id, b: b.id }
}

/** The gray value of a pixel, which the flat renderer writes to every channel. */
function grayAt(image: RGBAImage, x: number, y: number): number {
  return image.data[(y * image.width + x) * 4]
}

describe('recording a prototype', () => {
  test('renders each screen once and samples crossfades frame by frame', async () => {
    const { graph, a, b } = setup()
    graph.updateNode(a, {
      prototypeReactions: [
        after(0.3, {
          type: 'NODE',
          nodeId: b,
          navigation: 'NAVIGATE',
          transition: { type: 'DISSOLVE', duration: 0.2 },
          overlayPosition: 'CENTER'
        })
      ]
    })
    const timeline = planTimeline(graph, { startFrameId: a, maxMs: 10_000, tailMs: 200 })
    const { render, calls } = flatRenderer(graph, { [a]: 200, [b]: 100 })
    const sink = recordingSink()

    const result = await recordPrototype(graph, timeline, render, sink, {
      width: 4,
      height: 2,
      fps: 10
    })

    expect(result.frameCount).toBe(7)
    expect([...result.bytes]).toEqual([1, 2, 3])
    expect(calls).toEqual([a, b])
    expect(sink.frames.map((frame) => frame.timestampMs)).toEqual([0, 100, 200, 300, 400, 500, 600])
    // The held start screen is one image passed again, which a GIF stores once.
    expect(sink.frames[1].image).toBe(sink.frames[0].image)
    expect(grayAt(sink.frames[0].image, 0, 0)).toBe(200)
    // Half way through the dissolve (400 ms) the eased share of B is 0.5 by x → 0.684 by ease-out.
    const midway = sink.frames[4].image
    expect(grayAt(midway, 1, 0)).toBe(Math.round(200 + (100 - 200) * 0.6847))
    // B is square, so it is letterboxed into the wide start frame's box with the page behind.
    const last = sink.frames[6].image
    expect([
      grayAt(last, 0, 0),
      grayAt(last, 1, 0),
      grayAt(last, 2, 1),
      grayAt(last, 3, 1)
    ]).toEqual([0, 100, 100, 0])
  })

  test('draws a Smart animate frame by frame from its animation, and the document after it', async () => {
    const { graph, a, b } = setup()
    graph.createNode('RECTANGLE', a, { name: 'Box', x: 0, width: 4, height: 4 })
    graph.createNode('RECTANGLE', b, { name: 'Box', x: 10, width: 4, height: 4 })
    graph.updateNode(a, {
      prototypeReactions: [
        after(0.3, {
          type: 'NODE',
          nodeId: b,
          navigation: 'NAVIGATE',
          transition: { type: 'SMART_ANIMATE', duration: 0.2, easing: 'LINEAR' },
          overlayPosition: 'CENTER'
        })
      ]
    })
    const timeline = planTimeline(graph, { startFrameId: a, maxMs: 10_000, tailMs: 200 })
    const drawnFrom: boolean[] = []
    // Gray 100 plus ten per unit the Box sits from the frame's left, read from the graph drawn.
    const render: RenderFrame = (frameId, scale, source = graph) => {
      drawnFrom.push(source === graph)
      const box = source.getChildren(frameId).find((child) => child.name === 'Box')
      const value = 100 + (box?.x ?? 0) * 10
      const bounds = source.getAbsoluteBounds(frameId)
      return Promise.resolve(
        filledImage(Math.ceil(bounds.width * scale), Math.ceil(bounds.height * scale), {
          r: value / 255,
          g: value / 255,
          b: value / 255,
          a: 1
        })
      )
    }
    const sink = recordingSink()

    await recordPrototype(graph, timeline, render, sink, { width: 4, height: 2, fps: 10 })

    // 300 ms starts the animation where A left the Box, 400 ms is half way, 500 ms is B itself.
    expect(sink.frames.map((frame) => grayAt(frame.image, 1, 0))).toEqual([
      100, 100, 100, 100, 150, 200, 200
    ])
    expect(drawnFrom).toEqual([true, false, false, true])
  })

  test('dims the screen under an overlay and centres the overlay on it', async () => {
    const { graph, a, b } = setup()
    graph.updateNode(a, {
      prototypeReactions: [
        after(0.1, {
          type: 'NODE',
          nodeId: b,
          navigation: 'OVERLAY',
          transition: { type: 'INSTANT', duration: 0 },
          overlayPosition: 'CENTER'
        })
      ]
    })
    graph.updateNode(b, { width: 10, height: 10 })
    const timeline = planTimeline(graph, { startFrameId: a, maxMs: 10_000, tailMs: 100 })
    const { render } = flatRenderer(graph, { [a]: 200, [b]: 100 })
    const sink = recordingSink()

    await recordPrototype(graph, timeline, render, sink, { width: 4, height: 2, fps: 10 })

    const overlaid = sink.frames[1].image
    // 200 dimmed by 40% is 120; the 1×1 overlay sits at the centre of the 4×2 frame.
    expect(grayAt(overlaid, 0, 0)).toBe(120)
    expect(grayAt(overlaid, 1, 0)).toBe(120)
    expect(grayAt(overlaid, 2, 1)).toBe(100)
  })

  test('ends on the last screen even when the flow leaves it no time', async () => {
    const { graph, a, b } = setup()
    graph.updateNode(a, {
      prototypeReactions: [
        after(0.3, {
          type: 'NODE',
          nodeId: b,
          navigation: 'NAVIGATE',
          transition: { type: 'INSTANT', duration: 0 },
          overlayPosition: 'CENTER'
        })
      ]
    })
    const timeline = planTimeline(graph, { startFrameId: a, maxMs: 10_000, tailMs: 0 })
    const { render } = flatRenderer(graph, { [a]: 200, [b]: 100 })
    const sink = recordingSink()

    await recordPrototype(graph, timeline, render, sink, { width: 4, height: 2, fps: 10 })

    expect(sink.frames.map((frame) => grayAt(frame.image, 1, 0))).toEqual([200, 200, 100])
  })

  test('stops when cancelled', async () => {
    const { graph, a, b } = setup()
    graph.updateNode(a, {
      prototypeReactions: [
        after(1, {
          type: 'NODE',
          nodeId: b,
          navigation: 'NAVIGATE',
          transition: { type: 'INSTANT', duration: 0 },
          overlayPosition: 'CENTER'
        })
      ]
    })
    const timeline = planTimeline(graph, { startFrameId: a, maxMs: 10_000, tailMs: 100 })
    const controller = new AbortController()
    const sink = recordingSink()
    const { render } = flatRenderer(graph, {})

    const recording = recordPrototype(graph, timeline, render, sink, {
      width: 4,
      height: 2,
      fps: 10,
      signal: controller.signal,
      onProgress: (done) => {
        if (done === 3) controller.abort()
      }
    })

    await expect(recording).rejects.toThrow()
    expect(sink.frames.length).toBeLessThan(5)
    // The encoder is released rather than left holding frames it will never finish.
    expect(sink.cancelled()).toBe(true)
  })

  test('places rotated, flipped, and nested-turned frames at their world-space bounds', async () => {
    const { graph, a } = setup()
    graph.updateNode(a, { rotation: 90 })
    const flipped = graph.createNode('FRAME', graph.getPages()[0].id, {
      name: 'Flipped',
      x: 200,
      y: 0,
      width: 40,
      height: 20,
      flipX: true
    })
    const parent = graph.createNode('FRAME', graph.getPages()[0].id, {
      name: 'Parent',
      x: 400,
      y: 100,
      width: 100,
      height: 100,
      rotation: 90
    })
    const nested = graph.createNode('FRAME', parent.id, {
      name: 'Nested',
      x: 10,
      y: 20,
      width: 40,
      height: 20
    })

    const renderWorld: RenderFrame = (frameId, scale, source = graph) => {
      const bounds = computeContentBounds(source, [frameId])
      if (!bounds) return Promise.resolve(null)
      return Promise.resolve(
        filledImage(
          Math.ceil((bounds.maxX - bounds.minX) * scale),
          Math.ceil((bounds.maxY - bounds.minY) * scale),
          { r: 200 / 255, g: 200 / 255, b: 200 / 255, a: 1 }
        )
      )
    }

    for (const [frameId, width, height] of [
      [a, 2, 4],
      [flipped.id, 4, 2],
      [nested.id, 2, 4]
    ] as const) {
      const timeline: Timeline = {
        segments: [
          {
            kind: 'hold',
            startMs: 0,
            endMs: 100,
            session: { frameId, startFrameId: frameId, history: [], overlays: [] }
          }
        ],
        overlayPositions: {},
        durationMs: 100,
        loops: false,
        skippedClicks: [],
        truncated: false,
        steps: []
      }
      const sink = recordingSink()
      await recordPrototype(graph, timeline, renderWorld, sink, { width, height, fps: 10 })
      const frame = expectDefined(sink.frames[0]?.image, 'recorded frame')
      expect(grayAt(frame, 0, 0)).toBe(200)
      expect(grayAt(frame, width - 1, height - 1)).toBe(200)
    }
  })
})

describe('recording variables', () => {
  test("draws later screens from play's variable state, not the document", async () => {
    const graph = new SceneGraph()
    const pageId = graph.getPages()[0].id
    const collection = graph.createCollection('State')
    const count = graph.createVariable('count', 'FLOAT', collection.id, 0)
    const a = graph.createNode('FRAME', pageId, { name: 'A', x: 0, width: 40, height: 20 })
    const b = graph.createNode('FRAME', pageId, { name: 'B', x: 100, width: 40, height: 20 })
    const setButton = graph.createNode('FRAME', a.id, {
      name: 'Set',
      width: 10,
      height: 10,
      prototypeReactions: [
        {
          id: '5:1',
          trigger: { type: 'ON_CLICK', delay: 0 },
          actions: [
            { type: 'SET_VARIABLE', variableId: count.id, value: { kind: 'number', value: 1 } }
          ]
        }
      ]
    })
    const goButton = graph.createNode('FRAME', a.id, {
      name: 'Go',
      width: 10,
      height: 10,
      prototypeReactions: [
        {
          id: '5:2',
          trigger: { type: 'ON_CLICK', delay: 0 },
          actions: [
            {
              type: 'CONDITIONAL',
              blocks: [
                {
                  condition: {
                    kind: 'expression',
                    fn: 'EQUALS',
                    args: [
                      { kind: 'alias', variableId: count.id },
                      { kind: 'number', value: 1 }
                    ]
                  },
                  actions: [
                    {
                      type: 'NODE',
                      nodeId: b.id,
                      navigation: 'NAVIGATE',
                      transition: { type: 'INSTANT', duration: 0 },
                      overlayPosition: 'CENTER'
                    }
                  ]
                },
                { actions: [] }
              ]
            }
          ]
        }
      ]
    })
    const timeline = planTimeline(graph, {
      startFrameId: a.id,
      maxMs: 10_000,
      tailMs: 200,
      clicks: [
        { atMs: 100, nodeId: setButton.id },
        { atMs: 200, nodeId: goButton.id }
      ]
    })
    const seen: { frameId: string; value?: unknown }[] = []
    const render: RenderFrame = (frameId, scale, source) => {
      const mode = collection.modes[0]?.modeId
      seen.push({
        frameId,
        value: source && mode ? source.variables.get(count.id)?.valuesByMode[mode] : undefined
      })
      const bounds = graph.getAbsoluteBounds(frameId)
      return Promise.resolve(
        filledImage(Math.ceil(bounds.width * scale), Math.ceil(bounds.height * scale), {
          r: 0,
          g: 0,
          b: 0,
          a: 1
        })
      )
    }
    const sink = recordingSink()
    await recordPrototype(graph, timeline, render, sink, { width: 4, height: 2, fps: 10 })

    const laterA = seen.filter((entry) => entry.frameId === a.id)
    expect(laterA.some((entry) => entry.value === undefined)).toBe(true)
    expect(laterA.some((entry) => entry.value === 1)).toBe(true)
    expect(seen.some((entry) => entry.frameId === b.id && entry.value === 1)).toBe(true)
  })
})
