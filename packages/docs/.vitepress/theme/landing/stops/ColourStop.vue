<script setup lang="ts">
import { computed, nextTick, onUnmounted, shallowRef, useTemplateRef } from 'vue'

import type { Vector } from '@pairdraw/scene-graph/primitives'

import { useLandingMessages } from '../content/messages'
import { fill } from '../content/messages/fill'
import {
  BRAND,
  contrast,
  INK,
  paletteStyle,
  ROLES,
  SWATCHES,
  tryPaint,
  type Role,
  type Swatch
} from '../demo/palette'
import { SceneView } from '../demo/SceneView'
import { detailScreen, fullBag, homeScreen } from '../demo/shop'
import { advance, homeward, speedOf, type Ball } from '../motion/throw'
import { followPointer } from '../motion/useDrag'
import { useFrames } from '../motion/useFrames'
import { useTour } from '../tour/useTour'
import StageTitle from '../ui/StageTitle.vue'

/** The third stop: thrown colours, and an app that follows them when its rules allow. */
const messages = useLandingMessages()
const { onCanvas, scale, still } = useTour()
const root = useTemplateRef<HTMLElement>('field')

/** The drawn places of the colours, and their sizes; small screens have their own five. */
const BALLS: readonly { name: Swatch; x: number; y: number; size: number }[] = [
  { name: 'cream', x: 76, y: 560, size: 140 },
  { name: 'caramel', x: 238, y: 590, size: 168 },
  { name: 'lamp', x: 420, y: 640, size: 116 },
  { name: 'matcha', x: 548, y: 596, size: 92 },
  { name: 'night', x: 566, y: 706, size: 104 }
]
const SMALL: readonly Swatch[] = ['caramel', 'matcha', 'chili', 'sky', 'sand']
const label = (name: Swatch): string => (contrast(INK, SWATCHES[name]) >= 4.5 ? INK : '#FFFFFF')

const palette = shallowRef(BRAND)
const colours = computed(() => paletteStyle(palette.value))
const news = shallowRef('')
/** Why a colour came back, where it hit. */
const refusal = shallowRef<{ x: number; y: number; text: string } | null>(null)
let refusalTimer = 0
onUnmounted(() => window.clearTimeout(refusalTimer))

function paint(name: Swatch, role: Role, at: Vector | null): boolean {
  const verdict = tryPaint(palette.value, role, SWATCHES[name])
  const colour = messages.value.colour.names[name]
  if (verdict.ok) {
    palette.value = verdict.palette
    news.value = capital(
      fill(messages.value.colour.changed, { colour, role: messages.value.colour.roles[role] })
    )
    refusal.value = null
    return true
  }
  const ratio = (Math.floor(verdict.ratio * 10) / 10).toFixed(1)
  news.value = capital(fill(messages.value.colour.refused, { colour, ratio }))
  if (at) {
    const { width } = area()
    refusal.value = {
      x: Math.min(Math.max(at.x, 150), width - 150),
      y: Math.max(at.y, onCanvas.value ? 230 : 90),
      text: news.value
    }
    window.clearTimeout(refusalTimer)
    refusalTimer = window.setTimeout(() => (refusal.value = null), 4200)
  }
  return false
}
/** Pixels a second: below this a flying colour comes down; no hand throws faster than the other. */
const LANDING = 480
const FASTEST = 2600
const capital = (text: string): string => text.charAt(0).toUpperCase() + text.slice(1)

/** The one colour in the air. */
interface Flight {
  element: HTMLElement
  name: Swatch
  home: Vector
  ball: Ball
  returning: boolean
}
let flight: Flight | null = null
const trail = shallowRef('')
const trailColor = shallowRef('#8E8DE0')
let points: string[] = []

function area(): { left: number; top: number; width: number; height: number } {
  const box = root.value?.getBoundingClientRect()
  return {
    left: box?.left ?? 0,
    top: box?.top ?? 0,
    width: (box?.width ?? 0) / scale.value,
    height: (box?.height ?? 0) / scale.value
  }
}

