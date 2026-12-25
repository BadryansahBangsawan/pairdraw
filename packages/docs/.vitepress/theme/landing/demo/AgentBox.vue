<script setup lang="ts">
import { clamp } from 'es-toolkit/math'
import { computed, onMounted, onUnmounted, shallowRef, watch } from 'vue'
import IconDices from '~icons/lucide/dices'
import IconDownload from '~icons/lucide/download'

import AgentPointer from '../agents/AgentPointer.vue'
import { agentOf } from '../agents/agents'
import { useLandingMessages } from '../content/messages'
import { saveFile } from '../files/save'
import { followPointer, type DragMove } from '../motion/useDrag'
import { useTour } from '../tour/useTour'
import { paletteStyle, type Palette } from './palette'
import { planScene } from './plan'
import { SceneView } from './SceneView'

/** A box on the canvas and the scripted agent that fills it. */
export interface Box {
  x: number
  y: number
  width: number
  height: number
}

const { box, area, palette, drawing, wait } = defineProps<{
  box: Box
  /** The size of the canvas around it, to keep the agent and the buttons inside. */
  area: { width: number; height: number }
  palette: Palette
  /** The visitor is still drawing it. */
  drawing: boolean
  /** Milliseconds before the agent starts, or null while it waits for the visitor. */
  wait: number | null
}>()
const emit = defineEmits<{
  again: []
  /** A corner pulled, or the box moved: the new box, and whether the hand let go. */
  change: [box: Box, released: boolean]
}>()

const messages = useLandingMessages()
const { agent, scale, still, tool } = useTour()

const plan = computed(() => planScene(box.width, box.height))
/** -1 before the idea, 0 with the outlines, then one more for every block drawn. */
const step = shallowRef(-1)
const total = computed(() => plan.value.blocks.length)
const done = computed(() => step.value > total.value)
let timer = 0

function run(): void {
  window.clearTimeout(timer)
  if (still.value) {
    step.value = total.value + 1
    return
  }
  const next = (): void => {
    step.value += 1
    if (!done.value) timer = window.setTimeout(next, step.value === 0 ? 900 : 300)
  }
  next()
}

function wake(): void {
  window.clearTimeout(timer)
  step.value = -1
  if (!drawing && wait !== null) timer = window.setTimeout(run, still.value ? 0 : wait)
}
onMounted(wake)
watch(() => [box, wait, drawing, agent.value] as const, wake)
onUnmounted(() => window.clearTimeout(timer))

const color = computed(() => agentOf(agent.value).color)
const radius = computed(() => Math.min(30, box.width * 0.12, box.height * 0.12))
/** Whether the agent has its way round the box on the left, where the canvas has more room. */
const left = computed(() => box.x + box.width + 190 > area.width && box.x > 190)

const pointer = computed(() => {
  const { width, height } = box
  if (step.value >= 1 && !done.value) {
    const { outline } = plan.value.blocks[step.value - 1]
    return {
      x: outline.x + outline.width * 0.6,
      y: Math.min(outline.y + outline.height * 0.6, height - 30)
    }
  }
  const side = left.value ? -34 : width
  if (done.value) return { x: side, y: height - 48 }
  return { x: left.value ? -68 : -68, y: height * 0.4 }
})
/** Its tag turns inward where it would leave the canvas. */
const tagSide = computed(() => {
  const at = box.x + pointer.value.x
  if (step.value < 1) return at > 200 ? 'left' : 'right'
  return at + 210 > area.width ? 'left' : 'right'
})
const says = computed(() => {
  if (step.value < 1) return messages.value.draw.idea
  return done.value ? messages.value.draw.done : messages.value.draw.drawing
})

const trail = computed(() => {
  const { width, height } = box
  const top = Math.min(72, height * 0.2)
  const end = height - 46
  const bend = left.value ? -85 : 85
  const from = left.value ? 0 : width
  return `M${from} ${top}C${from + bend} ${top + 4} ${from + bend} ${end - 22} ${from + 4} ${end}`
})
/** The buttons stand beside the box while there is room, else under or in it. */
const bar = computed(() => {
  const beside = box.x - 275 > 0 && area.width > 700
  if (beside) return { left: '-16px', top: `${box.height * 0.78}px`, translate: '-100% 0' }
  const under = box.y + box.height + 74 < area.height
  const middle = clamp(box.width / 2, 140 - box.x, Math.max(area.width - box.x - 140, 140 - box.x))
  return {
    left: `${middle}px`,
    top: `${under ? box.height + 14 : box.height - 72}px`,
    translate: '-50% 0'
  }
})

const making = shallowRef(false)
const failed = shallowRef(false)

