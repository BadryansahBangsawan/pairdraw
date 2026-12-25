<script setup lang="ts">
import { clamp } from 'es-toolkit/math'
import { computed, shallowRef, type Component } from 'vue'
import IconArrowDown from '~icons/lucide/arrow-down'
import IconArrowRight from '~icons/lucide/arrow-right'
import IconCircle from '~icons/lucide/circle'
import IconSquare from '~icons/lucide/square'
import IconAlignCenter from '~icons/lucide/text-align-center'
import IconAlignRight from '~icons/lucide/text-align-end'
import IconAlignLeft from '~icons/lucide/text-align-start'
import IconWrap from '~icons/lucide/wrap-text'

import { BRAND, paletteStyle } from '../demo/palette'
import { cup } from '../demo/scene'
import { SceneView } from '../demo/SceneView'
import { followPointer } from '../motion/useDrag'
import { useSite } from '../site/useSite'
import { PLAYS } from './play'
import PlayCode from './PlayCode.vue'
import { usePlay } from './usePlay'

/** An example on a page of the docs that is itself a small canvas: pull it, or use its bar. */
const { messages } = useSite()
const { kind, values } = usePlay()

const ICONS: Readonly<Record<string, Component>> = {
  row: IconArrowRight,
  column: IconArrowDown,
  wrap: IconWrap,
  rectangle: IconSquare,
  ellipse: IconCircle,
  left: IconAlignLeft,
  center: IconAlignCenter,
  right: IconAlignRight
}
const shown = computed(() => kind.value ?? 'auto-layout')
const play = computed(() => PLAYS[shown.value])
const choiceLabels = computed<Record<string, string>>(() => messages.value.play.choices)
const sliderLabel = computed(() => {
  const { gap, radius, size } = messages.value.play.sliders
  return { 'auto-layout': gap, shapes: radius, text: size }[shown.value]
})

const pulled = shallowRef(false)
function set(value: number): void {
  const { min, max } = play.value
  values.value = { ...values.value, value: Math.round(clamp(value, min, max)) }
}

/** Pulling the drawing changes the number: along the axis the choice gives it. */
function pull(event: PointerEvent, share: number): void {
  const from = { x: event.clientX, y: event.clientY, value: values.value.value }
  followPointer(event, {
    move(at) {
      pulled.value = true
      const across = values.value.choice === 'column' ? at.y - from.y : at.x - from.x
      set(from.value + across * share)
    },
    release() {
      pulled.value = true
    }
  })
}

const CARDS = ['Americano', 'Latte', 'Matcha']
const DRINKS = ['americano', 'latte', 'matcha'] as const
const colours = paletteStyle(BRAND)
const lies = computed(() => values.value.choice)
</script>