/** The role of the part of the app under a point of the stage. */
function roleAt(x: number, y: number): Role | null {
  const { left, top } = area()
  const under = document
    .elementsFromPoint(left + x * scale.value, top + y * scale.value)
    .find((element) => element.closest('.screen'))
  const name = under?.closest('[data-role]')?.getAttribute('data-role')
  return ROLES.find((role) => role === name) ?? null
}

function show({ element, home, ball }: Flight): void {
  element.style.transform = `translate(${ball.x - home.x}px, ${ball.y - home.y}px)`
}

function mark({ ball }: Flight): void {
  points.push(`${ball.x.toFixed(1)} ${ball.y.toFixed(1)}`)
  trail.value = `M${points.join('L')}`
}

function land(): void {
  if (!flight) return
  const { element } = flight
  element.style.transform = ''
  delete element.dataset.flying
  flight = null
  points = []
  trail.value = ''
}

const { start, stop } = useFrames((seconds): boolean => {
  if (!flight) return false
  if (flight.returning) {
    flight.ball = homeward(flight.ball, flight.home, seconds)
    const { ball, home } = flight
    show(flight)
    if (Math.hypot(ball.x - home.x, ball.y - home.y) < 0.6 && speedOf(ball) < 8) {
      land()
      return false
    }
    return true
  }
  flight.ball = advance(flight.ball, seconds, area())
  show(flight)
  mark(flight)
  const { ball } = flight
  const speed = speedOf(ball)
  const role = roleAt(ball.x, ball.y)
  // A colour sticks where it comes down, not to everything it flies over.
  if (role && speed < LANDING) {
    if (paint(flight.name, role, ball)) {
      splash(flight)
      return false
    }
    flight.ball = { ...ball, vx: -ball.vx * 0.9 - 500, vy: -Math.abs(ball.vy) * 0.6 - 420 }
    flight.returning = true
    return true
  }
  if (speed < LANDING / 4) flight.returning = true
  return true
})

/** The colour goes into the app, and a new drop of it grows at home. */
function splash(thrown: Flight): void {
  const { element } = thrown
  element.animate([{ opacity: 1 }, { opacity: 0, scale: 2.2 }], {
    duration: 240,
    easing: 'ease-out'
  }).onfinish = () => {
    if (flight !== thrown) return
    flight = null
    points = []
    trail.value = ''
    delete element.dataset.flying
    element.style.transform = ''
    element.animate([{ scale: 0 }, { scale: 1 }], {
      duration: 420,
      easing: 'cubic-bezier(0.34, 1.4, 0.64, 1)'
    })
  }
}

/** Which colour's list of places is open. */
const choosing = shallowRef<Swatch | null>(null)

function grab(event: PointerEvent, name: Swatch): void {
  if (event.button !== 0 || !(event.currentTarget instanceof HTMLElement)) return
  stop()
  land()
  const element = event.currentTarget
  const { left, top } = area()
  const own = element.getBoundingClientRect()
  const home = {
    x: (own.left + own.width / 2 - left) / scale.value,
    y: (own.top + own.height / 2 - top) / scale.value
  }
  const grip = {
    x: event.clientX - left - home.x * scale.value,
    y: event.clientY - top - home.y * scale.value
  }
  const thrown: Flight = {
    element,
    name,
    home,
    ball: { ...home, vx: 0, vy: 0, radius: own.width / scale.value / 2 },
    returning: false
  }
  flight = thrown
  trailColor.value = SWATCHES[name]
  let last = event.timeStamp
  followPointer(event, {
    move(at) {
      choosing.value = null
      element.dataset.flying = ''
      const x = (at.x - left - grip.x) / scale.value
      const y = (at.y - top - grip.y) / scale.value
      const passed = Math.max((at.at - last) / 1000, 0.004)
      last = at.at
      const { ball } = thrown
      // Half of the last speed evens out a shaky hand.
      thrown.ball = {
        ...ball,
        x,
        y,
        vx: ball.vx * 0.5 + ((x - ball.x) / passed) * 0.5,
        vy: ball.vy * 0.5 + ((y - ball.y) / passed) * 0.5
      }
      show(thrown)
      mark(thrown)
    },
    release(at, moved) {
      if (!moved) {
        land()
        return
      }
      // Held still before it was let go, it was put down, not thrown.
      const slower = Math.min(1, FASTEST / Math.max(speedOf(thrown.ball), 1))
      const kept = at.at - last > 90 ? 0 : slower
      const { vx, vy } = thrown.ball
      thrown.ball = { ...thrown.ball, vx: vx * kept, vy: vy * kept }
      if (still.value) {
        const { ball } = thrown
        const role = roleAt(ball.x, ball.y)
        if (role) paint(name, role, ball)
        land()
      } else start()
    }
  })
}

