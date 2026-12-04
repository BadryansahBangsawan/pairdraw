import type { Canvas, Image, Paint } from 'canvaskit-wasm'

import type { SceneGraph } from '@pairdraw/scene-graph'
import { getWorldMatrix } from '@pairdraw/scene-graph/coordinate'
import Matrix from '@pairdraw/scene-graph/matrix'

import type { PresenceCursor, SkiaRenderer } from '#core/canvas/renderer'

const CURSOR_SIZE = 9
const LABEL_PADDING_X = 4
const LABEL_PADDING_Y = 2
const LABEL_FONT_SIZE = 10
const LABEL_OFFSET_X = 12
const LABEL_OFFSET_Y = 20
/** Longer names end with an ellipsis. */
const LABEL_MAX_WIDTH = 160
/** The provider mark before an agent's name, and the gap after it. */
const LABEL_LOGO_SIZE = 9
const LABEL_LOGO_GAP = 3
/** The newest outline's soft pulse, and how long a replaced one takes to fade. */
const FOCUS_PULSE_MS = 1200
const FOCUS_FADE_MS = 200
/** One sheen across what a finished preview built. */
const SHEEN_MS = 400

/** Decoded once per logo byte array; the app keeps one array per provider, so this is tiny. */
const labelLogoImages = new WeakMap<Uint8Array, Image | null>()
/** What a cursor's focus outline showed, so a newer element fades the old one out. */
export interface FocusTransition {
  current: Rect | null
  previous: Rect | null
  /** When the previous outline was replaced. */
  since: number
}

export const NO_FOCUS: FocusTransition = { current: null, previous: null, since: 0 }

/** Draw a world-space rectangle in the overlay's screen coordinates. */
function drawWorldRect(r: SkiaRenderer, canvas: Canvas, rect: Rect, paint: Paint) {
  canvas.drawRect(
    r.ck.XYWHRect(
      rect.x * r.zoom + r.panX,
      rect.y * r.zoom + r.panY,
      rect.width * r.zoom,
      rect.height * r.zoom
    ),
    paint
  )
}

function sameRect(a: Rect, b: Rect): boolean {
  return a.x === b.x && a.y === b.y && a.width === b.width && a.height === b.height
}

/** Move the outline to `focus`, keeping the one it replaces for its fade. */
export function nextFocus(
  state: FocusTransition,
  focus: Rect | undefined,
  now: number
): FocusTransition {
  if (!focus) return NO_FOCUS
  if (state.current && sameRect(state.current, focus)) return state
  return { current: focus, previous: state.current, since: now }
}

/** The outline to draw now: the current one, pulsing, and the replaced one fading out. */
export function focusOutlines(
  state: FocusTransition,
  pulse: boolean | undefined,
  now: number
): Array<{ rect: Rect; alpha: number }> {
  const outlines: Array<{ rect: Rect; alpha: number }> = []
  const age = now - state.since
  if (pulse && state.previous && age < FOCUS_FADE_MS) {
    outlines.push({ rect: state.previous, alpha: 0.75 * (1 - age / FOCUS_FADE_MS) })
  }
  if (state.current) {
    const alpha = pulse
      ? 0.35 + 0.65 * (0.5 + 0.5 * Math.sin((now / FOCUS_PULSE_MS) * 2 * Math.PI))
      : 0.75
    outlines.push({ rect: state.current, alpha })
  }
  return outlines
}

/** Each canvas keeps its own focus transitions, so two documents' agents never collide. */
const focusHistories = new WeakMap<SkiaRenderer, Map<string, FocusTransition>>()

function focusHistoryFor(r: SkiaRenderer): Map<string, FocusTransition> {
  const existing = focusHistories.get(r)
  if (existing) return existing
  const history = new Map<string, FocusTransition>()
  focusHistories.set(r, history)
  return history
}