<template>
  <div class="play">
    <div class="board canvas-dots site-light" role="group" :aria-label="messages.play.label">
      <div v-if="shown === 'auto-layout'" class="frame" :data-choice="lies" :style="colours">
        <i class="node" /><i class="node" /><i class="node" /><i class="node" />
        <div class="cards" :style="{ gap: `${values.value}px` }">
          <div v-for="(card, index) in CARDS" :key="card" class="card">
            <span class="cup"><SceneView :nodes="[cup(0, 0, 60, DRINKS[index])]" /></span>
            <b>{{ card }}</b>
            <span
              v-if="index > 0"
              class="gap"
              :style="{ '--gap': `${values.value}px` }"
              @pointerdown="pull($event, 1 / index)"
            >
              <span v-if="index === 2 && !pulled" class="hint">{{ messages.play.pull }}</span>
            </span>
          </div>
        </div>
      </div>
      <div v-else-if="shown === 'shapes'" class="shape">
        <i class="node" /><i class="node" /><i class="node" /><i class="node" />
        <span
          class="green"
          :style="{ borderRadius: lies === 'ellipse' ? '50%' : `${values.value}px` }"
        />
        <span
          v-if="lies === 'rectangle'"
          class="corner"
          :style="{
            transform: `translate(${values.value * 0.7 + 8}px, ${values.value * 0.7 + 8}px)`
          }"
          @pointerdown="pull($event, 1)"
        />
      </div>
      <div v-else class="words" :style="{ textAlign: lies as 'left' | 'center' | 'right' }">
        <i class="node" /><i class="node" /><i class="node" /><i class="node" />
        <span :style="{ fontSize: `${values.value}px` }">Kopi Senja, open until ten</span>
        <span class="corner end" @pointerdown="pull($event, 0.3)" />
      </div>
      <div class="controls">
        <button
          v-for="choice in play.choices"
          :key="choice"
          type="button"
          :aria-pressed="lies === choice"
          :aria-label="choiceLabels[choice]"
          :title="choiceLabels[choice]"
          @click="values = { ...values, choice }"
        >
          <component :is="ICONS[choice]" />
        </button>
        <label :data-off="shown === 'shapes' && lies === 'ellipse' ? '' : undefined">
          <span>{{ sliderLabel }}</span>
          <input
            type="range"
            :min="play.min"
            :max="play.max"
            :value="values.value"
            :disabled="shown === 'shapes' && lies === 'ellipse'"
            :style="{ '--done': (values.value - play.min) / (play.max - play.min) }"
            @input="set(Number(($event.target as HTMLInputElement).value))"
          />
          <output>{{ values.value }}</output>
        </label>
      </div>
    </div>
    <PlayCode class="under" />
  </div>
</template>

<style scoped>
.play {
  margin: 40px 0 48px;
  font-family: var(--pd-body);
}

.board {
  position: relative;
  display: grid;
  place-items: center;
  box-sizing: border-box;
  border-radius: 36px;
  padding: 40px 20px 110px;
  min-height: 440px;
  overflow: hidden;
  color: #141512;
}

.frame {
  position: relative;
  border-radius: 34px;
  padding: 24px;
  background: #1f3d2e;
}

.cards {
  display: flex;
}

.frame[data-choice='column'] .cards {
  flex-direction: column;
}

.frame[data-choice='wrap'] .cards {
  flex-wrap: wrap;
  width: calc(260px + var(--gap, 72px));
  max-width: 332px;
}

.card {
  position: relative;
  box-sizing: border-box;
  border-radius: 20px;
  width: 130px;
  height: 128px;
  background: #f6efe2;
}

.frame[data-choice='column'] .card {
  width: 190px;
  height: 78px;
}

.cup {
  position: absolute;
  top: 14px;
  left: 14px;
}

.card b {
  position: absolute;
  bottom: 14px;
  left: 14px;
  color: #22201c;
  font-size: 15px;
  font-weight: 700;
  line-height: 1.2;
}

.frame[data-choice='column'] .cup {
  top: 9px;
}

.frame[data-choice='column'] .card b {
  bottom: 30px;
  left: 90px;
}

.gap {
  position: absolute;
  top: 0;
  right: 100%;
  width: var(--gap);
  height: 100%;
  background: rgb(255 91 46 / 0.4);
  cursor: ew-resize;
  touch-action: none;
}

/* A gap that is nearly closed still has something to hold. */
.gap::before {
  position: absolute;
  inset: 0 -12px;
  content: '';
}

.frame[data-choice='column'] .gap {
  top: auto;
  right: 0;
  bottom: 100%;
  width: 100%;
  height: var(--gap);
  cursor: ns-resize;
}

.frame[data-choice='column'] .gap::before {
  inset: -10px 0;
}

.frame[data-choice='wrap'] .card:nth-child(3) .gap {
  display: none;
}

.hint {
  position: absolute;
  top: 70%;
  left: 60%;
  z-index: 2;
  border-radius: 6px 16px 16px;
  padding: 0 14px;
  background: var(--pd-accent);
  color: #141512;
  font: 700 13px/32px var(--pd-body);
  white-space: nowrap;
  pointer-events: none;
}

.node {
  position: absolute;
  z-index: 1;
  box-sizing: border-box;
  border: 3px solid #141512;
  border-radius: 2px;
  width: 14px;
  height: 14px;
  background: #fff;
}

