<script setup lang="ts">
// oxlint-disable-next-line pairdraw/vue-component-file-pascal-case -- `.ce.vue` keeps its styles in its script (`show.ts`)
import { computed, onMounted, onUnmounted, useTemplateRef, watch } from 'vue'

import { fit, reveal, zoomAt, type Box, type Camera } from './camera'
import { boxOf, layerAt, type TreeLayer } from './layers'
import type { ViewerWords } from './words'

/** A drawn part of the page: an image of its own, so nothing in it can run or load anything. */
export interface DrawnPart extends Box {
  id: string
  url: string
}

const { tree, parts, whole, words } = defineProps<{
  tree: readonly TreeLayer[]
  parts: readonly DrawnPart[]
  /** Everything on the page. */
  whole: Box | null
  words: ViewerWords
}>()
const selected = defineModel<number>({ required: true })

/** The panels' share of a wide window, which a page is not fitted under. */
const WIDE = { left: 344, top: 116, right: 32, bottom: 130 }
/** On a phone the layers lie over the page's top third (`DesignViewer`, `.side`). */
const NARROW = { left: 16, top: 100, right: 16, bottom: 122 }
const LAYERS_SHARE = 0.34
const NUDGE = 80

const stage = useTemplateRef<HTMLDivElement>('stage')
const world = useTemplateRef<HTMLDivElement>('world')
const frame = useTemplateRef<HTMLDivElement>('frame')
const chosen = computed(() => (selected.value >= 0 ? tree[selected.value] : undefined))

let camera: Camera = { x: 0, y: 0, scale: 1 }
let frameRequest = 0
let settle = 0
let moved = false

function draw(): void {
  frameRequest = 0
  if (world.value) {
    world.value.style.transform = `translate(${camera.x}px, ${camera.y}px) scale(${camera.scale})`
  }
  const layer = chosen.value
  if (!frame.value || !layer) return
  const [a, b, c, d, e, f] = layer.at
  const { scale, x, y } = camera
  // The frame keeps its own thickness, so its size is scaled instead of its drawing.
  frame.value.style.width = `${layer.w * scale}px`
  frame.value.style.height = `${layer.h * scale}px`
  frame.value.style.transform = `matrix(${a}, ${b}, ${c}, ${d}, ${e * scale + x}, ${f * scale + y})`
}

function move(next: Camera): void {
  camera = next
  frameRequest ||= requestAnimationFrame(draw)
  // While it moves the page is one picture; at rest it is drawn anew at its size.
  world.value?.setAttribute('data-moving', '')
  window.clearTimeout(settle)
  settle = window.setTimeout(() => world.value?.removeAttribute('data-moving'), 160)
}

function room(): Box {
  const width = stage.value?.clientWidth ?? 0
  const height = stage.value?.clientHeight ?? 0
  const edge = width > 900 ? WIDE : { ...NARROW, top: NARROW.top + height * LAYERS_SHARE }
  return {
    x: edge.left,
    y: edge.top,
    w: Math.max(50, width - edge.left - edge.right),
    h: Math.max(50, height - edge.top - edge.bottom)
  }
}

function showAll(): void {
  if (whole) move(fit(whole, room()))
}

function wheel(event: WheelEvent): void {
  event.preventDefault()
  moved = true
  const line = event.deltaMode === 1 ? 16 : 1
  if (event.ctrlKey || event.metaKey) {
    move(zoomAt(camera, Math.exp(-event.deltaY * line * 0.01), event.clientX, event.clientY))
    return
  }
  const sideways = event.shiftKey && event.deltaX === 0
  const dx = sideways ? event.deltaY : event.deltaX
  const dy = sideways ? 0 : event.deltaY
  move({ ...camera, x: camera.x - dx * line, y: camera.y - dy * line })
}

const fingers = new Map<number, Pick<Box, 'x' | 'y'>>()
let travelled = 0

function down(event: PointerEvent): void {
  if (event.button > 1 || !stage.value) return
  stage.value.setPointerCapture(event.pointerId)
  if (fingers.size === 0) travelled = 0
  fingers.set(event.pointerId, { x: event.clientX, y: event.clientY })
}

function drag(event: PointerEvent): void {
  const before = fingers.get(event.pointerId)
  if (!before) return
  const now = { x: event.clientX, y: event.clientY }
  travelled += Math.hypot(now.x - before.x, now.y - before.y)
  const other = [...fingers].find(([id]) => id !== event.pointerId)?.[1]
  fingers.set(event.pointerId, now)
  if (travelled < 4) return
  moved = true
  if (!other) {
    move({ ...camera, x: camera.x + now.x - before.x, y: camera.y + now.y - before.y })
    return
  }
  const apart = Math.hypot(before.x - other.x, before.y - other.y) || 1
  const factor = Math.hypot(now.x - other.x, now.y - other.y) / apart
  const zoomed = zoomAt(camera, factor, (now.x + other.x) / 2, (now.y + other.y) / 2)
  const shift = { x: (now.x - before.x) / 2, y: (now.y - before.y) / 2 }
  move({ ...zoomed, x: zoomed.x + shift.x, y: zoomed.y + shift.y })
}