const list = useTemplateRef<HTMLElement>('list')
/** A click, or a key, lists the places a colour can go instead of throwing it. */
async function choose(name: Swatch): Promise<void> {
  if (flight) return
  choosing.value = choosing.value === name ? null : name
  await nextTick()
  list.value?.querySelector('button')?.focus()
}

function put(role: Role): void {
  const name = choosing.value
  if (!name) return
  const { width, height } = area()
  paint(name, role, onCanvas.value ? { x: 700, y: 660 } : { x: width / 2, y: height - 190 })
  close()
}

function close(): void {
  const name = choosing.value
  choosing.value = null
  const buttons = root.value?.querySelectorAll<HTMLElement>(`[data-ball="${name ?? ''}"]`) ?? []
  Array.from(buttons)
    .find((button) => button.offsetParent !== null)
    ?.focus()
}

const SCREENS = [
  { name: 'home', nodes: homeScreen().children ?? [], x: 700, y: 110 },
  { name: 'detail', nodes: detailScreen().children ?? [], x: 972, y: 166 },
  { name: 'bag', nodes: fullBag().children ?? [], x: 1244, y: 110 }
]
const chosen = computed(() => BALLS.find(({ name }) => name === choosing.value))
</script>

<template>
  <div ref="field" class="field" :style="colours">
    <StageTitle class="heading" :text="messages.colour.title" :size="118" :width="640" :lines="2" />
    <p class="lede">{{ messages.colour.lede }}</p>
    <div
      v-for="screen in SCREENS"
      :key="screen.name"
      class="screen"
      :data-screen="screen.name"
      data-role="paper"
      aria-hidden="true"
      :style="{ '--x': `${screen.x}px`, '--y': `${screen.y}px` }"
    >
      <SceneView :nodes="screen.nodes" />
    </div>
    <svg class="trail" aria-hidden="true">
      <path :d="trail" :stroke="trailColor" />
    </svg>
    <button
      v-for="ball in BALLS"
      :key="ball.name"
      type="button"
      class="ball"
      :data-ball="ball.name"
      aria-haspopup="true"
      :aria-expanded="choosing === ball.name"
      :style="{
        left: `${ball.x}px`,
        top: `${ball.y}px`,
        width: `${ball.size}px`,
        height: `${ball.size}px`,
        fontSize: `${Math.max(16, ball.size / 7.6)}px`,
        background: SWATCHES[ball.name],
        color: label(ball.name)
      }"
      @pointerdown="grab($event, ball.name)"
      @click="choose(ball.name)"
    >
      {{ messages.colour.names[ball.name] }}
    </button>
    <div class="row">
      <button
        v-for="name in SMALL"
        :key="name"
        type="button"
        class="swatch"
        :data-ball="name"
        :aria-label="messages.colour.names[name]"
        aria-haspopup="true"
        :aria-expanded="choosing === name"
        :style="{ background: SWATCHES[name] }"
        @pointerdown="grab($event, name)"
        @click="choose(name)"
      />
    </div>
    <div
      v-if="choosing"
      ref="list"
      class="where"
      role="group"
      data-own-keys
      :aria-label="fill(messages.colour.where, { colour: messages.colour.names[choosing] })"
      :style="chosen && onCanvas ? { left: `${chosen.x}px`, top: `${chosen.y - 74}px` } : undefined"
      @keydown.esc.stop="close"
      @pointerdown.stop
    >
      <button v-for="role in ROLES" :key="role" type="button" @click="put(role)">
        <i :style="{ background: palette[role] }" />{{ messages.colour.roles[role] }}
      </button>
    </div>
    <p
      v-if="refusal"
      class="refusal"
      aria-hidden="true"
      :style="{ left: `${refusal.x}px`, top: `${refusal.y}px` }"
    >
      {{ refusal.text }}
    </p>
    <p class="site-hidden" aria-live="polite">{{ news }}</p>
  </div>
