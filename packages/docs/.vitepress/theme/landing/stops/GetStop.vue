<script setup lang="ts">
import { useData, withBase } from 'vitepress'
import { computed, onMounted, shallowRef } from 'vue'
import IconDownload from '~icons/lucide/download'
import IconSend from '~icons/lucide/send'

import type { Vector } from '@pairdraw/scene-graph/primitives'

import { LINKS } from '../content/links'
import { useLandingMessages, useLocalePath } from '../content/messages'
import { useVisitorSystem } from '../download/visitor'
import { resting, spring, type Spring } from '../motion/spring'
import { followPointer } from '../motion/useDrag'
import { useFrames } from '../motion/useFrames'
import { useTour } from '../tour/useTour'
import StageTitle from '../ui/StageTitle.vue'
import { useCopy } from '../ui/useCopy'

/** The last stop: the logo, which bends, and the way to the app. */
const messages = useLandingMessages()
const localePath = useLocalePath()
const { onCanvas, scale, still } = useTour()
const { site, localeIndex } = useData()
const system = useVisitorSystem()
const needs = computed(() => messages.value.get.needs[system.value?.platform ?? 'any'])

/** The square, the anchor's circle, and the handle; small screens have a smaller logo. */
const WIDE = { foot: { x: 705.5, y: 660 }, anchor: { x: 1168, y: 238 }, width: 77, rise: 236 }
const SMALL = { foot: { x: 59, y: 262 }, anchor: { x: 281, y: 61 }, width: 37, rise: 110 }
const REST = { x: 1366, y: 470 }
const geometry = computed(() => (onCanvas.value ? WIDE : SMALL))

/** How far the visitor has pulled the handle, or on a small screen the circle itself. */
const pull = shallowRef<{ x: Spring; y: Spring }>({
  x: { value: 0, velocity: 0 },
  y: { value: 0, velocity: 0 }
})
let goal = { x: 0, y: 0 }
const FORCE = { stiffness: 190, damping: 9 }
const { start } = useFrames((seconds) => {
  const x = spring(pull.value.x, goal.x, seconds, FORCE)
  const y = spring(pull.value.y, goal.y, seconds, FORCE)
  pull.value = { x, y }
  return !(resting(x, goal.x) && resting(y, goal.y))
})

const circle = computed(() => {
  const { anchor } = geometry.value
  if (onCanvas.value) return anchor
  return { x: anchor.x + pull.value.x.value, y: anchor.y + pull.value.y.value }
})
const curve = computed(() => {
  const { foot, rise } = geometry.value
  const to = circle.value
  const bend = { x: pull.value.x.value, y: pull.value.y.value }
  // On the canvas the curve is the logo's quarter circle, then runs straight into the anchor.
  const end = onCanvas.value ? to.x - 71 : to.x
  const reach = (to.x - foot.x) * 0.45
  // The handle pulls the curve's other handle through the anchor, as a pen tool does.
  const second = onCanvas.value
    ? { x: to.x - 287 - bend.x * 0.9, y: to.y - bend.y * 0.9 }
    : { x: to.x - reach, y: to.y }
  return `M${foot.x} ${foot.y}V${foot.y - 20}C${foot.x + bend.x * 0.2} ${foot.y - rise} ${second.x} ${second.y} ${end} ${to.y}L${to.x} ${to.y}`
})
const handle = computed(() => ({
  x: REST.x + pull.value.x.value,
  y: REST.y + pull.value.y.value
}))

const LIMIT = 420
const limit = (value: number): number => Math.min(Math.max(value, -LIMIT), LIMIT)

function bend(to: Vector): void {
  goal = { x: limit(to.x), y: limit(to.y) }
  if (still.value) {
    pull.value = { x: { value: goal.x, velocity: 0 }, y: { value: goal.y, velocity: 0 } }
  } else start()
}

