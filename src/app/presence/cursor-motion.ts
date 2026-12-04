import type { PresenceCursor } from '@pairdraw/core/canvas'
import type { Vector } from '@pairdraw/scene-graph/primitives'

import type { EditorStore } from '@/app/editor/active-store'
import { animationsEnabled } from '@/app/shell/motion'

import { agentActivityLabel } from './activity'
import {
  CURSOR_FLOAT_FRAME_MS,
  CURSOR_FLOAT_STOP_MS,
  CURSOR_IDLE_MS,
  NO_FLOAT,
  cursorFloat,
  cursorStatus,
  isCursorIdle,
  type FloatOffset
} from './idle'
import {
  CURSOR_GLIDE_MS,
  FOLLOW_GLIDE_MS,
  easeOutCubic,
  glideAt,
  retarget,
  type Glide
} from './motion'
import type { AgentActivity } from './types'

/** A cursor with the identity it keeps between updates, so it can glide rather than jump. */
export type TrackedCursor = PresenceCursor & { id: string; activity?: AgentActivity }

interface ViewGlide {
  center: Glide
  fromZoom: number
  toZoom: number
  /** Applies one step; the registry marks it as following's own viewport change. */
  move: (x: number, y: number, zoom: number) => void
}

/** A resting agent cursor's float: when it last moved, and what it shows now. */
interface IdleCursor {
  /** When its position last changed, which starts the wait before the float. */
  movedAt: number
  /** The float offset drawn most recently, so a move eases it out rather than snapping. */
  offset: FloatOffset
  /** The offset a move started from, easing to zero as the glide runs. */
  stopFrom: FloatOffset | null
  stopAt: number
}

/** One scheduled wake: a display frame for a glide, or a timed tick for a slow float. */
interface Frame {
  handle: ReturnType<typeof setTimeout>
  timed: boolean
}

interface Motion {
  targets: TrackedCursor[]
  glides: Map<string, Glide>
  idles: Map<string, IdleCursor>
  view: ViewGlide | null
  frame: Frame | null
  /** Previews and other callers that need frames for as long as they animate. */
  tasks: Set<(now: number) => boolean>
}

const motions = new WeakMap<EditorStore, Motion>()

function motionOf(store: EditorStore): Motion {
  let motion = motions.get(store)
  if (!motion) {
    motion = {
      targets: [],
      glides: new Map(),
      idles: new Map(),
      view: null,
      frame: null,
      tasks: new Set()
    }
    motions.set(store, motion)
  }
  return motion
}

function canAnimate(): boolean {
  return animationsEnabled.value && typeof requestAnimationFrame === 'function'
}

/** The cursor state the canvas draws, without the tracking fields the glide and float keep. */
function cursorAt(target: TrackedCursor, x: number, y: number, status?: string): PresenceCursor {
  const cursor: PresenceCursor = {
    id: target.id,
    kind: target.kind,
    name: target.name,
    color: target.color,
    x,
    y
  }
  if (target.selection) cursor.selection = target.selection
  if (target.outline) cursor.outline = target.outline
  if (target.focus) cursor.focus = target.focus
  if (target.pulse !== undefined) cursor.pulse = target.pulse
  if (target.sheen) cursor.sheen = target.sheen
  if (target.logo) cursor.logo = target.logo
  if (status) cursor.status = status
  return cursor
}

function stopFrame(motion: Motion): void {
  const frame = motion.frame
  if (!frame) return
  motion.frame = null
  if (frame.timed) clearTimeout(frame.handle)
  else if (typeof cancelAnimationFrame === 'function') cancelAnimationFrame(frame.handle)
}

/** Wakes at `delay` ms for a float tick, or on the next display frame for a glide. */
function schedule(store: EditorStore, motion: Motion, delay = 0): void {
  // A display frame needs the browser's frame loop; a timed wake works anywhere.
  if (motion.frame || (delay <= 0 && !canAnimate())) return
  const wake = (): void => {
    motion.frame = null
    step(store, motion, performance.now())
  }
  if (delay > 0) motion.frame = { handle: setTimeout(wake, delay), timed: true }
  else
    motion.frame = {
      handle: requestAnimationFrame(wake),
      timed: false
    }
}

/**
 * Draws every cursor where its glide is now, floats an agent's resting cursor, moves a following
 * view, and asks for the next frame. Display frames serve glides; a resting agent's float ticks
 * near 30 fps, and no frame is scheduled when nothing moves or rests.
 */
