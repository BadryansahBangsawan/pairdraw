export { default as CanvasRoot } from '#vue/canvas/CanvasRoot.vue'
export { default as CanvasSurface } from '#vue/canvas/CanvasSurface.vue'
export { CanvasStartError } from '#vue/canvas/surface/kit-loader'
export { useCanvasContext } from '#vue/canvas/context'
export type { CanvasContext } from '#vue/canvas/context'
export { default as PlayIslands } from '#vue/canvas/islands/IslandLayer.vue'
export { useCanvasInput } from './useCanvasInput'
export {
  animateViewport,
  easeViewport,
  interpolateViewport,
  isViewportTweening,
  setViewportMotion,
  stopViewportTween,
  VIEWPORT_TWEEN_MS
} from './viewport/tween'
export type { ViewportFrame } from './viewport/tween'
