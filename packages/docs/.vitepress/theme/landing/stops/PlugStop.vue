<script setup lang="ts">
import { computed, onMounted, shallowRef, useTemplateRef, watch } from 'vue'
import IconCheck from '~icons/lucide/check'
import IconCopy from '~icons/lucide/copy'

import type { Vector } from '@pairdraw/scene-graph/primitives'

import AgentLogo from '../agents/AgentLogo.vue'
import AgentPointer from '../agents/AgentPointer.vue'
import { AGENTS, setupFor, type AgentId } from '../agents/agents'
import { useLandingMessages } from '../content/messages'
import { fill } from '../content/messages/fill'
import { resting, spring, type Spring } from '../motion/spring'
import { followPointer } from '../motion/useDrag'
import { useFrames } from '../motion/useFrames'
import { useTour } from '../tour/useTour'
import StageTitle from '../ui/StageTitle.vue'
import { useCopy } from '../ui/useCopy'

/** The fourth stop: a cable that goes to the agent a visitor has, with the setup it takes. */
const messages = useLandingMessages()
const { onCanvas, scale, still, agent } = useTour()
const board = useTemplateRef<HTMLElement>('board')

const TILES: Readonly<Record<AgentId, { x: number; y: number; size: number }>> = {
  claude: { x: 1036, y: 156, size: 188 },
  codex: { x: 1270, y: 330, size: 120 },
  gemini: { x: 1080, y: 420, size: 138 },
  cursor: { x: 1262, y: 520, size: 116 },
  omp: { x: 1098, y: 620, size: 112 }
}
/** Where the cable leaves the square, and the plug's end, on the canvas and on small screens. */
const WIDE = { from: { x: 142, y: 524 }, width: 26 }
const SMALL = { from: { x: 50, y: 270 }, end: { x: 196, y: 98 }, width: 18 }

const layout = computed(() => (onCanvas.value ? WIDE : SMALL))
function socket(id: AgentId): Vector {
  if (!onCanvas.value) return SMALL.end
  const { x, y, size } = TILES[id]
  return { x: x - 38, y: y + size / 2 }
}
/** The cable hangs in an S: its middle lies most of the way along, a little below the line. */
function hang(end: Vector): Vector {
  const { from } = layout.value
  const drop = onCanvas.value ? 146 : 10
  return { x: from.x + (end.x - from.x) * 0.73, y: from.y + (end.y - from.y) * 0.73 + drop }
}

type Point = { x: Spring; y: Spring }
const still0 = (at: Vector): Point => ({
  x: { value: at.x, velocity: 0 },
  y: { value: at.y, velocity: 0 }
})
const end = shallowRef(still0(socket('claude')))
const middle = shallowRef(still0(hang(socket('claude'))))
let held: Vector | null = null
const holding = shallowRef(false)
const connected = computed(() => !holding.value)

const PLUG = { stiffness: 210, damping: 19 }
const CABLE = { stiffness: 120, damping: 9 }
const move = (point: Point, to: Vector, seconds: number, force: typeof PLUG) => ({
  x: spring(point.x, to.x, seconds, force),
  y: spring(point.y, to.y, seconds, force)
})

const { start } = useFrames((seconds) => {
  const goal = held ?? socket(agent.value)
  end.value = held ? still0(held) : move(end.value, goal, seconds, PLUG)
  const low = hang({ x: end.value.x.value, y: end.value.y.value })
  middle.value = move(middle.value, low, seconds, CABLE)
  return !(
    !held &&
    resting(end.value.x, goal.x) &&
    resting(end.value.y, goal.y) &&
    resting(middle.value.x, low.x) &&
    resting(middle.value.y, low.y)
  )
})

function settle(): void {
  if (still.value) {
    end.value = still0(socket(agent.value))
    middle.value = still0(hang(socket(agent.value)))
  } else start()
}
watch(agent, settle)
watch(onCanvas, () => {
  end.value = still0(socket(agent.value))
  middle.value = still0(hang(socket(agent.value)))
})
onMounted(() => {
  end.value = still0(socket(agent.value))
  middle.value = still0(hang(socket(agent.value)))
})

const cable = computed(() => {
  const { from } = layout.value
  const to = { x: end.value.x.value, y: end.value.y.value }
  const low = { x: middle.value.x.value, y: middle.value.y.value }
  const bend = { x: (to.x - from.x) * 0.236, y: (to.y - from.y) * -0.547 }
  if (!onCanvas.value) bend.y *= 0.55
  const up = from.y - Math.abs(from.y - to.y) * 0.82
  return (
    `M${from.x} ${from.y}C${from.x + 8} ${up} ${low.x - bend.x} ${low.y + bend.y} ${low.x} ${low.y}` +
    `S${to.x - (to.x - from.x) * 0.1} ${to.y + 12} ${to.x} ${to.y}`
  )
})