async function take(): Promise<void> {
  making.value = true
  failed.value = false
  try {
    const { writeFig } = await import('./fig')
    const bytes = await writeFig({
      name: 'Kopi Senja',
      width: Math.round(box.width),
      height: Math.round(box.height),
      radius: Math.round(radius.value),
      nodes: plan.value.blocks.map((block) => block.node),
      palette
    })
    saveFile('Kopi Senja.fig', bytes)
  } catch (error) {
    console.error('The .fig could not be written', error)
    failed.value = true
  } finally {
    making.value = false
  }
}

function drag(event: PointerEvent, resize: boolean): void {
  if (!resize && tool.value !== 'move') return
  const start = { x: event.clientX, y: event.clientY, box }
  const at = (pointer: DragMove): Box => {
    const dx = (pointer.x - start.x) / scale.value
    const dy = (pointer.y - start.y) / scale.value
    return resize
      ? { ...start.box, width: start.box.width + dx, height: start.box.height + dy }
      : { ...start.box, x: start.box.x + dx, y: start.box.y + dy }
  }
  followPointer(event, {
    move: (pointer) => emit('change', at(pointer), false),
    release(pointer, moved) {
      if (moved) emit('change', at(pointer), true)
    }
  })
}

const NUDGE: Readonly<Record<string, readonly [number, number]>> = {
  ArrowLeft: [-16, 0],
  ArrowRight: [16, 0],
  ArrowUp: [0, -16],
  ArrowDown: [0, 16]
}

/** Arrow keys pull the corner, with Shift they move the whole box. */
function nudge(event: KeyboardEvent): void {
  const by = NUDGE[event.key]
  if (!by) return
  event.preventDefault()
  emit(
    'change',
    event.shiftKey
      ? { ...box, x: box.x + by[0], y: box.y + by[1] }
      : { ...box, width: box.width + by[0], height: box.height + by[1] },
    true
  )
}
</script>

<template>
  <div
    class="agent-box"
    :class="{ done, movable: tool === 'move' }"
    :style="{
      left: `${box.x}px`,
      top: `${box.y}px`,
      width: `${box.width}px`,
      height: `${box.height}px`,
      '--agent': color,
      '--round': `${radius}px`,
      ...paletteStyle(palette)
    }"
    data-grab
    data-own-keys
    @pointerdown="drag($event, false)"
  >
    <div class="paper" data-role="paper">
      <template v-for="({ outline, node }, index) in plan.blocks" :key="index">
        <span
          v-if="step >= 0 && step <= index"
          class="outline"
          :style="{
            left: `${outline.x}px`,
            top: `${outline.y}px`,
            width: `${outline.width}px`,
            height: `${outline.height}px`,
            borderRadius: `${outline.radius}px`,
            animationDelay: `${index * 70}ms`
          }"
        />
        <span v-else-if="step > index" class="drawn"><SceneView :nodes="[node]" /></span>
      </template>
    </div>
    <template v-if="!done">
      <i class="node" data-corner="tl" /><i class="node" data-corner="tr" />
      <i class="node" data-corner="bl" />
      <span class="size">{{ Math.round(box.width) }} × {{ Math.round(box.height) }}</span>
    </template>
    <svg v-if="done" class="trail" aria-hidden="true" :style="{ color }">
      <path :d="trail" pathLength="1" />
      <rect
        :x="(left ? 0 : box.width) - 4"
        :y="Math.min(72, box.height * 0.2) - 4"
        width="8"
        height="8"
        rx="1.5"
      />
    </svg>
    <button
      type="button"
      class="handle"
      :aria-label="`${messages.dock.box}, ${Math.round(box.width)} × ${Math.round(box.height)}`"
      @pointerdown="drag($event, true)"
      @keydown="nudge"
    >
      <span v-if="!done" class="you">{{ messages.draw.you }}</span>
    </button>
    <span
      v-if="step >= 0"
      class="hand"
      aria-hidden="true"
      :style="{ transform: `translate(${pointer.x}px, ${pointer.y}px)` }"
    >
      <AgentPointer :agent :says :side="tagSide" />
    </span>
    <div v-if="done" class="bar" :style="bar" @pointerdown.stop>
      <button type="button" class="take" :disabled="making" @click="take">
        <IconDownload />{{ messages.draw.take }}
      </button>
      <button type="button" class="again" @click="emit('again')">
        <IconDices />{{ messages.draw.again }}
      </button>
    </div>
    <p class="site-hidden" aria-live="polite">
      {{
        failed ? messages.draw.failed : done ? `${agentOf(agent).name} ${messages.draw.done}` : ''
      }}
    </p>
    <p v-if="failed" class="failed" aria-hidden="true">{{ messages.draw.failed }}</p>
  </div>
</template>

<style scoped>
.agent-box {
  position: absolute;
  box-sizing: border-box;
  z-index: 3;
}

.movable {
  cursor: grab;
}

.paper {
  position: absolute;
  inset: 0;
  overflow: hidden;
  background: rgb(255 255 255 / 0.5);
  box-shadow: 0 0 0 2px #141512;
  transition:
    border-radius 0.4s var(--pd-pop),
    background 0.3s;
}