/** The element being written, pulsing in the accent color, and the one it replaced fading out. */
function drawFocus(r: SkiaRenderer, canvas: Canvas, cursor: PresenceCursor) {
  if (cursor.kind !== 'agent') return
  const key = cursor.id ?? cursor.name
  const history = focusHistoryFor(r)
  const now = performance.now()
  const state = nextFocus(history.get(key) ?? NO_FOCUS, cursor.focus, now)
  if (state === NO_FOCUS) history.delete(key)
  else history.set(key, state)
  const { r: red, g, b } = cursor.color
  r.auxStroke.setStrokeWidth(2)
  r.auxStroke.setPathEffect(null)
  for (const { rect, alpha } of focusOutlines(state, cursor.pulse, now)) {
    if (alpha <= 0) continue
    r.auxStroke.setColor(r.ck.Color4f(red, g, b, alpha))
    drawWorldRect(r, canvas, rect, r.auxStroke)
  }
}

/** One soft pass of light across what a finished preview built. */
function drawSheen(r: SkiaRenderer, canvas: Canvas, cursor: PresenceCursor) {
  if (!cursor.sheen) return
  const age = performance.now() - cursor.sheen.at
  if (age < 0 || age >= SHEEN_MS) return
  const { rect } = cursor.sheen
  r.auxFill.setColor(r.ck.Color4f(1, 1, 1, 0.07 * Math.sin((age / SHEEN_MS) * Math.PI)))
  drawWorldRect(r, canvas, rect, r.auxFill)
}

function drawSelection(r: SkiaRenderer, canvas: Canvas, graph: SceneGraph, cursor: PresenceCursor) {
  drawSheen(r, canvas, cursor)
  drawFocus(r, canvas, cursor)
  if (!cursor.selection?.length && !cursor.outline?.length) return
  const { r: red, g, b } = cursor.color
  r.auxStroke.setColor(r.ck.Color4f(red, g, b, 0.6))
  r.auxStroke.setStrokeWidth(1.5)
  r.auxStroke.setPathEffect(null)
  // Outlines of what is not a layer yet, such as JSX an agent is still streaming.
  for (const rect of cursor.outline ?? []) drawWorldRect(r, canvas, rect, r.auxStroke)
  for (const nodeId of cursor.selection ?? []) {
    const node = graph.getNode(nodeId)
    if (!node) continue
    // Map the corners through the node's world matrix, as the shape is rendered, so the
    // box tracks rotation, flips, and parent transforms.
    const corners = Matrix.mapPoints(getWorldMatrix(node, graph), [
      0,
      0,
      node.width,
      0,
      node.width,
      node.height,
      0,
      node.height
    ])
    const box = new r.ck.PathBuilder()
    box.moveTo(corners[0] * r.zoom + r.panX, corners[1] * r.zoom + r.panY)
    for (let i = 2; i < corners.length; i += 2) {
      box.lineTo(corners[i] * r.zoom + r.panX, corners[i + 1] * r.zoom + r.panY)
    }
    box.close()
    const path = box.detachAndDelete()
    canvas.drawPath(path, r.auxStroke)
    path.delete()
  }
}

function arrowPath(r: SkiaRenderer, x: number, y: number) {
  const S = CURSOR_SIZE
  const builder = new r.ck.PathBuilder()
  builder.moveTo(x, y)
  builder.lineTo(x, y + S * 1.35)
  builder.lineTo(x + S * 0.38, y + S * 1.0)
  builder.lineTo(x + S * 0.72, y + S * 1.5)
  builder.lineTo(x + S * 0.92, y + S * 1.38)
  builder.lineTo(x + S * 0.58, y + S * 0.88)
  builder.lineTo(x + S * 1.0, y + S * 0.82)
  builder.close()
  return builder.detachAndDelete()
}

/** The pointer, filled with a person's color, or for an agent its owner's, and outlined in white. */
function drawArrow(r: SkiaRenderer, canvas: Canvas, x: number, y: number, cursor: PresenceCursor) {
  const path = arrowPath(r, x, y)
  r.auxStroke.setColor(r.ck.WHITE)
  r.auxStroke.setStrokeWidth(2)
  r.auxStroke.setPathEffect(null)
  canvas.drawPath(path, r.auxStroke)
  const { r: red, g, b } = cursor.color
  r.auxFill.setColor(r.ck.Color4f(red, g, b, 1))
  canvas.drawPath(path, r.auxFill)
  path.delete()
}

