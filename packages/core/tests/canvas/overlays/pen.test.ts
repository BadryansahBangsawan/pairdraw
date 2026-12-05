import { afterEach, describe, expect, test } from 'bun:test'

import type { Canvas, Paint } from 'canvaskit-wasm'

import { createEditor, type Editor } from '@pairdraw/core'

import { drawPenOverlay } from '#core/canvas/overlays'
import type { SkiaRenderer } from '#core/canvas/renderer'
import { PEN_HANDLE_RADIUS } from '#core/constants'

type PathOp =
  | ['moveTo', number, number]
  | ['lineTo', number, number]
  | ['cubicTo', number, number, number, number, number, number]

type HandleLine = [number, number, number, number]
type HandleDot = [number, number]

function asDouble<T>(double: object): T {
  return double as T
}

function createPenOverlayHarness() {
  const previewOps: PathOp[] = []
  const handleLines: HandleLine[] = []
  const handleDots: HandleDot[] = []

  const vertexStroke = asDouble<Paint>({})
  const handlePaint = asDouble<Paint>({})
  const vertexFill = asDouble<Paint>({})
  const otherPaint = asDouble<Paint>({ setColor: () => undefined })

  class RecordingPathBuilder {
    readonly ops: PathOp[] = []

    moveTo(x: number, y: number) {
      this.ops.push(['moveTo', x, y])
    }

    lineTo(x: number, y: number) {
      this.ops.push(['lineTo', x, y])
    }

    cubicTo(cp1x: number, cp1y: number, cp2x: number, cp2y: number, ex: number, ey: number) {
      this.ops.push(['cubicTo', cp1x, cp1y, cp2x, cp2y, ex, ey])
    }

    detachAndDelete() {
      const { ops } = this
      return { ops, delete: () => undefined }
    }
  }

  const canvas = asDouble<Canvas>({
    drawPath: (path: { ops?: PathOp[] }, paint: Paint) => {
      if (paint === vertexStroke && path.ops) {
        previewOps.push(...path.ops)
      }
    },
    drawLine: (x1: number, y1: number, x2: number, y2: number, paint: Paint) => {
      if (paint === handlePaint) {
        handleLines.push([x1, y1, x2, y2])
      }
    },
    drawCircle: (cx: number, cy: number, radius: number, paint: Paint) => {
      if (paint === handlePaint && radius === PEN_HANDLE_RADIUS) {
        handleDots.push([cx, cy])
      }
    }
  })

  const renderer = asDouble<SkiaRenderer>({
    ck: { PathBuilder: RecordingPathBuilder },
    zoom: 1,
    panX: 0,
    panY: 0,
    penLiveStrokePaint: otherPaint,
    penPathPaint: otherPaint,
    penVertexFill: vertexFill,
    penVertexStroke: vertexStroke,
    penHandlePaint: handlePaint,
    auxFill: otherPaint,
    selColor: () => new Float32Array([0, 0, 1, 1])
  })

  return { renderer, canvas, previewOps, handleLines, handleDots }
}

let editor: Editor

afterEach(() => editor.dispose())

describe('drawPenOverlay closing preview', () => {
  test('pressing on the first vertex keeps the last vertex outgoing curve and handle marker', () => {
    editor = createEditor()
    editor.penAddVertex(0, 0)
    editor.penAddVertex(100, 0)
    editor.penAddVertex(100, 100)
    editor.penSetDragTangent(40, 0)
    editor.penSetPendingClose(true)

    const { renderer, canvas, previewOps, handleLines, handleDots } = createPenOverlayHarness()
    drawPenOverlay(renderer, canvas, editor.state.penState)

    expect(previewOps).toEqual([
      ['moveTo', 100, 100],
      ['cubicTo', 140, 100, 0, 0, 0, 0]
    ])
    expect(handleLines).toContainEqual([100, 100, 140, 100])
    expect(handleDots).toContainEqual([140, 100])
  })

  test('dragging on the first vertex previews both closing handles matching penCommit', () => {
    editor = createEditor()
    editor.penAddVertex(0, 0)
    editor.penAddVertex(100, 0)
    editor.penAddVertex(100, 100)
    editor.penSetDragTangent(40, 0)
    editor.penSetPendingClose(true)
    editor.penSetDragTangent(15, -30, {
      keepOpposite: true,
      oppositeTangent: { x: 0, y: 0 }
    })

    const { renderer, canvas, previewOps, handleLines, handleDots } = createPenOverlayHarness()
    drawPenOverlay(renderer, canvas, editor.state.penState)

    expect(previewOps).toEqual([
      ['moveTo', 100, 100],
      ['cubicTo', 140, 100, -15, 30, 0, 0]
    ])
    expect(handleLines).toContainEqual([100, 100, 140, 100])
    expect(handleDots).toContainEqual([140, 100])
    expect(handleLines).toContainEqual([0, 0, -15, 30])
    expect(handleDots).toContainEqual([-15, 30])
  })
})