function step(store: EditorStore, motion: Motion, now: number): void {
  const animate = canAnimate()
  const visible = store.state.showRemoteCursors
  const progress = { moving: false, animating: false }
  let wake = Number.POSITIVE_INFINITY
  const cursors = motion.targets.map((target) => {
    const glide = motion.glides.get(target.id)
    let x = target.x
    let y = target.y
    if (glide) {
      const current = glideAt(glide, now)
      x = current.point.x
      y = current.point.y
      if (!current.done) progress.moving = true
    }
    if (target.kind !== 'agent' || !visible) return cursorAt(target, x, y)
    const idle = motion.idles.get(target.id)
    if (!idle) return cursorAt(target, x, y)
    let offset = NO_FLOAT
    let status: string | undefined
    const elapsed = now - idle.movedAt
    if (isCursorIdle(elapsed)) {
      const idleFor = elapsed - CURSOR_IDLE_MS
      status = cursorStatus(agentActivityLabel(target.activity), idleFor, animate)
      if (animate) {
        offset = cursorFloat(idleFor)
        progress.animating = true
      }
    } else {
      // Wake once when it becomes idle, so the label appears even with motion off.
      wake = Math.min(wake, idle.movedAt + CURSOR_IDLE_MS - now)
      if (animate && idle.stopFrom) {
        const age = now - idle.stopAt
        if (age < CURSOR_FLOAT_STOP_MS) {
          const ramp = 1 - easeOutCubic(age / CURSOR_FLOAT_STOP_MS)
          offset = { x: idle.stopFrom.x * ramp, y: idle.stopFrom.y * ramp }
          progress.animating = true
        }
      }
    }
    idle.offset = offset
    const zoom = store.state.zoom || 1
    return cursorAt(target, x + offset.x / zoom, y + offset.y / zoom, status)
  })
  // Previews animate their own frame state; the loop stops once every task is done.
  for (const task of motion.tasks) if (!task(now)) motion.tasks.delete(task)
  if (motion.tasks.size > 0) progress.animating = true
  // View → Multiplayer cursors hides people's and agents' cursors; they keep moving underneath.
  store.state.presenceCursors = visible ? cursors : []
  store.requestRepaint()
  const view = motion.view
  if (view) {
    const { point, done } = glideAt(view.center, now)
    const t = done ? 1 : (now - view.center.start) / view.center.duration
    // Zoom changes by ratio, so it eases evenly whether it doubles or halves.
    const zoom = view.fromZoom * (view.toZoom / view.fromZoom) ** Math.min(1, Math.max(0, t))
    view.move(point.x, point.y, zoom)
    if (done) motion.view = null
    else progress.moving = true
  }
  if (progress.moving) schedule(store, motion)
  else if (progress.animating) schedule(store, motion, CURSOR_FLOAT_FRAME_MS)
  else if (wake !== Number.POSITIVE_INFINITY) schedule(store, motion, Math.max(1, wake))
}

/**
 * Show people's and agents' cursors at `targets`. Each one glides from where it is drawn now;
 * a new one appears in place. With animations off, they move at once.
 */
export function showCursors(store: EditorStore, targets: TrackedCursor[]): void {
  const motion = motionOf(store)
  const now = performance.now()
  const animate = canAnimate()
  const ids = new Set(targets.map((cursor) => cursor.id))
  for (const id of motion.glides.keys()) if (!ids.has(id)) motion.glides.delete(id)
  for (const id of motion.idles.keys()) if (!ids.has(id)) motion.idles.delete(id)
  for (const cursor of targets) {
    const to = { x: cursor.x, y: cursor.y }
    const previous = animate ? motion.glides.get(cursor.id) : undefined
    motion.glides.set(cursor.id, retarget(previous, to, now, CURSOR_GLIDE_MS))
    if (cursor.kind !== 'agent') continue
    const was = motion.targets.find((entry) => entry.id === cursor.id)
    const idle = motion.idles.get(cursor.id)
    if (!idle) {
      motion.idles.set(cursor.id, {
        movedAt: now,
        offset: NO_FLOAT,
        stopFrom: null,
        stopAt: now
      })
    } else if (!was || was.x !== cursor.x || was.y !== cursor.y) {
      // A new position ends the float from where it is drawn, and the glide takes over.
      idle.movedAt = now
      idle.stopFrom = idle.offset
      idle.stopAt = now
    }
  }
  stopFrame(motion)
  motion.targets = targets
  step(store, motion, now)
}

/**
 * Ask for frames while `tick` returns true, on the same loop as the cursors. Callers own their
 * state: the tick updates it and asks for a repaint; returning false lets the loop go quiet.
 */
export function animateFrames(store: EditorStore, tick: (now: number) => boolean): () => void {
  const motion = motionOf(store)
  motion.tasks.add(tick)
  stopFrame(motion)
  step(store, motion, performance.now())
  return () => {
    motion.tasks.delete(tick)
  }
}

/** Show or hide people's and agents' cursors (View → Multiplayer cursors). */
export function toggleRemoteCursors(store: EditorStore): void {
  store.state.showRemoteCursors = !store.state.showRemoteCursors
  const motion = motionOf(store)
  stopFrame(motion)
  step(store, motion, performance.now())
}

/** The world point at the center of the view. */
function viewCenter(store: EditorStore): Vector {
  const screen = store.viewportCanvasCenter()
  return {
    x: (screen.x - store.state.panX) / store.state.zoom,
    y: (screen.y - store.state.panY) / store.state.zoom
  }
}

/**
 * Pan the view so `point` is centered, at `zoom`, gliding there from where it looks now. `move`
 * applies each step. With animations off, the view moves at once.
 */
export function glideViewTo(
  store: EditorStore,
  point: Vector,
  zoom: number,
  move: (x: number, y: number, zoom: number) => void
): void {
  const motion = motionOf(store)
  if (!canAnimate()) {
    motion.view = null
    move(point.x, point.y, zoom)
    return
  }
  const now = performance.now()
  const current = motion.view
    ? { center: glideAt(motion.view.center, now).point, zoom: store.state.zoom }
    : { center: viewCenter(store), zoom: store.state.zoom }
  if (current.center.x === point.x && current.center.y === point.y && current.zoom === zoom) return
  motion.view = {
    center: { from: current.center, to: point, start: now, duration: FOLLOW_GLIDE_MS },
    fromZoom: current.zoom,
    toZoom: zoom,
    move
  }
  // A float tick waiting in the background must not delay the view's first frame.
  stopFrame(motion)
  schedule(store, motion)
}

/** Stop a view glide in place, as when following ends. */
export function stopViewGlide(store: EditorStore): void {
  motionOf(store).view = null
}

/** Stop every cursor frame and timer, as when the store is disposed. */
export function stopCursorMotion(store: EditorStore): void {
  const motion = motionOf(store)
  stopFrame(motion)
  motion.targets = []
  motion.glides.clear()
  motion.idles.clear()
  motion.view = null
  store.state.presenceCursors = []
}