function nearest(at: Vector): AgentId {
  let best: AgentId = agent.value
  let least = Infinity
  for (const { id } of AGENTS) {
    const element = board.value?.querySelector<HTMLElement>(`[data-agent="${id}"]`)
    if (!element) continue
    const box = element.getBoundingClientRect()
    const distance = Math.hypot(
      at.x - (box.left + box.width / 2),
      at.y - (box.top + box.height / 2)
    )
    if (distance < least) {
      least = distance
      best = id
    }
  }
  return best
}

function pull(event: PointerEvent): void {
  const box = board.value?.getBoundingClientRect()
  if (!box) return
  const at = (pointer: Vector) => ({
    x: (pointer.x - box.left) / scale.value,
    y: (pointer.y - box.top) / scale.value
  })
  followPointer(event, {
    move(pointer) {
      held = at(pointer)
      holding.value = true
      start()
    },
    release(pointer, moved) {
      held = null
      holding.value = false
      if (moved) agent.value = nearest(pointer)
      settle()
    }
  })
}

const KEYS: Readonly<Record<string, number>> = {
  ArrowRight: 1,
  ArrowDown: 1,
  ArrowLeft: -1,
  ArrowUp: -1
}
const chosen = computed(() => AGENTS.findIndex(({ id }) => id === agent.value))

function keys(event: KeyboardEvent): void {
  const by = KEYS[event.key]
  if (!by) return
  event.preventDefault()
  agent.value = AGENTS[(chosen.value + by + AGENTS.length) % AGENTS.length].id
}

const setup = computed(() => setupFor(agent.value))
const { copied, copy } = useCopy()
const place = (id: AgentId) => {
  const { x, y, size } = TILES[id]
  return { '--x': `${x}px`, '--y': `${y}px`, '--size': `${size}px` }
}
</script>

<template>
  <div ref="board" class="board">
    <StageTitle class="heading" :text="messages.plug.title" :size="118" :width="860" :lines="2" />
    <div class="wires">
      <svg class="cable" aria-hidden="true">
        <path :d="cable" :stroke-width="layout.width" />
      </svg>
      <span class="square" aria-hidden="true" />
      <button
        type="button"
        role="slider"
        class="plug"
        :aria-label="messages.plug.cable"
        aria-valuemin="1"
        :aria-valuemax="AGENTS.length"
        :aria-valuenow="chosen + 1"
        :aria-valuetext="AGENTS[chosen].name"
        :style="{ transform: `translate(${end.x.value}px, ${end.y.value}px)` }"
        @pointerdown="pull"
        @keydown="keys"
      />
      <fieldset class="tiles">
        <legend class="site-hidden">{{ messages.agents }}</legend>
        <label
          v-for="{ id, name } in AGENTS"
          :key="id"
          :data-agent="id"
          :title="name"
          :style="place(id)"
        >
          <input v-model="agent" type="radio" name="plugged" :value="id" :aria-label="name" />
          <AgentLogo :agent="id" />
        </label>
      </fieldset>
      <span
        v-if="onCanvas"
        class="says"
        aria-hidden="true"
        :style="{
          transform: `translate(${TILES[agent].x + 20}px, ${TILES[agent].y + TILES[agent].size - 14}px)`
        }"
      >
        <AgentPointer :agent />
      </span>
    </div>
    <div class="terminal">
      <div class="lines">
        <code>{{ setup.install }}</code>
        <code>
          <template v-for="(word, index) in setup.command.split(' ')" :key="index">
            <span :class="{ word: setup.kind === 'command' }">{{ word }}</span
            >{{ ' ' }}
          </template>
        </code>
      </div>
      <button type="button" class="on-accent" @click="copy(setup.command)">
        <IconCheck v-if="copied" /><IconCopy v-else />
        {{ copied ? messages.plug.copied : messages.plug.copy }}
      </button>
      <p aria-live="polite">
        <AgentLogo v-if="agent !== 'cursor' && agent !== 'omp'" :agent />
        <span v-if="setup.kind === 'file'">{{
          fill(messages.plug.file, { file: setup.file })
        }}</span>
        <span v-else>{{ connected ? messages.plug.connected : '' }}</span>
      </p>
    </div>
  </div>
</template>

<style scoped>
.board {
  position: relative;
  display: flex;
  flex: 1;
  flex-direction: column;
}

.tour .board {
  position: absolute;
  inset: 0;
  display: block;
}

.tour .heading {
  top: 130px;
  left: 76px;
}

.wires {
  position: relative;
  flex: none;
  align-self: center;
  margin: 10px 0;
  width: 350px;
  height: 350px;
}

