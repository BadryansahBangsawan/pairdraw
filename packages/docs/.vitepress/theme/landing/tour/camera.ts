import { STOP_ON_MAP, STOPS } from './stops'

/** The size of the window, which is the size every stop has on the canvas. */
export interface View {
  width: number
  height: number
}

/** The middle of what is seen, in canvas pixels, and how large it is shown. */
export interface Camera {
  x: number
  y: number
  zoom: number
}

type Point = [number, number]

/** The handles of `ROUTE` between one stop and the next, on the map. */
const HANDLES: readonly [Point, Point][] = [
  [
    [230, 330],
    [330, 205]
  ],
  [
    [570, 205],
    [600, 560]
  ],
  [
    [820, 530],
    [860, 200]
  ],
  [
    [1080, 170],
    [1060, 560]
  ],
  [
    [1200, 590],
    [1200, 300]
  ]
]

const toCanvas = (point: Point, view: View): Point => [
  (point[0] / STOP_ON_MAP.width) * view.width,
  (point[1] / STOP_ON_MAP.height) * view.height
]

const middle = (stop: number): Point => [
  STOPS[stop].map.x + STOP_ON_MAP.width / 2,
  STOPS[stop].map.y + STOP_ON_MAP.height / 2
]

const mix = (a: number, b: number, t: number): number => a + (b - a) * t

function bezier(p: [Point, Point, Point, Point], t: number): Point {
  const u = 1 - t
  const at = (axis: 0 | 1): number =>
    u * u * u * p[0][axis] +
    3 * u * u * t * p[1][axis] +
    3 * u * t * t * p[2][axis] +
    t * t * t * p[3][axis]
  return [at(0), at(1)]
}

/** Where the camera rests on a stop: the stop fills the window. */
export function restCamera(stop: number, view: View): Camera {
  const [x, y] = toCanvas(middle(stop), view)
  return { x, y, zoom: 1 }
}

const ease = (t: number): number => (t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2)

/** How far the camera pulls back: enough to see both ends of the flight. */
function dip(from: number, to: number): number {
  return Math.abs(from - to) === 1 ? 0.66 : 0.76
}

/**
 * The camera `t` of the way from one stop to another. Neighbours are joined by the curve drawn
 * on the canvas; a longer jump goes straight.
 */
export function flight(from: number, to: number, t: number, view: View): Camera {
  if (t <= 0 || from === to) return restCamera(from, view)
  if (t >= 1) return restCamera(to, view)
  const way = ease(t)
  const zoom = 1 - dip(from, to) * Math.sin(Math.PI * way) ** 0.8
  if (Math.abs(from - to) === 1) {
    const first = Math.min(from, to)
    const [a, b] = HANDLES[first]
    const [x, y] = toCanvas(
      bezier([middle(first), a, b, middle(first + 1)], to > from ? way : 1 - way),
      view
    )
    return { x, y, zoom }
  }
  const start = restCamera(from, view)
  const end = restCamera(to, view)
  return { x: mix(start.x, end.x, way), y: mix(start.y, end.y, way), zoom }
}

/** Glides from anywhere, such as where a drag let go, to a stop. */
export function settle(from: Camera, to: number, t: number, view: View): Camera {
  const end = restCamera(to, view)
  const way = 1 - (1 - Math.min(Math.max(t, 0), 1)) ** 3
  return {
    x: mix(from.x, end.x, way),
    y: mix(from.y, end.y, way),
    zoom: mix(from.zoom, end.zoom, way)
  }
}

export function nearestStop(camera: Camera, view: View): number {
  let nearest = 0
  let least = Infinity
  for (const [index] of STOPS.entries()) {
    const rest = restCamera(index, view)
    const distance = Math.hypot((rest.x - camera.x) / view.width, (rest.y - camera.y) / view.height)
    if (distance < least) {
      least = distance
      nearest = index
    }
  }
  return nearest
}

/** The CSS transform of the canvas that shows what the camera sees. */
export function cameraTransform({ x, y, zoom }: Camera, view: View): string {
  const left = view.width / 2 - x * zoom
  const top = view.height / 2 - y * zoom
  return `translate3d(${left.toFixed(2)}px, ${top.toFixed(2)}px, 0) scale(${zoom.toFixed(4)})`
}