let dragged = false
function grab(event: PointerEvent): void {
  const from = { x: event.clientX, y: event.clientY }
  const base = { ...goal }
  dragged = false
  followPointer(event, {
    move(at) {
      dragged = true
      bend({
        x: base.x + (at.x - from.x) / scale.value,
        y: base.y + (at.y - from.y) / scale.value
      })
    },
    release() {
      // On the canvas the logo stays bent; the small one springs back to its place.
      if (!onCanvas.value) bend({ x: 0, y: 0 })
    }
  })
}

const KEYS: Readonly<Record<string, readonly [number, number]>> = {
  ArrowLeft: [-40, 0],
  ArrowRight: [40, 0],
  ArrowUp: [0, -40],
  ArrowDown: [0, 40]
}
function keys(event: KeyboardEvent): void {
  const by = KEYS[event.key]
  if (event.key === 'Home') bend({ x: 0, y: 0 })
  else if (by) bend({ x: goal.x + by[0], y: goal.y + by[1] })
  else return
  event.preventDefault()
}

const { copied, copy } = useCopy()
/** The small screen's first use of the share sheet; a browser without one copies the link. */
async function send(): Promise<void> {
  const url = new URL(localePath(LINKS.downloadPage), window.location.origin).href
  if ('share' in navigator) {
    try {
      await navigator.share({ title: 'Pairdraw', url })
      return
    } catch (error) {
      if (error instanceof DOMException && error.name === 'AbortError') return
    }
  }
  await copy(url)
}

const languages = computed(() =>
  Object.entries(site.value.locales).map(([key, { label }]) => ({
    key,
    label,
    href: withBase(key === 'root' ? '/' : `/${key}/`)
  }))
)
function speak(event: Event): void {
  if (event.target instanceof HTMLSelectElement) window.location.assign(event.target.value)
}
onMounted(() => bend({ x: 0, y: 0 }))
</script>

<template>
  <StageTitle class="heading" :text="messages.get.title" :size="118" :width="680" :lines="2" />
  <p class="needs">
    {{ needs }} <span class="bend">{{ messages.get.bend }}</span>
  </p>
  <div class="logo">
    <svg class="curve" aria-hidden="true">
      <path class="stem" :d="curve" :stroke-width="geometry.width" />
      <template v-if="onCanvas">
        <line
          :x1="circle.x"
          :y1="circle.y"
          :x2="handle.x"
          :y2="handle.y"
          stroke="#141512"
          stroke-width="3"
        />
      </template>
    </svg>
    <span class="foot" aria-hidden="true" />
    <a
      class="get"
      :href="localePath(LINKS.downloadPage)"
      draggable="false"
      :style="{ transform: `translate(${circle.x}px, ${circle.y}px)` }"
      @pointerdown="!onCanvas && grab($event)"
      @click="dragged && !onCanvas && $event.preventDefault()"
    >
      <IconDownload />{{ messages.get.action }}
    </a>
    <button
      v-if="onCanvas"
      type="button"
      class="handle"
      role="slider"
      :aria-label="messages.get.handle"
      :aria-valuemin="-LIMIT"
      :aria-valuemax="LIMIT"
      :aria-valuenow="Math.round(pull.x.value)"
      :aria-valuetext="`${Math.round(pull.x.value)}, ${Math.round(pull.y.value)}`"
      :style="{ transform: `translate(${handle.x}px, ${handle.y}px)` }"
      @pointerdown="grab"
      @keydown="keys"
    />
  </div>
  <button type="button" class="send" @click="send">
    <IconSend />{{ copied ? messages.get.sent : messages.get.send }}
  </button>
  <footer class="footer" :aria-label="messages.footer.label">
    <label>
      <span class="site-hidden">{{ messages.footer.language }}</span>
      <select @change="speak">
        <option
          v-for="language in languages"
          :key="language.key"
          :value="language.href"
          :selected="language.key === localeIndex"
        >
          {{ language.label }}
        </option>
      </select>
    </label>
    <a :href="withBase(LINKS.privacy)">{{ messages.footer.privacy }}</a>
    <a :href="LINKS.changelog">{{ messages.footer.changelog }}</a>
    <a :href="LINKS.mitLicense">{{ messages.footer.licence }}</a>
  </footer>
