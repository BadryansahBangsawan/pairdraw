/** Where the page stands on screen: a page point `p` is drawn at `p * scale + offset`. */
export interface Camera {
  x: number
  y: number
  scale: number
}

export interface Box {
  x: number
  y: number
  w: number
  h: number
}

/** A layer's own axes on the page: CSS `matrix(a, b, c, d, e, f)`. */
export type Place = readonly [number, number, number, number, number, number]

export const MIN_SCALE = 0.02
export const MAX_SCALE = 32

export function clampScale(scale: number): number {
  return Math.min(MAX_SCALE, Math.max(MIN_SCALE, scale))
}

/** The upright box around a placed layer. */
export function boundsOf(place: Place, w: number, h: number): Box {
  const [a, b, c, d, e, f] = place
  const xs = [e, e + a * w, e + c * h, e + a * w + c * h]
  const ys = [f, f + b * w, f + d * h, f + b * w + d * h]
  const x = Math.min(...xs)
  const y = Math.min(...ys)
  return { x, y, w: Math.max(...xs) - x, h: Math.max(...ys) - y }
}

/** The box around several boxes, or null for none. */
export function around(boxes: Iterable<Box>): Box | null {
  let all: Box | null = null
  for (const box of boxes) {
    if (!all) {
      all = { ...box }
      continue
    }
    const right = Math.max(all.x + all.w, box.x + box.w)
    const bottom = Math.max(all.y + all.h, box.y + box.h)
    all.x = Math.min(all.x, box.x)
    all.y = Math.min(all.y, box.y)
    all.w = right - all.x
    all.h = bottom - all.y
  }
  return all
}

/** The camera that shows all of `box` in `view`, never larger than life. */
export function fit(box: Box, view: Box): Camera {
  const scale = clampScale(Math.min(1, view.w / Math.max(1, box.w), view.h / Math.max(1, box.h)))
  return {
    scale,
    x: view.x + (view.w - box.w * scale) / 2 - box.x * scale,
    y: view.y + (view.h - box.h * scale) / 2 - box.y * scale
  }
}

/** Zooms by `factor` with the page point under the screen point kept where it is. */
export function zoomAt(camera: Camera, factor: number, x: number, y: number): Camera {
  const scale = clampScale(camera.scale * factor)
  const grown = scale / camera.scale
  return { scale, x: x - (x - camera.x) * grown, y: y - (y - camera.y) * grown }
}

/** Moves the camera as little as shows `box`, or shows it whole when it is larger than `view`. */
export function reveal(camera: Camera, box: Box, view: Box): Camera {
  const { scale } = camera
  if (box.w * scale > view.w || box.h * scale > view.h) return fit(box, view)
  const left = box.x * scale + camera.x
  const top = box.y * scale + camera.y
  const shift = (at: number, size: number, from: number, room: number): number =>
    Math.max(0, from - at) - Math.max(0, at + size - from - room)
  return {
    scale,
    x: camera.x + shift(left, box.w * scale, view.x, view.w),
    y: camera.y + shift(top, box.h * scale, view.y, view.h)
  }
}

/** Whether a page point lies in a placed layer. */
export function holds(place: Place, w: number, h: number, x: number, y: number): boolean {
  const [a, b, c, d, e, f] = place
  const turn = a * d - b * c
  if (turn === 0) return false
  const px = x - e
  const py = y - f
  const u = (d * px - c * py) / turn
  const v = (a * py - b * px) / turn
  return u >= 0 && v >= 0 && u <= w && v <= h
}