.tour .wires {
  position: absolute;
  align-self: stretch;
  inset: 0;
  margin: 0;
  width: auto;
  height: auto;
}

.cable {
  position: absolute;
  inset: 0;
  overflow: visible;
  width: 100%;
  height: 100%;
  pointer-events: none;
}

.cable path {
  fill: none;
  stroke: #141512;
  stroke-linecap: round;
}

.square {
  position: absolute;
  top: 270px;
  left: 14px;
  box-sizing: border-box;
  border: 22px solid #141512;
  border-radius: 6px;
  width: 72px;
  height: 72px;
  background: #fff;
}

.tour .square {
  top: 524px;
  left: 96px;
  border-width: 30px;
  width: 92px;
  height: 92px;
}

.plug {
  position: absolute;
  top: -30px;
  left: -30px;
  z-index: 2;
  border: 0;
  border-radius: 50%;
  width: 60px;
  height: 60px;
  background: var(--pd-accent);
  cursor: grab;
  touch-action: none;
}

.plug:focus-visible {
  outline-color: #141512;
}

.tour .plug {
  top: -46px;
  left: -46px;
  width: 92px;
  height: 92px;
}

.plug:active {
  cursor: grabbing;
}

.tiles {
  position: absolute;
  top: 270px;
  right: 0;
  display: flex;
  gap: 10px;
  margin: 0;
  border: 0;
  padding: 0;
  min-width: 0;
}

.tour .tiles {
  inset: 0;
  display: block;
}

.tiles label {
  position: relative;
  display: grid;
  place-items: center;
  border-radius: 16px;
  width: 52px;
  height: 52px;
  background: #fff;
  box-shadow: 0 6px 20px rgb(20 21 18 / 0.12);
  cursor: pointer;
  transition: transform 0.3s var(--pd-pop);
}

.tiles label:has(:checked) {
  position: absolute;
  top: -266px;
  right: 10px;
  z-index: 1;
  border-radius: 36px;
  width: 128px;
  height: 128px;
}

.tour .tiles label {
  position: absolute;
  top: var(--y);
  right: auto;
  left: var(--x);
  z-index: 1;
  border-radius: calc(var(--size) * 0.28);
  width: var(--size);
  height: var(--size);
  box-shadow: 0 14px 40px rgb(20 21 18 / 0.12);
}

.tiles label:hover {
  transform: translateY(-4px);
}

.tour .tiles label:has(:checked) {
  box-shadow:
    0 0 0 5px var(--pd-accent),
    0 14px 40px rgb(20 21 18 / 0.12);
}

.tiles label:has(:focus-visible) {
  outline: 4px solid #141512;
  outline-offset: 7px;
}

.tiles input {
  position: absolute;
  inset: 0;
  margin: 0;
  opacity: 0;
  cursor: pointer;
}

.tiles .agent-logo {
  width: 58%;
  height: 58%;
}

.says {
  position: absolute;
  top: 0;
  left: 0;
  z-index: 3;
  transition: transform 0.5s var(--pd-glide);
  pointer-events: none;
}

.terminal {
  display: flex;
  flex-direction: column;
  gap: 14px;
  margin: auto -4px 0;
  border-radius: 30px;
  padding: 18px;
  background: #141512;
  color: #f2f1ec;
}

.tour .terminal {
  position: absolute;
  top: 612px;
  left: 236px;
  display: grid;
  grid-template-columns: 1fr auto;
  align-items: start;
  gap: 12px 20px;
  box-sizing: border-box;
  margin: 0;
  padding: 24px;
  width: 770px;
  cursor: auto;
  user-select: text;
}

.lines {
  display: grid;
  gap: 8px;
  min-width: 0;
}

.terminal code {
  color: #f2f1ec;
  font: 400 14px/1.5 var(--pd-mono);
  overflow-wrap: anywhere;
}

.word {
  white-space: nowrap;
}

.terminal code:first-child {
  color: #a9aba1;
}

.tour .terminal code {
  font-size: 17px;
}

.terminal button {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 10px;
  border: 0;
  border-radius: 26px;
  padding: 0 22px 0 18px;
  height: 52px;
  background: var(--pd-accent);
  color: #141512;
  font: 700 15px var(--pd-body);
  cursor: pointer;
}

.tour .terminal button {
  border-radius: 22px;
  height: 44px;
}

.terminal .agent-logo {
  width: 22px;
  height: 22px;
}

.terminal svg {
  width: 17px;
  height: 17px;
}

.terminal p {
  display: flex;
  align-items: center;
  gap: 10px;
  margin: 0;
  min-height: 1.4em;
  color: #f0b49e;
  font: 400 15px/1.4 var(--pd-mono);
  overflow-wrap: anywhere;
}
</style>
