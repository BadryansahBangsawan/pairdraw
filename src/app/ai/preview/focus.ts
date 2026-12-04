import type { SceneGraph } from '@pairdraw/scene-graph'
import type { Rect } from '@pairdraw/scene-graph/primitives'

/** How long a new element takes to fade up and settle, never longer than this. */
export const CURSOR_ENTRANCE_MS = 180
/** How long a finished preview stays over the committed nodes while it hands off. */
export const PREVIEW_HANDOFF_MS = 140
/** One soft highlight across what the call built, once. */
export const BUILD_SHEEN_MS = 400

/** How far a timed move has come, eased out and clamped; reduced motion jumps to the end. */
export function easedProgress(elapsed: number, duration: number, animate = true): number {
  if (!animate) return 1
  const t = Math.min(1, Math.max(0, elapsed / duration))
  return 1 - (1 - t) ** 3
}

/** How far a new element's entrance has come. */
export function entranceProgress(elapsed: number, animate = true): number {
  return easedProgress(elapsed, CURSOR_ENTRANCE_MS, animate)
}

/** The layers whose source is new since `seen`, without those a new ancestor already brings. */
export function newElementIds(
  graph: SceneGraph,
  sources: ReadonlyMap<string, number>,
  seen: ReadonlySet<number>
): string[] {
  const fresh = new Set<string>()
  for (const [id, source] of sources) if (!seen.has(source)) fresh.add(id)
  return [...fresh].filter((id) => {
    const parentId = graph.getNode(id)?.parentId
    return !parentId || !fresh.has(parentId)
  })
}

/** The union of `rects`, or null when none has an extent. */
export function unionRects(rects: readonly Rect[]): Rect | null {
  if (rects.length === 0) return null
  let minX = Number.POSITIVE_INFINITY
  let minY = Number.POSITIVE_INFINITY
  let maxX = Number.NEGATIVE_INFINITY
  let maxY = Number.NEGATIVE_INFINITY
  for (const rect of rects) {
    minX = Math.min(minX, rect.x)
    minY = Math.min(minY, rect.y)
    maxX = Math.max(maxX, rect.x + rect.width)
    maxY = Math.max(maxY, rect.y + rect.height)
  }
  return { x: minX, y: minY, width: maxX - minX, height: maxY - minY }
}