.node:nth-of-type(1) {
  top: -7px;
  left: -7px;
}

.node:nth-of-type(2) {
  top: -7px;
  right: -7px;
}

.node:nth-of-type(3) {
  bottom: -7px;
  left: -7px;
}

.node:nth-of-type(4) {
  right: -7px;
  bottom: -7px;
}

.shape {
  position: relative;
  width: 240px;
  height: 180px;
  box-shadow: 0 0 0 2px #141512;
}

.green {
  position: absolute;
  inset: 0;
  background: #1f3d2e;
}

.corner {
  position: absolute;
  top: -22px;
  left: -22px;
  width: 44px;
  height: 44px;
  cursor: grab;
  touch-action: none;
}

.corner::before {
  position: absolute;
  inset: 12px;
  border: 2px solid #fff;
  border-radius: 50%;
  background: var(--pd-accent);
  content: '';
}

.corner.end {
  top: auto;
  right: -22px;
  bottom: -22px;
  left: auto;
  z-index: 2;
  cursor: nwse-resize;
}

.words {
  position: relative;
  box-sizing: border-box;
  padding: 10px 14px;
  width: min(480px, 100%);
  box-shadow: 0 0 0 2px #141512;
}

.words > span:not(.corner) {
  font-weight: 700;
  line-height: 1.1;
  letter-spacing: -0.02em;
}

.controls {
  position: absolute;
  bottom: 32px;
  left: 50%;
  display: flex;
  gap: 6px;
  border-radius: 33px;
  padding: 7px;
  height: 66px;
  box-sizing: border-box;
  background: #141512;
  color: #f2f1ec;
  transform: translateX(-50%);
}

.controls button {
  display: grid;
  flex: none;
  place-items: center;
  border: 0;
  border-radius: 50%;
  width: 52px;
  height: 52px;
  background: none;
  color: inherit;
  cursor: pointer;
}

.controls button:hover {
  background: #2b2c26;
}

.controls [aria-pressed='true'] {
  background: var(--pd-accent) !important;
  color: #141512;
}

.controls svg {
  width: 21px;
  height: 21px;
}

.controls label {
  display: flex;
  align-items: center;
  gap: 12px;
  border-radius: 26px;
  padding: 0 20px 0 18px;
  background: #2b2c26;
}

.controls label > span {
  color: #a9aba1;
  font-size: 14px;
}

.controls [data-off] {
  opacity: 0.55;
}

.controls input {
  margin: 0;
  width: 106px;
  height: 40px;
  background: none;
  appearance: none;
}

.controls input::-webkit-slider-runnable-track {
  border-radius: 2px;
  height: 4px;
  background: linear-gradient(
    to right,
    var(--pd-accent) calc(var(--done) * 100%),
    #5e6058 calc(var(--done) * 100%)
  );
}

.controls input::-moz-range-track {
  height: 4px;
  background: #5e6058;
}

.controls input::-moz-range-progress {
  height: 4px;
  background: var(--pd-accent);
}

.controls input::-webkit-slider-thumb {
  margin-top: -8px;
  border: 0;
  border-radius: 50%;
  width: 20px;
  height: 20px;
  background: var(--pd-accent);
  appearance: none;
}

.controls input::-moz-range-thumb {
  border: 0;
  border-radius: 50%;
  width: 20px;
  height: 20px;
  background: var(--pd-accent);
}

.controls output {
  min-width: 1.4em;
  font-size: 15px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}

.under {
  display: none;
  margin-top: 14px;
}

@media (max-width: 1279px) {
  .under {
    display: grid;
  }
}

@media (max-width: 700px) {
  .frame[data-choice]:not([data-choice='column']) {
    zoom: 0.62;
  }

  .controls {
    bottom: 20px;
    gap: 2px;
  }

  .controls {
    height: 60px;
  }

  .controls button {
    width: 46px;
    height: 46px;
  }

  .controls label {
    gap: 8px;
    padding: 0 14px;
  }

  .controls label > span {
    display: none;
  }

  .controls input {
    width: 84px;
  }
}
</style>