</template>

<style scoped>
.tour .heading {
  top: 130px;
  left: 76px;
}

.needs {
  margin: 14px 0 0;
  font-size: 17px;
  font-weight: 500;
  line-height: 1.45;
}

.bend {
  display: none;
}

.tour .needs {
  position: absolute;
  top: 600px;
  left: 82px;
  margin: 0;
  width: 420px;
  font-size: 21px;
}

.tour .bend {
  display: inline;
}

.logo {
  position: relative;
  flex: none;
  align-self: center;
  margin: auto 0 28px;
  width: 350px;
  height: 372px;
}

.tour .logo {
  position: absolute;
  align-self: stretch;
  inset: 0;
  margin: 0;
  width: auto;
  height: auto;
  pointer-events: none;
}

.logo > * {
  pointer-events: auto;
}

.curve {
  position: absolute;
  inset: 0;
  overflow: visible;
  width: 100%;
  height: 100%;
  pointer-events: none;
}

.stem {
  fill: none;
  stroke: #141512;
}

.foot {
  position: absolute;
  top: 252px;
  left: 4px;
  box-sizing: border-box;
  border: 37px solid #141512;
  width: 110px;
  height: 110px;
  pointer-events: none;
}

.tour .foot {
  top: 640px;
  left: 590px;
  border-width: 77px;
  width: 230px;
  height: 230px;
}

.get {
  position: absolute;
  top: -61px;
  left: -61px;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  border-radius: 50%;
  width: 122px;
  height: 122px;
  background: #f2f1ec;
  color: #141512;
  font: 700 17px/1.1 var(--pd-head);
  letter-spacing: -0.02em;
  touch-action: none;
}

.tour .get {
  top: -128px;
  left: -128px;
  gap: 12px;
  width: 256px;
  height: 256px;
  font-size: 34px;
  cursor: pointer;
}

.tour .get:hover {
  background: #fff;
}

.get svg {
  flex: none;
  width: 18px;
  height: 18px;
}

.tour .get svg {
  width: 30px;
  height: 30px;
}

.handle {
  position: absolute;
  top: -22px;
  left: -22px;
  border: 0;
  width: 44px;
  height: 44px;
  background: none;
  cursor: grab;
  touch-action: none;
}

.handle::before {
  position: absolute;
  inset: 11px;
  box-sizing: border-box;
  border: 5px solid #141512;
  border-radius: 3px;
  background: #fff;
  content: '';
  transition: scale 0.2s var(--pd-pop);
}

.handle:hover::before {
  scale: 1.25;
}

.send {
  display: flex;
  align-items: center;
  gap: 12px;
  border: 0;
  border-radius: 30px;
  padding: 0 26px;
  height: 60px;
  background: #141512;
  color: #f2f1ec;
  font: 600 17px var(--pd-body);
  cursor: pointer;
}

.send svg {
  width: 20px;
  height: 20px;
}

.tour .send {
  display: none;
}

.footer {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 4px 18px;
  margin-top: 16px;
  font-size: 14px;
  font-weight: 600;
}

.tour .footer {
  position: absolute;
  right: 32px;
  bottom: 96px;
  margin: 0;
  font-size: max(14px, calc(12px / var(--s)));
}

.footer a {
  padding: 10px 0;
}

.footer a:hover {
  text-decoration: underline;
  text-underline-offset: 3px;
}

select {
  border-radius: 18px;
  padding: 0 14px;
  height: 36px;
  background: rgb(20 21 18 / 0.1);
  color: inherit;
  font: inherit;
  cursor: pointer;
}
</style>
