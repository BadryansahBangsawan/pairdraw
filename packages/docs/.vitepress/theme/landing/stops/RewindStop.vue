<script setup lang="ts">
import { computed, shallowRef, useTemplateRef } from 'vue'

import AgentLogo from '../agents/AgentLogo.vue'
import { useLandingMessages } from '../content/messages'
import { fill } from '../content/messages/fill'
import { BRAND, paletteStyle } from '../demo/palette'
import { SceneView } from '../demo/SceneView'
import { BAG_PARTS, bagScreen } from '../demo/shop'
import { resting, spring } from '../motion/spring'
import { followPointer } from '../motion/useDrag'
import { useFrames } from '../motion/useFrames'
import { useTour } from '../tour/useTour'
import StageTitle from '../ui/StageTitle.vue'
import { LAST_STEP, momentAt, TIME_PATH, timePoint } from './time-curve'

/** The second stop: pulling the knob takes the agent's four steps back and forth. */
const messages = useLandingMessages()
const { scale, still, agent } = useTour()
const root = useTemplateRef<HTMLElement>('time')

/** The moment shown, from 0 to 3; between two whole numbers a step is half made. */
const moment = shallowRef(2)
let speed = 0
let target = 2
const { start, stop } = useFrames((seconds) => {
  const next = spring({ value: moment.value, velocity: speed }, target, seconds)
  speed = next.velocity
  const settled = resting(next, target, 0.002)
  moment.value = settled ? target : next.value
  return !settled
})

const step = computed(() => Math.min(Math.max(Math.round(moment.value), 0), LAST_STEP))
const name = computed(() => messages.value.rewind.steps[step.value])
const label = computed(() =>
  fill(messages.value.rewind.at, {
    step: String(step.value + 1),
    total: String(LAST_STEP + 1),
    name: name.value
  })
)
const count = computed(() =>
  fill(messages.value.rewind.count, { step: String(step.value + 1), total: String(LAST_STEP + 1) })
)
const knob = computed(() => timePoint(moment.value))

function goTo(next: number): void {
  target = Math.min(Math.max(next, 0), LAST_STEP)
  if (still.value) moment.value = target
  else start()
}

function drag(event: PointerEvent): void {
  stop()
  const left = root.value?.getBoundingClientRect().left ?? 0
  const grip = event.clientX - (left + knob.value.x * scale.value)
  let last = event.timeStamp
  followPointer(event, {
    move(at) {
      const next = momentAt((at.x - grip - left) / scale.value)
      speed = (next - moment.value) / Math.max((at.at - last) / 1000, 0.004)
      last = at.at
      moment.value = next
    },
    release() {
      goTo(Math.round(moment.value + speed * 0.08))
    }
  })
}

const KEYS: Readonly<Record<string, number>> = {
  ArrowRight: 1,
  ArrowUp: 1,
  ArrowLeft: -1,
  ArrowDown: -1
}

function keys(event: KeyboardEvent): void {
  const by = KEYS[event.key]
  if (by) goTo(target + by)
  else if (event.key === 'Home') goTo(0)
  else if (event.key === 'End') goTo(LAST_STEP)
  else return
  event.preventDefault()
}

const PLACES = [
  [236, 302],
  [512, 286],
  [788, 296],
  [1064, 268]
] as const
const bag = bagScreen().children ?? []

const near = (phone: number): number => Math.min(Math.max(moment.value - phone + 1, 0), 1)
const phones = computed(() =>
  PLACES.map(([x, y], phone) => ({
    x,
    y,
    opacity: 0.45 + 0.55 * near(phone),
    lift: Math.max(0, 1 - Math.abs(moment.value - phone)) * -10,
    // What a step adds hops into place as the knob passes it.
    hop: Math.sin(Math.PI * near(phone)) * -16
  }))
)
/** The one phone on small screens shows the moment itself. */
const only = computed(() =>
  BAG_PARTS.map((part) => ({
    ...part,
    made: Math.min(Math.max(moment.value - part.step + 1, 0), 1)
  }))
)
</script>