.done .paper {
  border-radius: var(--round);
  background: var(--demo-paper);
  box-shadow: 0 14px 40px rgb(20 21 18 / 0.16);
}

.outline {
  position: absolute;
  box-sizing: border-box;
  border: 1.5px dashed var(--agent);
  background: color-mix(in srgb, var(--agent) 8%, transparent);
  animation: outline 0.35s var(--pd-pop) backwards;
}

.drawn {
  position: absolute;
  inset: 0;
  animation: drawn 0.32s var(--pd-pop);
}

@keyframes outline {
  from {
    opacity: 0;
    transform: scale(0.94);
  }
}

@keyframes drawn {
  from {
    opacity: 0;
    transform: translateY(10px);
  }
}

.node {
  position: absolute;
  box-sizing: border-box;
  border: 3px solid #141512;
  border-radius: 2px;
  width: 12px;
  height: 12px;
  background: #fff;
}

.node[data-corner='tl'] {
  top: -6px;
  left: -6px;
}

.node[data-corner='tr'] {
  top: -6px;
  right: -6px;
}

.node[data-corner='bl'] {
  bottom: -6px;
  left: -6px;
}

.size {
  position: absolute;
  top: calc(100% + 14px);
  left: 50%;
  border-radius: 13px;
  padding: 0 16px;
  background: #141512;
  color: #f2f1ec;
  font: 700 max(12px, calc(12px / var(--s, 1))) / 26px var(--pd-body);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  transform: translateX(-50%);
}

.handle {
  position: absolute;
  right: -22px;
  bottom: -22px;
  z-index: 2;
  border: 0;
  border-radius: 50%;
  width: 44px;
  height: 44px;
  background: none;
  cursor: nwse-resize;
  touch-action: none;
}

.handle::before {
  position: absolute;
  inset: 12px;
  border: 1.5px solid #fff;
  border-radius: 50%;
  background: var(--pd-accent);
  content: '';
  transition: transform 0.2s var(--pd-pop);
}

.handle:hover::before {
  transform: scale(1.25);
}

.done .handle:not(:hover, :focus-visible)::before {
  opacity: 0;
}

.handle::after {
  position: absolute;
  inset: -6px;
  border: 1.5px solid var(--pd-accent);
  border-radius: 50%;
  background: rgb(255 91 46 / 0.25);
  content: '';
}

.tour .handle::after,
.done .handle::after,
html:not(.tour) .you {
  display: none;
}

.you {
  position: absolute;
  top: 54px;
  left: 44px;
  border-radius: 6px 16px 16px;
  padding: 0 14px;
  background: var(--pd-accent);
  color: #141512;
  font: 700 13px/32px var(--pd-body);
  pointer-events: none;
}

.hand {
  position: absolute;
  top: 0;
  left: 0;
  z-index: 3;
  transition: transform 0.34s var(--pd-glide);
  pointer-events: none;
}

.trail {
  position: absolute;
  inset: 0;
  overflow: visible;
  width: 100%;
  height: 100%;
  pointer-events: none;
}

.trail path {
  fill: none;
  stroke: currentColor;
  stroke-dasharray: 1;
  stroke-width: 2;
  animation: trail 0.6s ease-out backwards;
}

.trail rect {
  fill: #fff;
  stroke: currentColor;
  stroke-width: 2.5;
}

@keyframes trail {
  from {
    stroke-dashoffset: 1;
  }

  to {
    stroke-dashoffset: 0;
  }
}

.bar {
  position: absolute;
  z-index: 4;
  display: flex;
  gap: 6px;
  border-radius: 29px;
  padding: 6px;
  background: #fff;
  box-shadow: 0 10px 30px rgb(20 21 18 / 0.16);
  cursor: default;
  animation: drawn 0.4s var(--pd-pop);
}

.bar button {
  display: flex;
  align-items: center;
  gap: 10px;
  border: 0;
  border-radius: 23px;
  padding: 0 22px 0 18px;
  height: 46px;
  background: #f2f1ec;
  color: #141512;
  font: 600 max(14px, calc(12px / var(--s, 1))) var(--pd-body);
  white-space: nowrap;
  cursor: pointer;
}

.bar .take {
  background: #141512;
  color: #f2f1ec;
}

.bar svg {
  width: 16px;
  height: 16px;
}

.failed {
  position: absolute;
  top: calc(100% + 10px);
  left: 0;
  margin: 0;
  border-radius: 12px;
  padding: 8px 14px;
  background: #fff;
  color: #b5360e;
  font: 600 14px var(--pd-body);
}
</style>

<style>
.demo-text {
  color: #22201c;
  font-family: var(--pd-body);
  line-height: 1.22;
  letter-spacing: -0.01em;
}
</style>