function up(event: PointerEvent): void {
  if (!fingers.delete(event.pointerId) || fingers.size > 0 || event.type !== 'pointerup') return
  if (travelled >= 4) return
  const x = (event.clientX - camera.x) / camera.scale
  const y = (event.clientY - camera.y) / camera.scale
  selected.value = layerAt(tree, x, y, selected.value)
}

function press(event: KeyboardEvent): void {
  if (event.ctrlKey || event.metaKey || event.altKey) return
  const { x, y, w, h } = room()
  const zoom = (factor: number): void => move(zoomAt(camera, factor, x + w / 2, y + h / 2))
  const pan = (dx: number, dy: number): void =>
    move({ ...camera, x: camera.x + dx, y: camera.y + dy })
  const keys: Record<string, () => void> = {
    ArrowLeft: () => pan(NUDGE, 0),
    ArrowRight: () => pan(-NUDGE, 0),
    ArrowUp: () => pan(0, NUDGE),
    ArrowDown: () => pan(0, -NUDGE),
    '+': () => zoom(1.25),
    '=': () => zoom(1.25),
    '-': () => zoom(0.8),
    '0': showAll
  }
  const act = keys[event.key]
  if (!act) return
  event.preventDefault()
  moved = true
  act()
}

/** Brings a layer chosen elsewhere into sight. */
function show(index: number): void {
  const layer = tree[index]
  if (layer) move(reveal(camera, boxOf(layer), room()))
}

function resized(): void {
  if (!moved) showAll()
}

let watching: ResizeObserver | undefined
onMounted(() => {
  if (!stage.value) return
  // Vue's own listener is passive, and the page must not scroll under the canvas.
  stage.value.addEventListener('wheel', wheel, { passive: false })
  watching = new ResizeObserver(resized)
  watching.observe(stage.value)
})
onUnmounted(() => {
  watching?.disconnect()
  cancelAnimationFrame(frameRequest)
  window.clearTimeout(settle)
})
watch(
  () => whole,
  () => {
    moved = false
    showAll()
  }
)
watch(chosen, () => (frameRequest ||= requestAnimationFrame(draw)), { flush: 'post' })

defineExpose({ show })
</script>

<template>
  <div
    ref="stage"
    class="stage canvas-dots"
    role="application"
    tabindex="0"
    :aria-label="words.canvas"
    aria-describedby="viewer-canvas-help"
    @pointerdown="down"
    @pointermove="drag"
    @pointerup="up"
    @pointercancel="up"
    @keydown="press"
  >
    <span id="viewer-canvas-help" hidden>{{ words.canvasHelp }}</span>
    <div ref="world" class="world">
      <img
        v-for="part in parts"
        :key="part.id"
        :src="part.url"
        :style="{
          left: `${part.x}px`,
          top: `${part.y}px`,
          width: `${part.w}px`,
          height: `${part.h}px`
        }"
        alt=""
        draggable="false"
      />
    </div>
    <div v-if="chosen" ref="frame" class="frame" aria-hidden="true">
      <i /><i /><i /><i />
      <span>{{ Math.round(chosen.w) }} × {{ Math.round(chosen.h) }}</span>
    </div>
  </div>
</template>

<style scoped>
.stage {
  position: absolute;
  inset: 0;
  overflow: hidden;
  cursor: grab;
  touch-action: none;
  user-select: none;
}

.stage:active {
  cursor: grabbing;
}

.stage:focus-visible {
  outline: 3px solid var(--pd-accent);
  outline-offset: -3px;
}

.world {
  position: absolute;
  top: 0;
  left: 0;
  transform-origin: 0 0;
}

.world[data-moving] {
  will-change: transform;
}

.world img {
  position: absolute;
  max-width: none;
}

.frame {
  position: absolute;
  top: 0;
  left: 0;
  box-sizing: border-box;
  outline: 2px solid #141512;
  transform-origin: 0 0;
  pointer-events: none;
}

.frame i {
  position: absolute;
  box-sizing: border-box;
  border: 3px solid #141512;
  width: 12px;
  height: 12px;
  background: #fff;
}

.frame i:nth-of-type(odd) {
  left: -6px;
}

.frame i:nth-of-type(even) {
  right: -6px;
}

.frame i:nth-of-type(-n + 2) {
  top: -6px;
}

.frame i:nth-of-type(n + 3) {
  bottom: -6px;
}

.frame span {
  position: absolute;
  top: calc(100% + 14px);
  left: 50%;
  border-radius: 13px;
  padding: 0 14px;
  background: #141512;
  color: #fff;
  font: 600 13px/26px var(--pd-body);
  white-space: nowrap;
  transform: translateX(-50%);
}
</style>