<template>
  <div ref="time" class="time" :style="paletteStyle(BRAND)">
    <StageTitle class="heading" :text="messages.rewind.title" :size="92" :width="1000" :lines="1" />
    <svg class="line" viewBox="0 0 1440 900" aria-hidden="true">
      <path :d="TIME_PATH" fill="none" stroke="#141512" stroke-width="5" stroke-linecap="round" />
      <rect
        v-for="index in LAST_STEP + 1"
        :key="index"
        :x="timePoint(index - 1).x - 8"
        :y="timePoint(index - 1).y - 8"
        width="16"
        height="16"
        rx="3"
        :fill="index - 1 < step ? '#141512' : '#fff'"
        stroke="#141512"
        stroke-width="4"
      />
    </svg>
    <div
      v-for="(phone, index) in phones"
      :key="index"
      class="phone many"
      role="img"
      :aria-label="messages.rewind.steps[index]"
      :style="{
        left: `${phone.x}px`,
        top: `${phone.y}px`,
        opacity: phone.opacity,
        transform: `translateY(${phone.lift}px)`
      }"
      @click="goTo(index)"
    >
      <SceneView :nodes="bag" />
      <template v-for="part in BAG_PARTS" :key="part.node.name">
        <span
          v-if="part.step > index"
          class="ghost"
          :style="{ top: `${part.node.y}px`, height: `${part.node.height}px` }"
        />
        <span
          v-else
          class="part"
          :style="{ transform: part.step === index ? `translateY(${phone.hop}px)` : undefined }"
        >
          <SceneView :nodes="[part.node]" />
        </span>
      </template>
    </div>
    <div class="phone one" role="img" :aria-label="label">
      <SceneView :nodes="bag" />
      <template v-for="part in only" :key="part.node.name">
        <span
          v-if="part.made < 1"
          class="ghost"
          :style="{ top: `${part.node.y}px`, height: `${part.node.height}px` }"
        />
        <span
          v-if="part.made > 0"
          class="part"
          :style="{ opacity: part.made, transform: `translateY(${(1 - part.made) * 26}px)` }"
        >
          <SceneView :nodes="[part.node]" />
        </span>
      </template>
    </div>
    <span
      class="label"
      aria-hidden="true"
      :style="{ transform: `translate(${knob.x + 38}px, ${knob.y - 68}px)` }"
    >
      <AgentLogo :agent />{{ label }}
    </span>
    <button
      type="button"
      class="knob"
      role="slider"
      :aria-label="messages.rewind.knob"
      aria-valuemin="1"
      :aria-valuemax="LAST_STEP + 1"
      :aria-valuenow="step + 1"
      :aria-valuetext="label"
      :style="{ transform: `translate(${knob.x}px, ${knob.y}px)` }"
      @pointerdown="drag"
      @keydown="keys"
    />
    <div class="card">
      <AgentLogo :agent />
      <b>{{ name }}</b>
      <span>{{ count }}</span>
      <input
        type="range"
        min="1"
        :max="LAST_STEP + 1"
        step="1"
        :value="step + 1"
        :aria-label="messages.rewind.knob"
        :aria-valuetext="label"
        :style="{ '--done': step / LAST_STEP }"
        @input="goTo(Number(($event.target as HTMLInputElement).value) - 1)"
      />
    </div>
  </div>
</template>

<style scoped>
.time {
  position: relative;
  display: flex;
  flex: 1;
  flex-direction: column;
}

.tour .time {
  position: absolute;
  inset: 0;
  display: block;
}

.tour .heading {
  top: 90px;
  left: 232px;
}

.line,
.many,
.knob,
.label {
  display: none;
}

.tour .line {
  position: absolute;
  inset: 0;
  display: block;
  pointer-events: none;
}

.phone {
  position: absolute;
  width: 250px;
  height: 520px;
  overflow: hidden;
  border-radius: 30px;
  background: var(--demo-paper);
  color: #22201c;
}

.one {
  position: relative;
  align-self: center;
  margin-top: 36px;
}

.tour .many {
  display: block;
  cursor: pointer;
}

.tour .one,
.tour .card {
  display: none;
}

.ghost {
  position: absolute;
  inset-inline: 18px;
  box-sizing: border-box;
  border: 1.5px dashed #d97757;
  border-radius: 18px;
  background: rgb(217 119 87 / 0.08);
}

.part {
  position: absolute;
  inset: 0;
}

.tour .knob {
  position: absolute;
  top: -25px;
  left: -25px;
  z-index: 2;
  display: block;
  box-sizing: border-box;
  border: 5px solid #fff;
  border-radius: 50%;
  width: 50px;
  height: 50px;
  background: var(--pd-accent);
  box-shadow: 0 4px 14px rgb(20 21 18 / 0.25);
  cursor: grab;
  touch-action: none;
}

.knob:active {
  cursor: grabbing;
}

.tour .label {
  position: absolute;
  top: 0;
  left: 0;
  z-index: 2;
  display: flex;
  align-items: center;
  gap: 9px;
  border-radius: 21px;
  padding: 0 18px 0 12px;
  height: 42px;
  background: #fff;
  color: #141512;
  font: 600 max(14px, calc(12px / var(--s))) var(--pd-body);
  white-space: nowrap;
  pointer-events: none;
}

.label .agent-logo {
  width: 22px;
  height: 22px;
}

.card {
  position: relative;
  z-index: 2;
  display: grid;
  grid-template-columns: 24px 1fr auto;
  align-items: center;
  gap: 10px;
  margin: -30px -4px 0;
  border-radius: 28px;
  padding: 16px;
  background: #fff;
}

.card .agent-logo {
  width: 23px;
}

.card b {
  font-size: 15px;
  font-weight: 700;
}

.card b::first-letter {
  text-transform: uppercase;
}

.card span {
  color: #5e6058;
  font-size: 14px;
}

.card input {
  grid-column: 1 / -1;
  margin: 0;
  width: 100%;
  height: 44px;
  background: none;
  appearance: none;
}

.card input::-webkit-slider-runnable-track {
  border-radius: 3px;
  height: 6px;
  background: linear-gradient(
    to right,
    #141512 calc(var(--done) * 100%),
    #f2f1ec calc(var(--done) * 100%)
  );
}

.card input::-moz-range-track {
  border-radius: 3px;
  height: 6px;
  background: #e7e6df;
}

.card input::-moz-range-progress {
  height: 6px;
  background: #141512;
}

.card input::-webkit-slider-thumb {
  margin-top: -13px;
  border: 0;
  border-radius: 50%;
  width: 32px;
  height: 32px;
  background: var(--pd-accent);
  appearance: none;
}

.card input::-moz-range-thumb {
  border: 0;
  border-radius: 50%;
  width: 32px;
  height: 32px;
  background: var(--pd-accent);
}
</style>