/** The provider's mark decoded for the canvas, or null while none is available. */
function labelLogo(r: SkiaRenderer, bytes: Uint8Array | undefined): Image | null {
  if (!bytes) return null
  const cached = labelLogoImages.get(bytes)
  if (cached !== undefined) return cached
  const image = r.ck.MakeImageFromEncoded(bytes)
  labelLogoImages.set(bytes, image)
  return image
}

/**
 * A name pill: filled for people; for agents outlined in the owner's color, with the
 * provider's real mark before the name when the app supplied one.
 */
function drawLabel(r: SkiaRenderer, canvas: Canvas, x: number, y: number, cursor: PresenceCursor) {
  const provider = r.fontProvider
  if (!cursor.name || !provider) return
  const { r: red, g, b } = cursor.color
  const color = r.ck.Color4f(red, g, b, 1)
  const agent = cursor.kind === 'agent'
  const logo = agent ? labelLogo(r, cursor.logo) : null
  const badge = logo ? LABEL_LOGO_SIZE + LABEL_LOGO_GAP : 0
  // The status climbs through its dots while the agent rests; the name stays first.
  const label = cursor.status ? `${cursor.name} ${cursor.status}` : cursor.name
  const pillX = x + LABEL_OFFSET_X - LABEL_PADDING_X
  const pillY = y + LABEL_OFFSET_Y - LABEL_FONT_SIZE - LABEL_PADDING_Y + 2
  const pillHeight = LABEL_FONT_SIZE + LABEL_PADDING_Y * 2
  // Shaped like other canvas labels: kerning, fallback fonts, and RTL names.
  r.labelParagraphCache.use(
    r.ck,
    provider,
    label,
    LABEL_FONT_SIZE,
    LABEL_MAX_WIDTH,
    agent ? color : r.ck.WHITE,
    r.fontGeneration,
    ({ paragraph, metrics }) => {
      const pill = r.ck.RRectXY(
        r.ck.XYWHRect(pillX, pillY, badge + metrics.width + LABEL_PADDING_X * 2, pillHeight),
        4,
        4
      )
      r.auxFill.setColor(agent ? r.ck.WHITE : color)
      canvas.drawRRect(pill, r.auxFill)
      if (agent) {
        r.auxStroke.setColor(color)
        r.auxStroke.setStrokeWidth(1)
        r.auxStroke.setPathEffect(null)
        canvas.drawRRect(pill, r.auxStroke)
        if (logo) {
          r.auxFill.setColor(r.ck.Color4f(1, 1, 1, 1))
          canvas.drawImageRect(
            logo,
            r.ck.XYWHRect(0, 0, logo.width(), logo.height()),
            r.ck.XYWHRect(
              pillX + LABEL_PADDING_X,
              pillY + (pillHeight - LABEL_LOGO_SIZE) / 2,
              LABEL_LOGO_SIZE,
              LABEL_LOGO_SIZE
            ),
            r.auxFill
          )
        }
      }
      canvas.drawParagraph(
        paragraph,
        pillX + LABEL_PADDING_X + badge,
        pillY + (pillHeight - metrics.height) / 2
      )
    }
  )
}

/** Cursors of people and agents in screen space, with outlines of what they selected. */
export function drawPresenceCursors(
  r: SkiaRenderer,
  canvas: Canvas,
  graph: SceneGraph,
  cursors?: PresenceCursor[]
): void {
  const history = focusHistoryFor(r)
  const drawn = new Set<string>()
  for (const cursor of cursors ?? []) {
    drawn.add(cursor.id ?? cursor.name)
    const x = cursor.x * r.zoom + r.panX
    const y = cursor.y * r.zoom + r.panY
    drawSelection(r, canvas, graph, cursor)
    drawArrow(r, canvas, x, y, cursor)
    drawLabel(r, canvas, x, y, cursor)
  }
  // A cursor no longer drawn (an agent at rest) leaves no outline to flash on its return.
  for (const key of history.keys()) if (!drawn.has(key)) history.delete(key)
}