</template>

<style scoped>
.field {
  position: relative;
  display: flex;
  flex: 1;
  flex-direction: column;
}

.tour .field {
  position: absolute;
  inset: 0;
  display: block;
}

.tour .heading {
  top: 130px;
  left: 76px;
}

.lede {
  margin: 14px 0 0;
  color: #c9d6c9;
  font-size: 17px;
  font-weight: 500;
  line-height: 1.45;
}

.tour .lede {
  position: absolute;
  top: 378px;
  left: 82px;
  margin: 0;
  width: 480px;
  font-size: 21px;
}

.screen {
  position: relative;
  flex: none;
  align-self: center;
  margin-top: 28px;
  border-radius: 30px;
  width: 250px;
  height: 520px;
  overflow: hidden;
  background: var(--demo-paper);
  color: #22201c;
}

.screen:not([data-screen='home']) {
  display: none;
}

.tour .screen {
  position: absolute;
  top: var(--y);
  left: var(--x);
  display: block;
  margin: 0;
  box-shadow: 0 14px 40px rgb(20 21 18 / 0.2);
}

.screen,
.screen :deep([data-role]),
.screen :deep(.demo-text) {
  transition:
    background 0.45s var(--pd-glide),
    color 0.45s;
}

.trail {
  position: absolute;
  inset: 0;
  z-index: 2;
  overflow: visible;
  width: 100%;
  height: 100%;
  pointer-events: none;
}

.trail path {
  fill: none;
  stroke-dasharray: 2 14;
  stroke-linecap: round;
  stroke-width: 5;
}

.ball {
  display: none;
}

.tour .ball {
  position: absolute;
  z-index: 3;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: 50%;
  padding: 0;
  font-family: var(--pd-body);
  font-weight: 700;
  cursor: grab;
  touch-action: none;
  user-select: none;
}

.ball:hover {
  box-shadow: 0 0 0 4px rgb(255 255 255 / 0.5);
}

[data-flying] {
  z-index: 6 !important;
  box-shadow: 0 0 0 4px #fff !important;
  cursor: grabbing;
}

.row {
  position: relative;
  z-index: 2;
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-top: -64px;
  border-radius: 37px;
  padding: 0 14px;
  height: 74px;
  background: #141512;
}

.tour .row {
  display: none;
}

.swatch {
  position: relative;
  border: 0;
  border-radius: 50%;
  width: 48px;
  height: 48px;
  cursor: grab;
  touch-action: none;
}

.swatch[aria-expanded='true'] {
  box-shadow: 0 0 0 3px #fff;
}

.where {
  flex-wrap: wrap;
  position: absolute;
  right: 0;
  bottom: 86px;
  left: 0;
  z-index: 7;
  display: flex;
  justify-content: space-between;
  gap: 4px;
  border-radius: 29px;
  padding: 6px;
  background: #fff;
  box-shadow: 0 10px 30px rgb(20 21 18 / 0.3);
}

.tour .where {
  right: auto;
  bottom: auto;
  justify-content: start;
}

.where button {
  display: flex;
  align-items: center;
  gap: 9px;
  border: 0;
  border-radius: 23px;
  flex: 1;
  padding: 0 12px 0 10px;
  height: 46px;
  background: #f2f1ec;
  color: #141512;
  font: 600 14px var(--pd-body);
  white-space: nowrap;
  cursor: pointer;
}

.where i {
  border-radius: 50%;
  box-shadow: 0 0 0 1px rgb(20 21 18 / 0.2);
  width: 20px;
  height: 20px;
}

.refusal {
  position: absolute;
  z-index: 7;
  margin: 0;
  border-radius: 6px 20px 20px;
  padding: 12px 18px;
  width: max-content;
  max-width: 270px;
  background: #fff;
  box-shadow: 0 10px 30px rgb(20 21 18 / 0.3);
  color: #141512;
  font: 600 14px/1.35 var(--pd-body);
  transform: translate(-50%, -120%);
  animation: refusal 0.35s var(--pd-pop);
}

@keyframes refusal {
  from {
    opacity: 0;
    scale: 0.8;
  }
}
</style>
